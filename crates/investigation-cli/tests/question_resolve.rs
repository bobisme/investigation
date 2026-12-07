//! bn-2mp3: `question resolve`, `question add` and `question list`. An
//! answered close refused while a question was open and named
//! question.resolve, which had no command: the only route was a hand-written
//! JSON transaction through `record --input`. Each step below logs its
//! command, exit code and receipt; `cargo test -- --nocapture` shows them.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:investigator";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

/// One logged run of the binary in `cwd`: the command, its exit code, its
/// stdout (the receipt) and its stderr.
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
    println!("$ investigation {}", shown(args));
    if let Some(text) = stdin {
        println!("  stdin:\n{}", indent(text));
    }
    println!("  exit {code}");
    if !stdout.trim().is_empty() {
        println!("  receipt:\n{}", indent(&stdout));
    }
    if !stderr.trim().is_empty() {
        println!("  stderr:\n{}", indent(&stderr));
    }
    (code, stdout, stderr)
}

fn shown(args: &[&str]) -> String {
    args.iter()
        .map(|arg| {
            if arg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.:/@".contains(c))
            {
                (*arg).to_owned()
            } else {
                format!("'{arg}'")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn indent(text: &str) -> String {
    text.trim_end()
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `args` in the case workspace, as text; asserts the exit code.
fn text(cwd: &Path, args: &[&str], exit: i32) -> String {
    let args = [&["--workspace", "casework", "--actor", ACTOR], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, exit, "{args:?}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// `args` in the case workspace, as JSON; asserts the exit code.
fn json_of(cwd: &Path, args: &[&str], exit: i32) -> Value {
    let args = [
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
        ],
        args,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, exit, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn batch(cwd: &Path, lines: &str, exit: i32) -> String {
    let args = ["--workspace", "casework", "--actor", ACTOR, "batch", "-"];
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    assert_eq!(code, exit, "{lines}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// The pool case of bn-3n92 up to its conclusion: `start`, then one evidence
/// batch with three observations, a hypothesis and its rival, an assessment
/// of each and a conclusion `@c1`. Returns the question and conclusion IDs.
fn pool_case(cwd: &Path) -> (String, String) {
    std::fs::write(cwd.join("pool.log"), POOL_LOG).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "What held the connection?",
            "--attach",
            "./pool.log",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let sources = json_of(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    batch(
        cwd,
        &format!(
            "\
o1: observation add 'Job 41 checked out conn-7 and waited for a callback' --source {source} --lines 1-2
o2: observation add 'The pool timed out with 0 free connections' --source {source} --lines 3
o3: observation add 'The callback released conn-7 at 12:00:45' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' \\
    --falsifier 'conn-7 is released before the timeout'
h2: hypothesis add 'A leak elsewhere exhausted the pool' --rival @h1
assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 \\
    --reason 'The timeout falls inside the held checkout' \\
    --rival-expectation @h2:less_expected:'A leak would not release conn-7'
assessment add @h2 --relation contradicts --evidence @o3 \\
    --reason 'conn-7 came back when the callback arrived' \\
    --rival-expectation @h1:more_expected:'The callback released it'
c1: conclusion add 'The callback wait held the connection' \\
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log'
"
        ),
        0,
    );
    let questions = json_of(cwd, &["question", "list"], 0);
    let question = questions["records"][0]["id"].as_str().unwrap().to_owned();
    let conclusions = json_of(cwd, &["conclusion", "list"], 0);
    let conclusion = conclusions["records"][0]["id"].as_str().unwrap().to_owned();
    (question, conclusion)
}

/// What a refusal must leave unchanged: the case head and the questions.
fn snapshot(cwd: &Path) -> (Value, Value) {
    (
        json_of(cwd, &["case", "list"], 0),
        json_of(cwd, &["question", "list"], 0),
    )
}

fn question_body(cwd: &Path, id: &str) -> Value {
    json_of(cwd, &["show", id, "--depth", "full"], 0)["record"]["body"].clone()
}

/// DONE WHEN of bn-2mp3: on the pool case, the close refusal names the
/// command, one noun command resolves the question with no JSON, and the
/// close then succeeds.
#[test]
fn pool_case_question_is_resolved_with_one_noun_command() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (question, conclusion) = pool_case(cwd);

    let before = snapshot(cwd);
    let refused = text(
        cwd,
        &[
            "case",
            "close",
            "--outcome",
            "answered",
            "--reason",
            "The callback wait held conn-7",
            "--retrospective-waived",
            "One-file case",
        ],
        5,
    );
    assert!(
        refused.contains("investigation question resolve Q_ID --answer TEXT --evidence CONCL_ID"),
        "{refused}"
    );
    assert!(
        refused.contains(&format!(
            "question resolve {question} --answer TEXT --evidence {conclusion}"
        )),
        "the finishing steps name the case's question and conclusion: {refused}"
    );
    assert_eq!(snapshot(cwd), before, "a refused close writes nothing");

    let resolved = text(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            "@c1",
        ],
        0,
    );
    assert!(
        resolved.contains(&format!("{question}  revision 2")),
        "{resolved}"
    );
    let body = question_body(cwd, &question);
    assert_eq!(body["disposition"], json!("answered"), "{body}");
    assert_eq!(body["answer"], json!("The callback wait held conn-7"));
    assert_eq!(
        body["resolution_reason"],
        json!("The callback wait held conn-7")
    );
    assert_eq!(
        body["evidence_refs"],
        json!([{"id": conclusion, "revision": 1}]),
        "{body}"
    );
    let listed = text(cwd, &["question", "list"], 0);
    assert!(
        listed.contains(&format!("{question}  disposition answered  title")),
        "{listed}"
    );

    text(
        cwd,
        &[
            "case",
            "close",
            "--outcome",
            "answered",
            "--reason",
            "The callback wait held conn-7",
            "--retrospective-waived",
            "One-file case",
        ],
        0,
    );
    let cases = json_of(cwd, &["case", "list"], 0);
    assert_eq!(cases["cases"][0]["state"], json!("closed"), "{cases}");
}

/// Without Q_ID the only open question is resolved; with several open the
/// command refuses, lists each with its title and writes nothing; a prefix
/// then names one.
#[test]
fn default_question_and_the_several_open_refusal() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (question, conclusion) = pool_case(cwd);

    let envelope = json_of(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait",
            "--evidence",
            &conclusion,
            "--print-envelope",
        ],
        0,
    );
    let payload = &envelope["operations"][0]["payload"];
    assert_eq!(envelope["operations"][0]["op"], json!("question.resolve"));
    assert_eq!(
        payload["question_ref"],
        json!({"id": question, "revision": 1}),
        "{envelope}"
    );
    assert_eq!(payload["disposition"], json!("answered"));
    assert_eq!(payload["reason"], json!("The callback wait"));
    assert_eq!(
        payload["evidence_refs"],
        json!([{"id": conclusion, "revision": 1}])
    );

    let added = json_of(
        cwd,
        &[
            "question",
            "add",
            "Why did the pool hold one connection?",
            "--importance",
            "high",
        ],
        0,
    );
    let second = added["created"][0]["id"].as_str().unwrap().to_owned();
    assert!(second.starts_with("q-"), "{added}");

    let before = snapshot(cwd);
    let refused = text(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait",
            "--evidence",
            &conclusion,
        ],
        3,
    );
    assert!(
        refused.contains("The case has 2 open questions"),
        "{refused}"
    );
    assert!(
        refused.contains(&format!(
            "{question} [authored_data]: \"What held the connection?\""
        )),
        "{refused}"
    );
    assert!(
        refused.contains(&format!(
            "{second} [authored_data]: \"Why did the pool hold one connection?\""
        )),
        "{refused}"
    );
    let failure = json_of(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait",
            "--evidence",
            &conclusion,
        ],
        3,
    );
    assert_eq!(failure["error"]["code"], json!("AMBIGUOUS_REFERENCE"));
    assert_eq!(failure["error"]["path"], json!("Q_ID"));
    assert_eq!(failure["error"]["actual"], json!([question, second]));
    assert_eq!(snapshot(cwd), before, "the refusal writes nothing");

    text(
        cwd,
        &[
            "question",
            "resolve",
            &second,
            "--disposition",
            "deferred",
            "--reason",
            "Needs the pool configuration",
        ],
        0,
    );
    // One open question again: the default applies. The case's only
    // conclusion is named by a prefix.
    let prefix = &conclusion[.."concl-".len() + 1];
    text(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait",
            "--evidence",
            prefix,
        ],
        0,
    );
    assert_eq!(
        question_body(cwd, &question)["evidence_refs"],
        json!([{"id": conclusion, "revision": 1}])
    );
    let listed = json_of(cwd, &["question", "list"], 0);
    assert_eq!(
        listed["records"],
        json!([
            {"id": question, "revision": 2, "fields": {"disposition": "answered"}, "title": "What held the connection?"},
            {"id": second, "revision": 2, "fields": {"disposition": "deferred"}, "title": "Why did the pool hold one connection?"},
        ]),
        "{listed}"
    );
    // None open: the refusal says how to name a deferred one.
    let none = text(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "x",
            "--evidence",
            &conclusion,
        ],
        3,
    );
    assert!(none.contains("no open question to resolve"), "{none}");
}

/// answered, inconclusive, deferred and superseded each record their
/// disposition and reason; a deferred question can be answered later; the
/// unanswered dispositions need --reason, and open is not offered.
#[test]
fn each_disposition() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (first, conclusion) = pool_case(cwd);
    let mut ids = vec![first];
    for wording in [
        "Did the timeout fire once?",
        "Does the pool size come from config?",
        "Was conn-7 the only connection?",
    ] {
        let added = json_of(cwd, &["question", "add", wording], 0);
        ids.push(added["created"][0]["id"].as_str().unwrap().to_owned());
    }

    // Refusals first, none of which writes.
    let before = snapshot(cwd);
    let bare = json_of(cwd, &["question", "resolve", &ids[1]], 2);
    assert_eq!(bare["error"]["path"], json!("--answer"), "{bare}");
    assert!(
        bare["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--disposition inconclusive, deferred or superseded with --reason WHY"),
        "{bare}"
    );
    let reasonless = json_of(
        cwd,
        &[
            "question",
            "resolve",
            &ids[1],
            "--disposition",
            "inconclusive",
        ],
        2,
    );
    assert_eq!(
        reasonless["error"]["path"],
        json!("--reason"),
        "{reasonless}"
    );
    let answerless = json_of(
        cwd,
        &[
            "question",
            "resolve",
            &ids[1],
            "--disposition",
            "answered",
            "--evidence",
            &conclusion,
        ],
        2,
    );
    assert_eq!(
        answerless["error"]["path"],
        json!("--answer"),
        "{answerless}"
    );
    let open = text(
        cwd,
        &[
            "question",
            "resolve",
            &ids[1],
            "--disposition",
            "open",
            "--reason",
            "x",
        ],
        2,
    );
    assert!(
        open.contains("expected one of: answered, inconclusive, deferred, superseded"),
        "{open}"
    );
    assert_eq!(snapshot(cwd), before, "no refusal writes");

    let cases: [(&str, &[&str], Value, Value); 4] = [
        (
            "answered",
            &[
                "--answer",
                "The callback wait held conn-7",
                "--reason",
                "The conclusion covers it",
                "--evidence",
                "@c1",
            ],
            json!("The callback wait held conn-7"),
            json!("The conclusion covers it"),
        ),
        (
            "inconclusive",
            &[
                "--disposition",
                "inconclusive",
                "--reason",
                "The log shows one timeout only",
                "--evidence",
                "@o2",
            ],
            Value::Null,
            json!("The log shows one timeout only"),
        ),
        (
            "deferred",
            &[
                "--disposition",
                "deferred",
                "--reason",
                "Waiting for the pool configuration",
            ],
            Value::Null,
            json!("Waiting for the pool configuration"),
        ),
        (
            "superseded",
            &[
                "--disposition",
                "superseded",
                "--reason",
                "The first question covers it",
            ],
            Value::Null,
            json!("The first question covers it"),
        ),
    ];
    for ((disposition, flags, answer, reason), id) in cases.iter().zip(&ids) {
        let args = [&["question", "resolve", id.as_str()][..], flags].concat();
        let receipt = json_of(cwd, &args, 0);
        assert_eq!(receipt["ok"], json!(true), "{receipt}");
        let body = question_body(cwd, id);
        assert_eq!(body["disposition"], json!(disposition), "{body}");
        assert_eq!(body["answer"], *answer, "{body}");
        assert_eq!(body["resolution_reason"], *reason, "{body}");
    }
    // A deferred question is answered later.
    text(
        cwd,
        &[
            "question",
            "resolve",
            &ids[2],
            "--answer",
            "It does: pool size 1",
            "--evidence",
            "@o2",
        ],
        0,
    );
    assert_eq!(
        question_body(cwd, &ids[2])["disposition"],
        json!("answered")
    );
    // An answered question stays answered: the core refuses, nothing written.
    let before = snapshot(cwd);
    let again = text(
        cwd,
        &[
            "question",
            "resolve",
            &ids[0],
            "--disposition",
            "inconclusive",
            "--reason",
            "Second thoughts",
        ],
        5,
    );
    assert!(again.contains("QUESTION_ALREADY_RESOLVED"), "{again}");
    assert_eq!(snapshot(cwd), before);
}

/// A batch line resolves the question citing a conclusion an earlier line
/// of the same batch creates: the core accepts the in-transaction reference.
/// A question created in the same batch cannot be resolved there, and the
/// refusal says to run the line after the batch.
#[test]
fn batch_line_resolves_with_a_conclusion_of_the_same_batch() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (question, _) = pool_case(cwd);

    let envelope = {
        let args = [
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "batch",
            "-",
            "--print-envelope",
        ];
        let lines = "\
c2: conclusion add 'Only conn-7 existed in the pool' --support @o2 --scope 'This log'
question resolve --answer 'The callback wait held conn-7' --evidence @c1 --evidence @c2
";
        let (code, stdout, _) = run(cwd, &args, Some(lines));
        assert_eq!(code, 0, "{stdout}");
        serde_json::from_str::<Value>(&stdout).unwrap()
    };
    assert_eq!(
        envelope["operations"][1]["payload"]["evidence_refs"][1],
        json!({"client_ref": "batch-c2"}),
        "{envelope}"
    );

    let receipt = batch(
        cwd,
        "\
c2: conclusion add 'Only conn-7 existed in the pool' --support @o2 --scope 'This log'
question resolve --answer 'The callback wait held conn-7' --evidence @c1 --evidence @c2
",
        0,
    );
    assert!(
        receipt.contains(&format!("{question}  revision 2")),
        "{receipt}"
    );
    let conclusions = json_of(cwd, &["conclusion", "list"], 0);
    let created = conclusions["records"][1]["id"].as_str().unwrap().to_owned();
    let body = question_body(cwd, &question);
    assert_eq!(body["disposition"], json!("answered"), "{body}");
    assert_eq!(
        body["evidence_refs"][1],
        json!({"id": created, "revision": 1})
    );

    let lines = "\
q2: question add 'Why is the pool size one?'
question resolve @q2 --disposition deferred --reason 'Needs the config'
";
    // The resolve line revises what the line before it creates, so the batch
    // needs two transactions (ADR 0032): --atomic refuses it, naming the line.
    let repair = "line 2: This batch needs 2 transactions, in order: line 2 \
                  (question resolve @q2 --disposition …) names @q2, which line 1 of this batch creates";
    let before = snapshot(cwd);
    let args = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "batch",
        "-",
        "--atomic",
    ];
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    assert_eq!(code, 2, "{stdout}\n{stderr}");
    assert!(
        stderr.contains(repair) || stdout.contains(repair),
        "{stdout}\n{stderr}"
    );
    assert_eq!(
        snapshot(cwd),
        before,
        "a refused --atomic batch writes nothing"
    );
    // Without --atomic the batch writes the question, then resolves it by
    // label in a second transaction.
    let parts = batch(cwd, lines, 0);
    assert!(
        parts.contains("Written as 2 transactions, in order:"),
        "{parts}"
    );
    let listed = json_of(cwd, &["question", "list"], 0);
    assert_eq!(
        listed["records"][1]["fields"]["disposition"],
        json!("deferred"),
        "{listed}"
    );
}

