//! bn-2lrc: a cleanly finished case reads `closed / current`. On the pool
//! case of bn-3n92 the brief read `closed / needs_review` right after a clean
//! close and listed the hypothesis the conclusion rests on and the
//! just-recorded retrospective as affected: resolving the question was a
//! material revision to every hypothesis that addresses it, and the
//! retrospective inherited that through its read set (freshness rules
//! version 9). A conclusion that confirms and rules out hypotheses (ADR 0029)
//! still ends current when the ruled-out rival is disposed (rules version 11).
//! Every step is a noun command or a batch line; no JSON
//! transaction. Each step logs its command, exit code and output;
//! `cargo test -- --nocapture` shows them.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

/// One logged run of the binary in `cwd`.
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
    if let Some(text) = stdin {
        println!("  stdin:\n{}", indent(text));
    }
    println!("  exit {code}");
    if !stdout.trim().is_empty() {
        println!("  stdout:\n{}", indent(&stdout));
    }
    if !stderr.trim().is_empty() {
        println!("  stderr:\n{}", indent(&stderr));
    }
    (code, stdout, stderr)
}

fn indent(text: &str) -> String {
    text.trim_end()
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `args` in the case workspace, as text; asserts success.
fn text(cwd: &Path, args: &[&str]) -> String {
    let args = [&["--workspace", "casework", "--actor", ACTOR], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// `args` in the case workspace, as JSON; asserts success.
fn json_of(cwd: &Path, args: &[&str]) -> Value {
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
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn batch(cwd: &Path, lines: &str) -> String {
    let args = ["--workspace", "casework", "--actor", ACTOR, "batch", "-"];
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    assert_eq!(code, 0, "{lines}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// The brief's first line and its overview.
fn state(cwd: &Path) -> (String, Value) {
    let brief = text(cwd, &["brief"]);
    let head = brief.lines().next().unwrap().to_owned();
    let overview = json_of(cwd, &["brief"])["freshness"]["overview"].clone();
    println!("  state: {head}\n  overview: {overview}");
    (head, overview)
}

fn assert_current(cwd: &Path, step: &str) {
    let (head, overview) = state(cwd);
    assert!(head.contains("/ current"), "after {step}: {head}");
    assert_eq!(overview["needs_review"], 0, "after {step}: {overview}");
    assert_eq!(overview["disputed"], 0, "after {step}: {overview}");
    assert_eq!(overview["affected"], serde_json::json!([]), "{overview}");
}

/// The pool case up to its validated conclusion: start, the evidence batch
/// of bn-3n92, review and validation. The case is current at each step.
fn validated_pool_case(cwd: &Path) {
    validated_pool_case_with(cwd, "");
}

/// The pool case with `relations` added to its conclusion line, such as
/// `--confirms @h1 --rules-out @h2` (ADR 0029).
fn validated_pool_case_with(cwd: &Path, relations: &str) {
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
    let source = json_of(cwd, &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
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
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' {relations}
"
        ),
    );
    assert_current(cwd, "the evidence batch");
    text(cwd, &["conclusion", "request-review", "@c1"]);
    let review = json_of(
        cwd,
        &[
            "review",
            "submit",
            "@c1",
            "--verdict",
            "supports",
            "--method",
            "Re-read pool.log lines 1-4 against each cited observation",
            "--isolation",
            "same_session_self_review",
        ],
    );
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    text(cwd, &["conclusion", "validate", "@c1", "--review", &review]);
    assert_current(cwd, "validation");
}

/// The rest of the clean finish: dispose of the rival, resolve the question
/// with the conclusion, record the retrospective and close on it.
fn finish(cwd: &Path) {
    text(
        cwd,
        &[
            "hypothesis",
            "dispose",
            "@h2",
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "conn-7 came back when the callback arrived",
            "--evidence",
            "@o3",
        ],
    );
    text(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            "@c1",
        ],
    );
    let retrospective = json_of(
        cwd,
        &[
            "retrospective",
            "record",
            "--method",
            "Log tracing",
            "--worked",
            "Rejected the leak on the release line",
            "--none-misled",
            "Every step held",
            "--costs",
            "Ten minutes",
            "--no-lesson-reason",
            "One log of one job",
        ],
    );
    let retrospective = retrospective["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    // The account cites the rejected rival, whose question it answers.
    let body = json_of(cwd, &["show", &retrospective, "--depth", "full"]);
    let read_set = body["record"]["body"]["read_set"].to_string();
    assert!(read_set.contains("hyp-"), "{body}");
    text(
        cwd,
        &[
            "case",
            "close",
            "--outcome",
            "answered",
            "--reason",
            "The callback wait held conn-7",
            "--retrospective-ref",
            &retrospective,
        ],
    );
}

/// DONE WHEN of bn-2lrc: the pool case reads `closed / current` after a
/// clean close, and at every step of the finish.
#[test]
fn the_pool_case_reads_closed_current_after_a_clean_close() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    validated_pool_case(cwd);
    finish(cwd);
    let (head, _) = state(cwd);
    assert!(head.contains("closed / current"), "{head}");
    assert_current(cwd, "case close");
    let brief = text(cwd, &["brief"]);
    assert!(
        brief.contains("freshness  current 15  needs_review 0  disputed 0\n"),
        "{brief}"
    );
}

/// Genuine staleness still shows: a supporting observation corrected after
/// validation leaves the conclusion and the closed case `needs_review`.
#[test]
fn a_correction_after_validation_still_reads_needs_review_when_closed() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    validated_pool_case(cwd);
    text(
        cwd,
        &[
            "observation",
            "correct",
            "@o1",
            "Job 41 checked out conn-7 and then awaited a callback",
            "--reason",
            "The statement named the order of the two lines",
        ],
    );
    let conclusion = json_of(cwd, &["conclusion", "list"])["records"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    finish(cwd);
    let (head, overview) = state(cwd);
    assert!(head.contains("closed / needs_review"), "{head}");
    assert!(
        overview["affected"]
            .as_array()
            .unwrap()
            .iter()
            .any(|reference| reference["id"] == conclusion.as_str()),
        "{overview}"
    );
    let shown = json_of(cwd, &["show", &conclusion, "--depth", "full"]);
    assert_eq!(
        shown["freshness"]["label"], "validated / needs_review",
        "{shown}"
    );
}

/// bn-327l (rules version 11): a conclusion that confirms h1 and rules out
/// h2 is not staled by the expected follow-up, disposing h2 rejected; the
/// pool finish still ends `closed / current`.
#[test]
fn a_conclusion_that_rules_out_the_rival_reads_closed_current_after_a_clean_close() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    validated_pool_case_with(cwd, "--confirms @h1 --rules-out @h2");
    let conclusion = json_of(cwd, &["conclusion", "list"])["records"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let shown = json_of(cwd, &["show", &conclusion, "--depth", "full"]);
    assert!(
        shown["record"]["body"]["ruled_out_refs"].is_array(),
        "{shown}"
    );
    finish(cwd);
    let (head, _) = state(cwd);
    assert!(head.contains("closed / current"), "{head}");
    assert_current(cwd, "case close");
}

/// Genuine staleness of the relations: a confirmed hypothesis retired after
/// validation, or a ruled-out rival newly supported, leaves the conclusion
/// `validated / needs_review`.
#[test]
fn a_retired_explanation_or_a_newly_supported_rival_stales_the_conclusion() {
    for step in ["retire", "support"] {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path();
        validated_pool_case_with(cwd, "--confirms @h1 --rules-out @h2");
        let conclusion = json_of(cwd, &["conclusion", "list"])["records"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        match step {
            "retire" => text(
                cwd,
                &[
                    "hypothesis",
                    "dispose",
                    "@h1",
                    "--lifecycle",
                    "retired",
                    "--reason",
                    "The log is from another pool",
                ],
            ),
            _ => text(
                cwd,
                &[
                    "assessment",
                    "add",
                    "@h2",
                    "--relation",
                    "supports",
                    "--evidence",
                    "@o2",
                    "--reason",
                    "0 free connections fits a leak",
                    "--rival-expectation",
                    "@h1:equally_expected:A held connection also leaves 0 free",
                ],
            ),
        };
        let shown = json_of(cwd, &["show", &conclusion, "--depth", "full"]);
        assert_eq!(
            shown["freshness"]["label"], "validated / needs_review",
            "after {step}: {shown}"
        );
        let trigger = &shown["freshness"]["reasons"][0]["trigger"]["kind"];
        let expected = if step == "retire" {
            "retired"
        } else {
            "contrary_assessment"
        };
        assert_eq!(trigger, expected, "after {step}: {shown}");
    }
}
