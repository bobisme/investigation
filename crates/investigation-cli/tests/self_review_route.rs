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

    // Another reviewer acts without supporting the answer: no self-review
    // route while that review bears on the claim as it stands, since it
    // would overrule them alone (bn-3t9d); another reviewer is the route,
    // and nothing says no one else has checked it.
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
    assert!(!text.contains("same_session_self_review"), "{text}");
    assert!(!text.contains("no one else has checked"), "{text}");
    assert!(
        text.contains(
            "Self-review: No self-review while someone else disputes the answer as it stands"
        ),
        "{text}"
    );
    let next = json(cwd, LEAD, &["next"]);
    for step in next["finishing"]["steps"].as_array().unwrap() {
        if let Some(routes) = step.get("review_routes") {
            assert!(routes.get("self_review").is_none(), "{next:#}");
            assert!(routes["self_review_withheld"].is_string(), "{next:#}");
            assert_eq!(routes["earlier_reviews"][0]["reviewer"], REVIEWER);
            assert_eq!(routes["earlier_reviews"][0]["verdict"], "inconclusive");
        }
    }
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

/// The step whose review routes name `conclusion`, from `next --format json`.
fn routes_of(next: &Value) -> Value {
    next["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|step| step.get("review_routes").cloned())
        .unwrap_or_else(|| panic!("no review routes: {next:#}"))
}

/// bn-3t9d: another reviewer objects and raises an objection; the author
/// amends the answer for it. Before the amendment, `next` names another
/// reviewer as the route (answering the objection) and withholds the
/// self-review, which would overrule the reviewer alone. After it, both
/// routes are named, each review answers the objection, and the summary
/// names the earlier review. The author's self-review resolves the
/// objection, validates the answer, and the report says that its author
/// reviewed it last, after a review by someone else that objected.
#[test]
fn after_another_reviewer_objects_an_amendment_opens_the_disclosed_self_review() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = pool(cwd);

    let (code, out) = inv(cwd, LEAD, &["conclusion", "request-review", &conclusion]);
    assert_eq!(code, 0, "{out}");
    let objecting = created(&json(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &conclusion,
            "--verdict",
            "objects",
            "--method",
            "Read the log",
            "--isolation",
            "fresh_context_unblinded",
        ],
    ));
    let objection = created(&json(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            &conclusion,
            "The scope does not say that the log covers one job only",
            "--scope",
            "Scope",
            "--severity",
            "material",
            "--review",
            &objecting,
            "--would-settle",
            "A scope that names job 41",
        ],
    ));

    // Before an amendment: another reviewer, answering the objection; no
    // self-review.
    let next = json(cwd, LEAD, &["next"]);
    let routes = routes_of(&next);
    assert!(routes.get("self_review").is_none(), "{routes:#}");
    let withheld = routes["self_review_withheld"].as_str().unwrap();
    assert!(withheld.contains(&objection), "{withheld}");
    assert!(withheld.contains(&objecting), "{withheld}");
    assert_eq!(routes["answers"][0]["id"], objection.as_str());
    assert_eq!(
        routes["earlier_reviews"][0]["review_ref"]["id"],
        objecting.as_str()
    );
    assert_eq!(routes["earlier_reviews"][0]["verdict"], "objects");
    let theirs: Vec<&str> = routes["independent"]["commands"][1]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert!(
        theirs.ends_with(&[
            "--isolation",
            "fresh_context_unblinded",
            "--answers",
            &objection
        ]),
        "{theirs:?}"
    );
    let (_, text) = inv(cwd, LEAD, &["next"]);
    assert!(!text.contains("same_session_self_review"), "{text}");
    assert!(text.contains("The route takes the place"), "{text}");

    // The author amends the answer for the objection: both routes.
    let (code, out) = inv(
        cwd,
        LEAD,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "Job 41 in this log",
            "--reason",
            "The objection: the log covers one job",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let after_others = "Reviewed last by its author, in the same session (low independence), after a review by someone else that objected; no one else has checked this version.";
    let next = json(cwd, LEAD, &["next"]);
    let routes = routes_of(&next);
    assert!(routes.get("self_review_withheld").is_none(), "{routes:#}");
    assert_eq!(routes["self_review"]["report_says"], after_others);
    let summary = routes["summary"].as_str().unwrap();
    assert!(
        summary.contains(&format!("{objecting} by {REVIEWER} objects (revision ")),
        "{summary}"
    );
    assert!(summary.contains("has changed since"), "{summary}");
    let mine: Vec<&str> = routes["self_review"]["commands"][0]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert!(
        mine.ends_with(&[
            "--isolation",
            "same_session_self_review",
            "--answers",
            &objection
        ]),
        "{mine:?}"
    );
    let (_, text) = inv(cwd, LEAD, &["next"]);
    assert!(
        text.contains(&format!("The report then says: \"{after_others}\"")),
        "{text}"
    );
    assert!(!text.contains(SELF_REVIEWED), "{text}");

    // The self-review answers the objection and validates the answer.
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
            "Re-read the cited log lines against the amended scope",
            "--isolation",
            "same_session_self_review",
            "--answers",
            &objection,
        ],
    ));
    let next = json(cwd, LEAD, &["next"]);
    let first = &next["finishing"]["steps"][0];
    assert!(first.get("review_routes").is_none(), "{next:#}");
    for words in [
        vec!["conclusion", "request-review", conclusion.as_str()],
        vec!["conclusion", "validate", &conclusion, "--review", &review],
        vec![
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            &conclusion,
        ],
    ] {
        let (code, out) = inv(cwd, LEAD, &words);
        assert_eq!(code, 0, "{words:?}\n{out}");
    }
    let (code, out) = inv(
        cwd,
        LEAD,
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            "draft",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let report = std::fs::read_to_string(cwd.join("draft/case-report.md")).unwrap();
    assert!(report.contains(after_others), "{report}");
    assert!(!report.contains("Reviewed once:"), "{report}");
}