/// The rejection example: an answer without evidence is refused before
/// anything is written, and the repair is the exact command with the case's
/// question and conclusion; running that repair answers the question.
#[test]
fn rejection_names_the_exact_repair_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (question, conclusion) = pool_case(cwd);

    let before = snapshot(cwd);
    let refused = text(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
        ],
        2,
    );
    assert!(
        refused.contains(
            "--evidence: An answer needs the record it rests on: add --evidence with a conclusion, \
             decision or observation ID, prefix or batch @item."
        ),
        "{refused}"
    );
    assert!(
        refused.contains(&format!(
            "The case's conclusions: {conclusion} [authored_data]: \"The callback wait held the connection\"."
        )),
        "{refused}"
    );
    assert!(refused.contains("Nothing was written."), "{refused}");
    let failure = json_of(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
        ],
        2,
    );
    assert_eq!(failure["commit_status"], json!("not_committed"));
    let argv: Vec<String> =
        serde_json::from_value(failure["error"]["repair"]["argv"].clone()).unwrap();
    let workspace = argv[2].clone();
    let case = json_of(cwd, &["case", "list"], 0)["cases"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert_eq!(
        argv,
        [
            "investigation",
            "--workspace",
            &workspace,
            "--case",
            &case,
            "question",
            "resolve",
            &question,
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            &conclusion,
        ],
    );
    assert_eq!(snapshot(cwd), before, "the refusal writes nothing");

    // The repair, run as printed, answers the question.
    let repair: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    let repair = [&repair[..], &["--actor", ACTOR]].concat();
    let (code, stdout, stderr) = run(cwd, &repair, None);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert_eq!(
        question_body(cwd, &question)["disposition"],
        json!("answered")
    );
}

