//! bn-13gs: an agent working alone sees an honest route to a final report.
//!
//! In the finishing-eval pilot, agents working alone stopped at an
//! unreviewed answer, because nothing said that a self-review is allowed.
//! Where no reviewer other than the answer's author has reviewed it, `next`,
//! a refused `case close` and a refused `export --require-final` name both
//! routes: hand the case to another reviewer (`brief > review.md`, then that
//! reviewer's `review submit`), or record a self-review
//! (`same_session_self_review`). Each says what the report will then state.
//! The routes are advice: the gates and the low-independence warning are
//! unchanged. The pool case, finished alone by self-review, reads Final
//! and says in its body that only its author reviewed the answer. Each run
//! logs its command, exit code and output; `cargo test --test
//! self_review_route -- --nocapture` shows them.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const LEAD: &str = "agent:lead";
const REVIEWER: &str = "agent:reviewer";

const SELF_REVIEWED: &str = "Reviewed only by its author, in the same session (low independence); no one else has checked it.";
const HANDED_OFF: &str = "Reviewed once: in a separate session that saw the answer.";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

fn run(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(args)
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(text) = stdin {
        use std::io::Write as _;
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!("$ investigation {}", args.join(" "));
    println!("  exit {code}");
    for line in stdout.lines().chain(stderr.lines()) {
        println!("  {line}");
    }
    (code, stdout, stderr)
}

/// A command as `actor` in the pool workspace: exit code and stdout and
/// stderr together.
fn inv(cwd: &Path, actor: &str, words: &[&str]) -> (i32, String) {
    let all = [&["--workspace", "casework", "--actor", actor], words].concat();
    let (code, stdout, stderr) = run(cwd, &all, None);
    (code, format!("{stdout}{stderr}"))
}

fn json(cwd: &Path, actor: &str, words: &[&str]) -> Value {
    let all = [
        &[
            "--workspace",
            "casework",
            "--actor",
            actor,
            "--format",
            "json",
        ],
        words,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &all, None);
    assert_eq!(code, 0, "{all:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn created(value: &Value) -> String {
    value["created"][0]["id"].as_str().unwrap().to_owned()
}

/// The pool case with a candidate answer that confirms h1 and rules out h2,
/// recorded by the lead alone: the conclusion's ID.
fn pool(cwd: &Path) -> String {
    std::fs::write(cwd.join("pool.log"), POOL_LOG).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "What held the connection?",
            "--attach",
            "./pool.log",
            "--actor",
            LEAD,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let source = json(cwd, LEAD, &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let lines = format!(
        "\
o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source {source} --lines 1-2
o2: observation add 'The pool then ran out of connections' --source {source} --lines 3
o3: observation add 'Job 41 released conn-7 only when the callback arrived' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' --falsifier 'A free connection during the wait'
h2: hypothesis add 'A leak elsewhere exhausted the pool'
a1: assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 --reason 'The timeout falls inside the held checkout'
a2: assessment add @h2 --relation contradicts --evidence @o3 --reason 'conn-7 came back'
c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' --confirms @h1 --rules-out @h2 --would-change 'A free connection during the wait'
hypothesis dispose @h2 --lifecycle rejected_within_scope --reason 'conn-7 came back'
"
    );
    let all = [
        "--workspace",
        "casework",
        "--actor",
        LEAD,
        "--format",
        "json",
        "batch",
        "-",
    ];
    let (code, stdout, stderr) = run(cwd, &all, Some(&lines));
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let receipt: Value = serde_json::from_str(&stdout).unwrap();
    receipt["items"]["c1"].as_str().unwrap().to_owned()
}

/// Both routes, as text: the handoff saved to a file and the reviewer's
/// own submission, the self-review, and what the report then says.
fn assert_both_routes(text: &str, conclusion: &str) {
    for words in [
        format!(
            "Review routes: No reviewer other than its author, {LEAD}, has reviewed {conclusion}."
        ),
        " brief > review.md\n".to_owned(),
        format!(
            " --actor REVIEWER review submit {conclusion} --verdict VERDICT --method TEXT --isolation fresh_context_unblinded\n"
        ),
        format!(
            " review submit {conclusion} --verdict VERDICT --method TEXT --isolation same_session_self_review\n"
        ),
        format!("The report then says: \"{HANDED_OFF}\""),
        format!("The report then says: \"{SELF_REVIEWED}\""),
        "shown with its low-independence warning".to_owned(),
    ] {
        assert!(text.contains(&words), "{words}\n---\n{text}");
    }
}

/// An answer only its author has acted on: `next` (text and JSON) and a
/// refused close name both routes; once another reviewer has reviewed the
/// answer, the routes are gone.
#[test]
fn an_answer_only_its_author_acted_on_names_both_review_routes() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = pool(cwd);

    let (code, text) = inv(cwd, LEAD, &["next"]);
    assert_eq!(code, 0, "{text}");
    assert_both_routes(&text, &conclusion);
    let next = json(cwd, LEAD, &["next"]);
    let routes = &next["recommendations"][0]["review_routes"];
    assert_eq!(routes["author"], LEAD, "{next:#}");
    assert_eq!(routes["independent"]["save_output_to"], "review.md");
    assert_eq!(routes["self_review"]["report_says"], SELF_REVIEWED);
    let words: Vec<&str> = routes["self_review"]["commands"][0]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert!(
        words.starts_with(&["investigation", "--workspace"]),
        "{words:?}"
    );
    assert!(
        words.ends_with(&["--isolation", "same_session_self_review"]),
        "{words:?}"
    );
    let step = &next["finishing"]["steps"][0];
    assert_eq!(step["step"], "answer_not_reviewed");
    assert_eq!(step["review_routes"], *routes);

    // A refused close lists the review step with both routes.
    let (code, refused) = inv(
        cwd,
        LEAD,
        &["case", "close", "--outcome", "answered", "--reason", "Done"],
    );
    assert_eq!(code, 5, "{refused}");
    assert_both_routes(&refused, &conclusion);

    // Another reviewer acts: the routes are gone, whatever the verdict.
    let (code, out) = inv(cwd, LEAD, &["conclusion", "request-review", &conclusion]);
    assert_eq!(code, 0, "{out}");
    let (code, out) = inv(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &conclusion,
            "--verdict",
            "inconclusive",
            "--method",
            "Read the log",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let (_, text) = inv(cwd, LEAD, &["next"]);
    assert!(!text.contains("Review routes"), "{text}");
    let next = json(cwd, LEAD, &["next"]);
    assert!(
        next["finishing"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .all(|step| step.get("review_routes").is_none()),
        "{next:#}"
    );
}

/// The pool case finished alone: `--require-final` refuses the draft and
/// names both routes; the author's self-review is recorded with low
/// independence; validated on it, resolved and closed, the report reads
/// Final and says in its answer block that only its author reviewed it.
#[test]
fn the_pool_case_finished_alone_by_self_review_reads_final_and_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = pool(cwd);
    let export = [
        "export",
        "--kind",
        "case-report",
        "--audience",
        "internal",
        "--out",
        "final",
        "--require-final",
    ];

    let (code, refused) = inv(cwd, LEAD, &export);
    assert_eq!(code, 5, "{refused}");
    assert!(!cwd.join("final").exists());
    assert_both_routes(&refused, &conclusion);
    assert!(!refused.contains("Expected:"), "{refused}");

    let (code, out) = inv(cwd, LEAD, &["conclusion", "request-review", &conclusion]);
    assert_eq!(code, 0, "{out}");
    let review = created(&json(
        cwd,
        LEAD,
        &[
            "review",
            "submit",
            &conclusion,
            "--verdict",
            "supports",
            "--method",
            "Re-read the cited log lines",
            "--isolation",
            "same_session_self_review",
        ],
    ));
    // The self-review keeps its low-independence warning.
    let (_, shown) = inv(cwd, LEAD, &["show", &conclusion]);
    assert!(shown.contains("1 low-independence"), "{shown}");
    let (code, out) = inv(
        cwd,
        LEAD,
        &["conclusion", "validate", &conclusion, "--review", &review],
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = inv(
        cwd,
        LEAD,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            &conclusion,
        ],
    );
    assert_eq!(code, 0, "{out}");
    let retrospective = created(&json(
        cwd,
        LEAD,
        &[
            "retrospective",
            "record",
            "--method",
            "Log tracing",
            "--worked",
            "Read the log line by line",
            "--none-misled",
            "Nothing misled; one log",
            "--costs",
            "Ten minutes",
            "--no-lesson-reason",
            "One log of one job",
        ],
    ));
    let (code, out) = inv(
        cwd,
        LEAD,
        &[
            "case",
            "close",
            "--outcome",
            "answered",
            "--reason",
            "The callback wait held the connection",
            "--retrospective-ref",
            &retrospective,
        ],
    );
    assert_eq!(code, 0, "{out}");

    let (code, out) = inv(cwd, LEAD, &export);
    assert_eq!(code, 0, "{out}");
    let report = std::fs::read_to_string(cwd.join("final/case-report.md")).unwrap();
    assert!(
        report.contains("\n**Final.** Closed as answered on "),
        "{report}"
    );
    let answer: String = report
        .split("\n## Answer\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap_or_else(|| panic!("{report}"))
        .to_owned();
    assert!(
        answer.contains(&format!(
            "**The callback wait held the connection.** Validated: a review accepted it on the recorded evidence. {SELF_REVIEWED}"
        )),
        "{answer}"
    );
}
