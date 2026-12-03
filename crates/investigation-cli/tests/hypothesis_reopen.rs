//! bn-2bwy: a rejected hypothesis can be reopened when the basis of its
//! rejection is withdrawn. The dogfood sequence of the notes-drop case, with
//! noun commands only: reject a rival on the assessment that contradicts it,
//! retract that assessment, read the rejection as needs review in `next` and
//! the brief, reopen it, and read the reopened state in plain words in the
//! list, the brief and the report. Rejecting it again keeps every transition
//! in its history. `cargo test -- --nocapture` shows each command and its
//! output.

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

const RULE: &str = "hypothesis.disposition_needs_review";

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
    println!(
        "$ investigation {}\n  exit {code}\n{stdout}{stderr}",
        args.join(" ")
    );
    (code, stdout, stderr)
}

fn in_case<'a>(args: &[&'a str]) -> Vec<&'a str> {
    [&["--workspace", "casework", "--actor", ACTOR], args].concat()
}

/// `args` in the case workspace, as text; asserts success.
fn text(cwd: &Path, args: &[&str]) -> String {
    let (code, stdout, stderr) = run(cwd, &in_case(args), None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// `args` in the case workspace, as JSON; asserts success.
fn json_of(cwd: &Path, args: &[&str]) -> Value {
    let args = [&["--format", "json"], args].concat();
    let (code, stdout, stderr) = run(cwd, &in_case(&args), None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

/// The disposition gaps `next` reports, by subject.
fn disposition_gaps(cwd: &Path) -> Vec<Value> {
    let next = json_of(cwd, &["next"]);
    next["recommendations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|item| item["rule_id"] == RULE)
        .cloned()
        .collect()
}

fn dispose(cwd: &Path, lifecycle: &str, reason: &str, evidence: &str) -> (i32, String) {
    let (code, stdout, stderr) = run(
        cwd,
        &in_case(&[
            "hypothesis",
            "dispose",
            "@h2",
            "--lifecycle",
            lifecycle,
            "--reason",
            reason,
            "--evidence",
            evidence,
        ]),
        None,
    );
    (code, format!("{stdout}{stderr}"))
}

#[test]
fn a_rejection_whose_assessment_is_retracted_is_reopened_and_reads_so() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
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
o1: observation add 'Job 41 checked out conn-7 and waited for a callback' --source {source} --lines 1-2
o2: observation add 'The pool timed out with 0 free connections' --source {source} --lines 3
o3: observation add 'The callback released conn-7 at 12:00:45' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' \\
    --falsifier 'conn-7 is released before the timeout'
h2: hypothesis add 'A leak elsewhere exhausted the pool' --rival @h1
a1: assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 \\
    --reason 'The timeout falls inside the held checkout' \\
    --rival-expectation @h2:less_expected:'A leak would not release conn-7'
a2: assessment add @h2 --relation contradicts --evidence @o3 \\
    --reason 'conn-7 came back when the callback arrived' \\
    --rival-expectation @h1:more_expected:'The callback released it'
c1: conclusion add 'The callback wait held the connection' \\
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' \\
    --confirms @h1 --rules-out @h2
"
    );
    let (code, stdout, stderr) = run(cwd, &in_case(&["batch", "-"]), Some(&lines));
    assert_eq!(code, 0, "{stdout}\n{stderr}");

    // Reject the rival on the assessment that contradicts it.
    let (code, out) = dispose(cwd, "rejected_within_scope", "conn-7 came back", "@a2");
    assert_eq!(code, 0, "{out}");
    let hypothesis = json_of(cwd, &["hypothesis", "list"])["records"][1]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(disposition_gaps(cwd).is_empty());

    // A reviewer shows the assessment was flawed: it is retracted, and the
    // rejection now rests on nothing current.
    text(
        cwd,
        &[
            "assessment",
            "retract",
            "@a2",
            "--reason",
            "The release line belongs to another pool",
        ],
    );
    let gaps = disposition_gaps(cwd);
    assert_eq!(gaps.len(), 1, "{gaps:#?}");
    assert_eq!(gaps[0]["subject_refs"][0]["id"], hypothesis.as_str());
    let command = gaps[0]["commands"][0].as_array().unwrap();
    assert!(
        command.windows(3).any(|words| words[0] == "hypothesis"
            && words[1] == "dispose"
            && words[2] == hypothesis.as_str()),
        "{command:?}"
    );
    assert!(
        gaps[0]["purpose"].as_str().unwrap().contains("Reopen it"),
        "{gaps:#?}"
    );
    let brief = text(cwd, &["brief"]);
    assert!(
        brief.contains(&format!("gap:{RULE}:{hypothesis}")),
        "{brief}"
    );

    // Any other way out of the rejection is refused with the one there is.
    let (code, out) = dispose(cwd, "retired", "Set it aside", "@o3");
    assert_ne!(code, 0, "{out}");
    assert!(
        out.contains("There is no transition from rejected_within_scope to retired.")
            && out.contains("can only be reopened: lifecycle active"),
        "{out}"
    );

    // Reopen it, citing the retracted assessment.
    let (code, out) = dispose(
        cwd,
        "active",
        "The assessment that ruled it out was retracted",
        "@a2",
    );
    assert_eq!(code, 0, "{out}");
    assert!(disposition_gaps(cwd).is_empty());
    let list = text(cwd, &["hypothesis", "list"]);
    assert!(
        list.contains(&format!(
            "{hypothesis}  lifecycle active  reopened_from rejected_within_scope"
        )),
        "{list}"
    );
    let brief = text(cwd, &["brief", "--level", "standard"]);
    assert!(
        brief.contains(
            "(the hypothesis itself is open again, reopened after it was ruled out within this scope)"
        ),
        "{brief}"
    );
    let report = text(cwd, &["report"]);
    assert!(
        report.contains(
            "**Ruled out by this answer, but reopened:** the explanation itself was ruled out within this scope and is open again."
        ),
        "{report}"
    );

    // Rejected again on current evidence: the three transitions stay.
    let (code, out) = dispose(
        cwd,
        "rejected_within_scope",
        "conn-7 came back on this pool too",
        "@o3",
    );
    assert_eq!(code, 0, "{out}");
    let shown = json_of(cwd, &["show", &hypothesis, "--depth", "full"]);
    let record = &shown["record"];
    assert_eq!(record["header"]["revision"], 4, "{shown:#}");
    assert_eq!(record["header"]["history"], serde_json::json!([1, 2, 3]));
    assert!(record["body"].get("reopened_from").is_none(), "{shown:#}");
    for (revision, lifecycle) in [
        ("2", "rejected_within_scope"),
        ("3", "active"),
        ("4", "rejected_within_scope"),
    ] {
        let at = json_of(
            cwd,
            &["show", &hypothesis, "--at", revision, "--depth", "full"],
        );
        assert_eq!(at["record"]["body"]["lifecycle"], lifecycle, "{at:#}");
    }
    let reopened = json_of(cwd, &["show", &hypothesis, "--at", "3", "--depth", "full"]);
    assert_eq!(
        reopened["record"]["body"]["reopened_from"],
        serde_json::json!({"lifecycle": "rejected_within_scope", "revision": 2})
    );
}