/// The help: the noun and its verbs under Reasoning in the root help's
/// index, its description in the full help (bn-2138), and the resolve help
/// with its defaults and examples.
#[test]
fn help_lists_the_question_noun_and_its_defaults() {
    let dir = tempfile::tempdir().unwrap();
    let (code, root, _) = run(dir.path(), &["--help"], None);
    assert_eq!(code, 0);
    let reasoning = root.split("  Reasoning:").nth(1).unwrap();
    let reasoning = reasoning.split("\n  Read and hand off:").next().unwrap();
    assert!(
        reasoning.contains(" question (add, resolve, list),"),
        "{reasoning}"
    );
    let (code, root, _) = run(dir.path(), &["docs", "help"], None);
    assert_eq!(code, 0);
    let reasoning = root.split("Reasoning:\n").nth(1).unwrap();
    let reasoning = reasoning.split("\n\n").next().unwrap();
    assert!(
        reasoning.contains(
            "  question       The case's questions and their answers: add, resolve, list"
        ),
        "{reasoning}"
    );
    let (code, help, _) = run(dir.path(), &["question", "resolve", "--help"], None);
    assert_eq!(code, 0);
    for expected in [
        "Usage: investigation question resolve [OPTIONS] [Q_ID]",
        "[Q_ID]  Question to resolve; default: the case's only open question",
        "--disposition <DISPOSITION>  How the question ends; defaults to answered when --answer is given. Choices: answered, inconclusive, deferred, superseded",
        "--reason <TEXT>              Why it ends so; defaults to the answer when answered, required otherwise",
        "--evidence <ID>              A conclusion, decision or observation behind it (repeatable; ID, prefix or batch @item); an answer needs one",
        "  investigation --workspace ./casework question resolve --answer 'Migration 0042 broke the deploy' --evidence <CONCL_ID>",
        "Next: investigation --workspace ./casework retrospective draft",
    ] {
        assert!(help.contains(expected), "{expected}\n---\n{help}");
    }
}