const CLOSER: &str = "agent:closer";

/// The answer block of the internal case report exported to `out`.
fn answer_block(cwd: &Path, out: &str) -> String {
    let (code, text) = inv(
        cwd,
        LEAD,
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            out,
        ],
    );
    assert_eq!(code, 0, "{text}");
    let report = std::fs::read_to_string(cwd.join(out).join("case-report.md")).unwrap();
    report
        .split("\n## Answer\n")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap_or_else(|| panic!("{report}"))
        .to_owned()
}

/// `actor` records a supporting review of `conclusion`, whose review was
/// requested, with `isolation`, answering `answers`, and validates the
/// answer on it.
fn support_and_validate(
    cwd: &Path,
    actor: &str,
    conclusion: &str,
    isolation: &str,
    answers: &[&str],
) {
    let mut words = vec![
        "review",
        "submit",
        conclusion,
        "--verdict",
        "supports",
        "--method",
        "Re-read the cited log lines",
        "--isolation",
        isolation,
    ];
    for objection in answers {
        words.extend(["--answers", objection]);
    }
    let review = created(&json(cwd, actor, &words));
    let words = ["conclusion", "validate", conclusion, "--review", &review];
    let (code, out) = inv(cwd, actor, &words);
    assert_eq!(code, 0, "{words:?}\n{out}");
}

