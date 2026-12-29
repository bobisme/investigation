//! bn-2uep (ADR 0029 addendum): several confirmed explanations under one
//! question are separate findings, not rivals of each other. The write
//! warning, `next`, `gaps audit`, `report draft` and `report check` read one
//! rule (`investigation_view::account`), so this drives them all on one case,
//! and again once the conclusions really disagree.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

const LOG: &str = "\
tom reads a record of the other firm: 200
dana reads the report of the other firm: 200
tom resubmits a returned claim: approved
tom signs in with a wrong password: 401
";

fn run(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, Value) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(["--actor", ACTOR, "--format", "json"])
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
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    (
        output.status.code().unwrap_or(-1),
        serde_json::from_str(&stdout).unwrap_or_else(|e| panic!("{args:?} {e}: {stdout}{stderr}")),
    )
}

fn ok(cwd: &Path, args: &[&str], stdin: Option<&str>) -> Value {
    let (code, value) = run(cwd, args, stdin);
    assert_eq!(code, 0, "{args:?}: {value:#}");
    value
}

/// Three confirmed findings and one answer that confirms no hypothesis, all
/// under the case's one question. Returns the batch receipt.
fn findings(cwd: &Path) -> Value {
    std::fs::write(cwd.join("log.txt"), LOG).unwrap();
    std::fs::write(cwd.join("task.txt"), "Look for faults in the test copy.\n").unwrap();
    ok(
        cwd,
        &["start", "What faults are there?", "--attach", "task.txt"],
        None,
    );
    ok(
        cwd,
        &["batch", "-"],
        Some(
            "\
s1: source add log.txt
o1: observation add 'Tom read a record of the other firm' --source @s1 --lines 1
o2: observation add 'Dana read the report of the other firm' --source @s1 --lines 2
o3: observation add 'A returned claim came back approved' --source @s1 --lines 3
o4: observation add 'A wrong password was refused' --source @s1 --lines 4
h1: hypothesis add 'The record read does not check the firm' --falsifier 'A refusal'
h2: hypothesis add 'The report trusts the caller' --falsifier 'A refusal'
h3: hypothesis add 'A return keeps the approval' --falsifier 'It waits for approval'
assessment add @h1 --relation supports --evidence @o1 --reason 'The record came back'
assessment add @h2 --relation supports --evidence @o2 --reason 'The report came back'
assessment add @h3 --relation supports --evidence @o3 --reason 'No approval was made'
c1: conclusion add 'Any user can read a record of another firm' --confirms @h1 --support @o1 --scope 'The test copy' --caveat 'One pair of firms'
c2: conclusion add 'An owner can read a report of another firm' --confirms @h2 --support @o2 --scope 'The test copy' --caveat 'One pair of firms'
c3: conclusion add 'A returned claim is approved again' --confirms @h3 --support @o3 --scope 'The test copy' --caveat 'One claim'
c4: conclusion add 'Sign-in refuses a wrong password' --support @o4 --would-change 'A wrong password is accepted' --scope 'The test copy' --caveat 'One password'
",
        ),
    )
}

fn id(receipt: &Value, label: &str) -> String {
    receipt["items"][label].as_str().unwrap().to_owned()
}

/// The hypotheses each reader of the rule still asks about: the finishing
/// step, the audit check and the draft's "What else we considered".
fn asked(cwd: &Path) -> [bool; 3] {
    let next = ok(cwd, &["next"], None);
    let step = next["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .any(|step| step["rule_id"] == "conclusion.rivals_unaddressed");
    let (_, audit) = run(cwd, &["gaps", "audit"], None);
    let finding = audit["checks"]
        .as_array()
        .unwrap()
        .iter()
        .any(|check| check["check_id"] == "conclusion.rivals_unaddressed");
    let considered = draft(cwd).contains("## What else we considered");
    [step, finding, considered]
}

fn draft(cwd: &Path) -> String {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(["--actor", ACTOR, "report", "draft"])
        .output()
        .unwrap();
    assert!(output.status.success());
    String::from_utf8(output.stdout).unwrap()
}

/// The problems of a report that names each hypothesis only as confirmed.
fn problems(cwd: &Path, receipt: &Value) -> Vec<String> {
    let name = |label: &str| id(receipt, label);
    std::fs::write(
        cwd.join("report.md"),
        format!(
            "# Faults\n\n**Draft.** Four answers.\n\n\
             One pair of firms, one claim and one password were tried.\n\n\
             - `{}` confirms `{}`.\n- `{}` confirms `{}`.\n- `{}` confirms `{}`.\n\
             - A wrong password was refused (`{}`).\n",
            name("c1"),
            name("h1"),
            name("c2"),
            name("h2"),
            name("c3"),
            name("h3"),
            name("c4"),
        ),
    )
    .unwrap();
    let (_, checked) = run(cwd, &["report", "check", "report.md"], None);
    checked["error"]["actual"]["problems"]
        .as_array()
        .into_iter()
        .flatten()
        .map(|problem| problem["problem"].as_str().unwrap().to_owned())
        // The finishing steps of an open case are another test's subject.
        .filter(|problem| problem.contains("hyp-"))
        .collect()
}

#[test]
fn separate_confirmed_findings_are_not_rivals_until_the_answers_disagree() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let receipt = findings(cwd);
    assert!(
        !receipt["warnings"].to_string().contains("not addressed"),
        "{:#}",
        receipt["warnings"]
    );
    assert_eq!(asked(cwd), [false; 3]);
    assert_eq!(problems(cwd, &receipt), Vec::<String>::new());

    // The report answer now rules out what the record answer confirms: a real
    // conflict, which the other answers no longer read as settled.
    let (c2, h1, h2) = (id(&receipt, "c2"), id(&receipt, "h1"), id(&receipt, "h2"));
    ok(
        cwd,
        &[
            "conclusion",
            "amend",
            &c2,
            "--confirms",
            &h2,
            "--rules-out",
            &h1,
            "--reason",
            "They disagree",
        ],
        None,
    );
    assert_eq!(asked(cwd), [true; 3]);
    let asked_for = problems(cwd, &receipt);
    assert!(
        asked_for.iter().any(|problem| problem.contains(&h1)),
        "{asked_for:?}"
    );
}

#[test]
fn a_superseded_confirmer_leaves_its_explanation_open() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let receipt = findings(cwd);
    assert_eq!(asked(cwd), [false; 3]);
    // The sign-in answer replaces the record answer, and confirms nothing.
    ok(
        cwd,
        &[
            "conclusion",
            "supersede",
            &id(&receipt, "c1"),
            "--by",
            &id(&receipt, "c4"),
            "--reason",
            "Withdrawn",
        ],
        None,
    );
    assert_eq!(asked(cwd), [true; 3]);
}