/// bn-7u50: a note on a question in the batch that resolves it binds to the
/// revision the batch has reached at the note's line. After the resolve it
/// is current; before the resolve it was written about the unresolved
/// question and stays needs_review (kept on purpose).
#[test]
fn a_note_binds_to_the_question_revision_at_its_line_of_the_batch() {
    // The annotation's effective freshness after the batch.
    let freshness = |cwd: &Path, receipt: &str| -> String {
        let note = receipt
            .split_whitespace()
            .find(|word| word.starts_with("ann-"))
            .unwrap()
            .to_owned();
        let shown = json_of(cwd, &["show", &note, "--depth", "full"], 0);
        shown["freshness"]["effective"]
            .as_str()
            .unwrap_or_else(|| panic!("{shown}"))
            .to_owned()
    };

    let after_dir = tempfile::tempdir().unwrap();
    let cwd = after_dir.path();
    let (question, _) = pool_case(cwd);
    let receipt = batch(
        cwd,
        &format!(
            "\
question resolve {question} --answer 'The callback wait held conn-7' --evidence @c1
n1: note add 'Resolved on the pool log alone' --on {question}
"
        ),
        0,
    );
    assert_eq!(freshness(cwd, &receipt), "current");

    let before_dir = tempfile::tempdir().unwrap();
    let cwd = before_dir.path();
    let (question, _) = pool_case(cwd);
    let receipt = batch(
        cwd,
        &format!(
            "\
n1: note add 'Written while the question was open' --on {question}
question resolve {question} --answer 'The callback wait held conn-7' --evidence @c1
"
        ),
        0,
    );
    assert_eq!(freshness(cwd, &receipt), "needs_review");
}