/// bn-vne1: another reviewer objects. The independent route's report
/// sentence names that review, `next` prints the handoff with the earlier
/// review in text, and `brief` lists it. The same reviewer then supports
/// the answer, and the report says it was reviewed last, after the review
/// that objected, never "Reviewed once:".
#[test]
fn the_independent_route_after_an_objection_names_the_earlier_review() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = pool(cwd);
    let (code, out) = inv(cwd, LEAD, &["conclusion", "request-review", &conclusion]);
    assert_eq!(code, 0, "{out}");
    let objecting = created(&json(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &conclusion,
            "--verdict",
            "objects",
            "--method",
            "Read the log",
            "--isolation",
            "fresh_context_unblinded",
        ],
    ));
    let objection = created(&json(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            &conclusion,
            "The scope does not say that the log covers one job only",
            "--scope",
            "Scope",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
            "--review",
            &objecting,
        ],
    ));

    let after = "Reviewed last: in a separate session that saw the answer, after another review of this version that objected.";
    let routes = routes_of(&json(cwd, LEAD, &["next"]));
    assert_eq!(routes["independent"]["report_says"], after, "{routes:#}");
    let (_, text) = inv(cwd, LEAD, &["next"]);
    assert!(
        text.contains(&format!("The report then says: \"{after}\"")),
        "{text}"
    );
    assert!(!text.contains(HANDED_OFF), "{text}");
    // The handoff names the earlier review in text, under its command.
    let handoff = text
        .split(" brief > review.md\n")
        .nth(1)
        .and_then(|rest| rest.lines().next())
        .unwrap_or_else(|| panic!("{text}"));
    assert!(
        handoff.contains("with the earlier reviews") && handoff.contains(&objecting),
        "{handoff}\n---\n{text}"
    );

    // The brief handed to the reviewer lists the earlier review.
    let (code, brief) = inv(cwd, LEAD, &["brief"]);
    assert_eq!(code, 0, "{brief}");
    assert!(
        brief.contains(&format!("  review {objecting}  objects  by {REVIEWER}")),
        "{brief}"
    );
    let compact = json(cwd, LEAD, &["brief", "--level", "compact"]);
    let reviews = compact["outcomes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["id"] == conclusion.as_str())
        .map(|item| item["reviews"].clone())
        .unwrap_or_else(|| panic!("{compact:#}"));
    assert_eq!(reviews[0]["review_ref"]["id"], objecting.as_str());
    assert_eq!(reviews[0]["verdict"], "objects");
    assert_eq!(reviews[0]["recorded_by"], REVIEWER);

    // The reviewer reviews again and supports it: the report says what
    // the route said.
    support_and_validate(
        cwd,
        REVIEWER,
        &conclusion,
        "fresh_context_unblinded",
        &[&objection],
    );
    let answer = answer_block(cwd, "draft");
    assert!(answer.contains(after), "{answer}");
    assert!(!answer.contains("Reviewed once"), "{answer}");
}

/// bn-vne1: a closer under its own actor, not the author's, records a
/// same-session review. The report says it was by someone other than the
/// author, with low independence; it never says "Reviewed once:" or "by
/// its author". After a review that objected and an amendment, it says
/// "Reviewed last" and names that review.
#[test]
fn a_same_session_review_by_someone_other_than_the_author_says_so() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = pool(cwd);
    let (code, out) = inv(cwd, LEAD, &["conclusion", "request-review", &conclusion]);
    assert_eq!(code, 0, "{out}");
    support_and_validate(cwd, CLOSER, &conclusion, "same_session_self_review", &[]);
    let answer = answer_block(cwd, "alone");
    assert!(
        answer.contains("Reviewed once by someone other than its author, in the same session (low independence); no other review has checked it."),
        "{answer}"
    );
    assert!(!answer.contains("Reviewed once:"), "{answer}");

    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = pool(cwd);
    let (code, out) = inv(cwd, LEAD, &["conclusion", "request-review", &conclusion]);
    assert_eq!(code, 0, "{out}");
    let objecting = created(&json(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &conclusion,
            "--verdict",
            "objects",
            "--method",
            "Read the log",
            "--isolation",
            "fresh_context_unblinded",
        ],
    ));
    let objection = created(&json(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            &conclusion,
            "The scope does not say that the log covers one job only",
            "--scope",
            "Scope",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
            "--review",
            &objecting,
        ],
    ));
    let (code, out) = inv(
        cwd,
        LEAD,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "Job 41 in this log",
            "--reason",
            "The objection: the log covers one job",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let (code, out) = inv(cwd, LEAD, &["conclusion", "request-review", &conclusion]);
    assert_eq!(code, 0, "{out}");
    support_and_validate(
        cwd,
        CLOSER,
        &conclusion,
        "same_session_self_review",
        &[&objection],
    );
    let answer = answer_block(cwd, "after");
    assert!(
        answer.contains("Reviewed last by someone other than its author, in the same session (low independence), after a review of an earlier version that objected; no other review has checked this version."),
        "{answer}"
    );
    assert!(!answer.contains("Reviewed once"), "{answer}");
}
