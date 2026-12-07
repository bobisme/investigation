//! bn-26ba (ADR 0031 addendum): a closed case whose answer has an open
//! objection or a validation that went stale after the close is reopened to
//! act on it, and nothing reopens it on its own.
//!
//! The close4 shape (1202 r0009, 1203 r0012, 1204 r0008, 1204 r0010): the
//! investigator validates on its own same-session self-review, resolves the
//! question and closes; then the reviewer objects, or a later record makes
//! the validation stale. `next` leads with `case reopen --reason TEXT` and
//! names why, `gaps list` gives the same commands, `report draft` says the
//! case must be reopened to finish, and the receipts of the close and of the
//! objection say what they mean. `cargo test --test closed_case_reopen --
//! --nocapture` shows each command and its output.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";
const REVIEWER: &str = "agent:reviewer";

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
        println!("    {line}");
    }
    (code, stdout, stderr)
}

/// Text output and stderr of a command by `actor`.
fn text_as(cwd: &Path, actor: &str, args: &[&str]) -> (String, String) {
    let args = [&["--workspace", "casework", "--actor", actor], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    (stdout, stderr)
}

fn json_as(cwd: &Path, actor: &str, args: &[&str]) -> Value {
    let args = [
        &[
            "--workspace",
            "casework",
            "--actor",
            actor,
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

fn json_of(cwd: &Path, args: &[&str]) -> Value {
    json_as(cwd, ACTOR, args)
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap().to_owned())
        .collect()
}

fn warnings(receipt: &Value) -> String {
    receipt["warnings"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join("\n")
        })
        .unwrap_or_default()
}

fn created(receipt: &Value) -> String {
    receipt["created"][0]["id"].as_str().unwrap().to_owned()
}

fn lifecycle(cwd: &Path, case: &str) -> String {
    json_of(cwd, &["case", "list"])["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["id"] == case)
        .and_then(|entry| entry["state"].as_str())
        .unwrap_or_else(|| panic!("no lifecycle for {case}"))
        .to_owned()
}

struct Closed {
    case: String,
    conclusion: String,
    hypothesis: String,
    evidence: String,
    self_review: String,
    close_receipt: Value,
}

/// The close4 shape: the investigator's answer, validated on its own
/// same-session self-review, its question resolved and the case closed.
fn closed_case(cwd: &Path) -> Closed {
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
    let lines = format!(
        "\
o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source {source} --lines 1-2
o2: observation add 'The pool then ran out of connections' --source {source} --lines 3
o3: observation add 'Job 41 released conn-7 only when the callback arrived' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' --falsifier 'A free connection during the wait'
a1: assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 --reason 'The timeout falls inside the held checkout'
c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' --confirms @h1 --would-change 'A free connection during the wait'
"
    );
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "batch",
            "-",
        ],
        Some(&lines),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let receipt: Value = serde_json::from_str(&stdout).unwrap();
    let item = |label: &str| receipt["items"][label].as_str().unwrap().to_owned();
    let (conclusion, hypothesis, evidence) = (item("c1"), item("h1"), item("o3"));
    json_of(cwd, &["conclusion", "request-review", &conclusion]);
    let self_review = created(&json_of(
        cwd,
        &[
            "review",
            "submit",
            &conclusion,
            "--verdict",
            "supports",
            "--method",
            "Re-read the log",
            "--isolation",
            "same_session_self_review",
        ],
    ));
    json_of(
        cwd,
        &[
            "conclusion",
            "validate",
            &conclusion,
            "--review",
            &self_review,
        ],
    );
    let question = json_of(cwd, &["next"])["finishing"]["steps"][0]["subject_refs"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    json_of(
        cwd,
        &[
            "question",
            "resolve",
            &question,
            "--answer",
            "The callback wait",
            "--evidence",
            &conclusion,
        ],
    );
    let retrospective = created(&json_of(
        cwd,
        &[
            "retrospective",
            "record",
            "--method",
            "Log tracing",
            "--worked",
            "Read the log line by line",
            "--none-misled",
            "One log",
            "--residual",
            "Other jobs",
            "--costs",
            "Minutes",
            "--no-lesson-reason",
            "Small case",
        ],
    ));
    let close_receipt = json_of(
        cwd,
        &[
            "case",
            "close",
            "--outcome",
            "answered",
            "--reason",
            "Answered",
            "--retrospective-ref",
            &retrospective,
        ],
    );
    let case = close_receipt["updated"]
        .as_array()
        .unwrap()
        .iter()
        .chain(close_receipt["created"].as_array().unwrap())
        .filter_map(|change| change["id"].as_str())
        .find(|id| id.starts_with("case-"))
        .unwrap_or_else(|| panic!("{close_receipt:#}"))
        .to_owned();
    Closed {
        case,
        conclusion,
        hypothesis,
        evidence,
        self_review,
        close_receipt,
    }
}

fn reopen_args() -> Vec<String> {
    ["case", "reopen", "--reason", "TEXT"]
        .map(str::to_owned)
        .to_vec()
}

/// The reviewer objects after the close: every surface leads with the
/// reopen and names the objection; nothing reopens the case on its own.
#[test]
fn an_objection_after_the_close_leads_with_case_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let closed = closed_case(cwd);
    let (case, c1) = (&closed.case, &closed.conclusion);

    // The close says the answer rests on its author's self-review alone.
    let note = warnings(&closed.close_receipt);
    assert!(
        note.contains(&format!(
            "{c1} is validated only on its author's same-session self-review ({})",
            closed.self_review
        )) && note.contains("case reopen --reason TEXT"),
        "{note}"
    );

    // Closed and finished: no finishing steps, the report step.
    let before = json_of(cwd, &["next"]);
    assert_eq!(before.get("finishing"), None);
    assert!(before["report_step"].is_object());

    // The reviewer objects.
    let raised = json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            c1,
            "The log covers one job only",
            "--scope",
            "Job coverage",
            "--severity",
            "material",
            "--would-settle",
            "A second job log",
        ],
    );
    let objection = created(&raised);
    let note = warnings(&raised);
    assert!(
        note.contains(&format!(
            "Case {case} is closed, but conclusion {c1} has an open objection ({objection})"
        )) && note.contains("To act on it, reopen the case first: ")
            && note.contains(&format!("--case {case} case reopen --reason TEXT")),
        "{note}"
    );

    // next: the reopen leads, with why, then the review and the close.
    let next = json_of(cwd, &["next"]);
    let finishing = &next["finishing"];
    assert_eq!(finishing["status"], "reopen", "{finishing:#}");
    let first = &finishing["steps"][0];
    assert_eq!(first["rule_id"], "conclusion.disputed");
    assert_eq!(first["ready"], true);
    assert_eq!(strings(&first["commands"][0]["args"]), reopen_args());
    assert_eq!(
        strings(&first["commands"][1]["args"])[..3],
        ["review", "submit", c1.as_str()]
    );
    let summary = first["summary"].as_str().unwrap();
    assert!(
        summary.starts_with(&format!(
            "Case {case} is closed, but conclusion {c1} has an open objection ({objection}). Reopen the case to act on it"
        )),
        "{summary}"
    );
    let last = finishing["steps"].as_array().unwrap().last().unwrap();
    assert_eq!(last["rule_id"], "case.answered_not_closed");
    assert_eq!(last["ready"], false);
    // The objection came after the retrospective, so it is recorded again
    // first; that step waits for the reopen.
    assert_eq!(last["waits_for"], "retrospective_missing");
    let retrospective = &finishing["steps"][1];
    assert_eq!(
        retrospective["rule_id"],
        "case.ready_to_close_without_retrospective"
    );
    assert_eq!(retrospective["waits_for"], "answer_needs_review");
    // No finishing rule reports a gap on the closed case: only the step
    // that reopens it is ready.
    let ready: Vec<&Value> = finishing["steps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|step| step["ready"] == true)
        .collect();
    assert_eq!(ready.len(), 1, "{finishing:#}");
    let recommendation = &next["recommendations"][0];
    assert_eq!(recommendation["rule_id"], "conclusion.disputed");
    assert_eq!(recommendation["finishing_step"], 1);
    let run_first = strings(&recommendation["commands"][0]);
    assert!(run_first.ends_with(&reopen_args()), "{run_first:?}");
    assert!(next.get("report_step").is_none(), "{next:#}");
    let (text, _) = text_as(cwd, ACTOR, &["next"]);
    let first_run = text
        .lines()
        .find(|line| line.trim_start().starts_with("Run: "))
        .unwrap();
    assert!(
        first_run.ends_with(&format!("--case {case} case reopen --reason TEXT")),
        "{text}"
    );
    assert!(text.contains("1. now: Case "), "{text}");
    assert!(text.contains("after step 1"), "{text}");
    assert!(!text.contains("Report: "), "{text}");

    // gaps list gives the gap the commands next gives.
    let listed = json_of(cwd, &["gaps", "list"]);
    let gap = listed["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|gap| gap["gap_id"] == first["gap_id"])
        .unwrap_or_else(|| panic!("{listed:#}"));
    let from_next: Vec<Vec<String>> = first["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|command| strings(&command["argv"]))
        .collect();
    let from_gaps: Vec<Vec<String>> = gap["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(strings)
        .collect();
    assert_eq!(from_gaps, from_next);

    // report draft: the case must be reopened to finish, with the command.
    let draft = json_of(cwd, &["report", "draft"]);
    assert_eq!(draft["status"], "draft");
    assert_eq!(draft["finishing"]["status"], "reopen");
    let (_, stderr) = text_as(cwd, ACTOR, &["report", "draft"]);
    assert!(
        stderr.contains("The case is closed, but its answer has an open objection or a validation that needs review, so it must be reopened to finish: ")
            && stderr.contains(&format!("--case {case} case reopen --reason TEXT. Then take the steps below")),
        "{stderr}"
    );
    assert!(
        draft["draft"]
            .as_str()
            .unwrap()
            .contains("so it must be reopened to finish")
    );

    // Nothing reopened it.
    assert_eq!(lifecycle(cwd, case), "closed");

    // Following step 1: the reopen, then the review next gives.
    json_of(
        cwd,
        &["case", "reopen", "--reason", "The reviewer objected"],
    );
    let next = json_of(cwd, &["next"]);
    assert_eq!(next["finishing"]["status"], "draft");
    let first = &next["finishing"]["steps"][0];
    assert_eq!(first["rule_id"], "conclusion.disputed");
    assert_eq!(
        strings(&first["commands"][0]["args"])[..2],
        ["review", "submit"]
    );
}

/// A later record makes the validation stale after the close: the reopen
/// leads and says the validation is stale, and why.
#[test]
fn a_validation_gone_stale_after_the_close_leads_with_case_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let closed = closed_case(cwd);
    let (case, c1) = (&closed.case, &closed.conclusion);
    let assessed = json_as(
        cwd,
        REVIEWER,
        &[
            "assessment",
            "add",
            &closed.hypothesis,
            "--relation",
            "contradicts",
            "--evidence",
            &closed.evidence,
            "--reason",
            "The release at the callback could be coincidence",
        ],
    );
    let assessment = created(&assessed);
    let next = json_of(cwd, &["next"]);
    assert_eq!(next["finishing"]["status"], "reopen");
    let first = &next["finishing"]["steps"][0];
    assert_eq!(first["rule_id"], "freshness.needs_review");
    assert_eq!(strings(&first["commands"][0]["args"]), reopen_args());
    let summary = first["summary"].as_str().unwrap();
    assert!(
        summary.starts_with(&format!(
            "Case {case} is closed, but the validation of conclusion {c1} is stale: contrary assessment: {assessment}"
        )),
        "{summary}"
    );
    assert_eq!(
        next["recommendations"][0]["rule_id"],
        "freshness.needs_review"
    );
    assert_eq!(lifecycle(cwd, case), "closed");
}

/// A review that objects without raising an objection, on a closed case:
/// its receipt says the case is closed and names the reopen. A supporting
/// review says nothing of it.
#[test]
fn a_review_on_a_closed_case_says_acting_on_it_needs_a_reopen() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let closed = closed_case(cwd);
    let (case, c1) = (&closed.case, &closed.conclusion);
    let review = |verdict: &str| {
        json_as(
            cwd,
            REVIEWER,
            &[
                "review",
                "submit",
                c1,
                "--verdict",
                verdict,
                "--method",
                "Checked the log",
                "--isolation",
                "fresh_context_unblinded",
            ],
        )
    };
    let note = warnings(&review("supports"));
    assert!(!note.contains("reopen"), "{note}");
    let note = warnings(&review("objects"));
    assert!(
        note.contains(&format!(
            "Case {case} is closed. The review is recorded, but a closed case and its report do not act on what is recorded after the close. To act on it, reopen the case first: "
        )) && note.contains(&format!("--case {case} case reopen --reason TEXT")),
        "{note}"
    );
}

/// A batch of `lines` in the case workspace: exit code and both streams.
fn batch_lines(cwd: &Path, lines: &str) -> (i32, String) {
    let (code, stdout, stderr) = run(
        cwd,
        &["--workspace", "casework", "--actor", ACTOR, "batch", "-"],
        Some(lines),
    );
    (code, format!("{stdout}\n{stderr}"))
}

/// bn-1eqd: a note on the case after `case reopen` in one batch binds to the
/// revision the reopen wrote, so it is current once the batch commits; a
/// second change to the case in the same batch is refused by line, not as a
/// duplicate precondition of the whole batch.
#[test]
fn a_note_after_a_case_reopen_in_a_batch_binds_to_the_reopened_revision() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let closed = closed_case(cwd);
    let case = &closed.case;
    let (code, out) = batch_lines(
        cwd,
        &format!(
            "\
case reopen --reason 'New evidence'
n1: note add 'Reopened to look again' --on {case}
case pause --reason 'Waiting for a log'
"
        ),
    );
    assert_eq!(code, 8, "{out}");
    assert!(
        out.contains("Line 3") && out.contains("changes the case again"),
        "{out}"
    );
    assert_eq!(lifecycle(cwd, case), "active");
    let note = out
        .split_whitespace()
        .find(|word| word.starts_with("ann-"))
        .unwrap_or_else(|| panic!("{out}"));
    let shown = json_of(cwd, &["show", note, "--depth", "full"]);
    assert_eq!(shown["freshness"]["effective"], "current", "{shown}");
}
