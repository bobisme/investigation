//! bn-2kek: `investigation batch`, the flag repairs agents tripped on, and the
//! bn-fvt3 defects (envelope fill, named decode errors, receipt without an
//! actor, the duplicate-source warning, `conclusion amend`, compact schema).

use std::{
    io::Write as _,
    path::Path,
    process::{Command, Output, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:batch-test";

fn invoke(cwd: &Path, args: &[&str], stdin: Option<&str>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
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
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}

/// Run in the workspace with the test actor; JSON output.
fn json(cwd: &Path, args: &[&str], stdin: Option<&str>, exit: i32) -> Value {
    let output = invoke(
        cwd,
        &[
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
        .concat(),
        stdin,
    );
    assert_eq!(output.status.code(), Some(exit), "{args:?}: {output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// Run in the workspace with the test actor; text output.
fn text(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String) {
    let output = invoke(
        cwd,
        &[&["--workspace", "casework", "--actor", ACTOR], args].concat(),
        stdin,
    );
    let mut out = String::from_utf8(output.stdout).unwrap();
    out.push_str(&String::from_utf8(output.stderr).unwrap());
    (output.status.code().unwrap(), out)
}

/// A workspace with one case on deploy.log; returns the source ID.
fn casework(cwd: &Path) -> String {
    std::fs::write(
        cwd.join("deploy.log"),
        "deploy started\nERROR migration 0042 failed: column region exists\ndeploy aborted\n",
    )
    .unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
        None,
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    json(
        cwd,
        &[
            "start",
            "Why did the deploy fail?",
            "--attach",
            "deploy.log",
        ],
        None,
        0,
    );
    json(cwd, &["source", "list"], None, 0)["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn ids(listing: &Value) -> Vec<String> {
    listing["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_batch_writes_every_line_in_one_transaction() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let lines = format!(
        "# the evidence\n\
         o1: observation add 'Migration 0042 failed' --source {source} --quote 'migration 0042 failed' --validity valid --limitations '[\"One run\"]'\n\
         h1: hypothesis add 'The migration ran twice' \\\n  --falsifier 'Only one run is logged'\n\
         assessment add @h1 --relation supports --evidence @o1 --reason 'The column already existed'\n\
         investigation conclusion add 'Migration 0042 broke the deploy' --support @1 --scope 'The 14:02 deploy' --significance 'Fix it first' --limitations 'One log'\n"
    );
    let receipt = json(
        cwd,
        &["batch", "-", "--command-id", "batch-1"],
        Some(&lines),
        0,
    );
    // One transaction: the question the case lacked, then four records.
    assert_eq!(receipt["created"].as_array().unwrap().len(), 5, "{receipt}");
    let items = &receipt["items"];
    let observation = items["o1"].as_str().unwrap();
    let hypothesis = items["h1"].as_str().unwrap();
    assert!(observation.starts_with("obs-"), "{items}");
    assert!(hypothesis.starts_with("hyp-"), "{items}");
    assert!(
        items["3"].as_str().unwrap().starts_with("assess-"),
        "{items}"
    );
    assert!(
        items["4"].as_str().unwrap().starts_with("concl-"),
        "{items}"
    );

    let assessments = json(cwd, &["assessment", "list"], None, 0);
    let listed = assessments.to_string();
    assert!(
        listed.contains(observation) && listed.contains(hypothesis),
        "{listed}"
    );
    let conclusion = json(
        cwd,
        &["show", items["4"].as_str().unwrap(), "--depth", "full"],
        None,
        0,
    );
    assert!(conclusion.to_string().contains("One log"), "{conclusion}");

    // The same command ID with the same lines is the identical retry.
    let retried = json(
        cwd,
        &["batch", "-", "--command-id", "batch-1"],
        Some(&lines),
        0,
    );
    assert_eq!(retried["transaction_id"], receipt["transaction_id"]);
    assert_eq!(ids(&json(cwd, &["observation", "list"], None, 0)).len(), 1);

    // The text receipt names each item and points at the next batch.
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some("note add 'Check the schema history' --on @x\nn: note add 'Recheck'\n"),
    );
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("No earlier line of this batch is @x"), "{out}");
    let (exit, out) = text(cwd, &["batch", "-"], Some("n1: hypothesis add 'H2'\n"));
    assert_eq!(exit, 0, "{out}");
    assert!(out.contains("Items: @n1 hyp-"), "{out}");
    assert!(out.contains("Next: more writes in another batch"), "{out}");
}

#[test]
fn a_refused_line_writes_nothing_and_every_refusal_names_its_line() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let lines = format!(
        "o1: observation add 'Migration 0042 failed' --source {source} --quote 'migration 0042 failed' --validity valid\n\
         h1: hypothesis add 'The migration ran twice'\n\
         brief\n\
         hypothesis amend @h1 --statement 'Ran three times' --reason r\n"
    );
    let (exit, out) = text(cwd, &["batch", "-"], Some(&lines));
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("Line 3 (brief)"), "{out}");
    assert!(out.contains("is not a write a batch holds"), "{out}");
    assert!(out.contains("Line 4"), "{out}");
    assert!(out.contains("revises a committed record"), "{out}");
    assert!(
        ids(&json(cwd, &["observation", "list"], None, 0)).is_empty(),
        "a refused batch wrote"
    );
    // A store refusal at commit names its line too: the quote is not in the file.
    let lines = format!(
        "hypothesis add 'H'\nobservation add 'X' --source {source} --quote 'not in the file at all'\n"
    );
    let (exit, out) = text(cwd, &["batch", "-"], Some(&lines));
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("Line 2"), "{out}");
    assert!(ids(&json(cwd, &["hypothesis", "list"], None, 0)).is_empty());
    // A batch holds writes of its own case only.
    let (exit, out) = text(cwd, &["batch", "-"], Some("source add deploy.log\n"));
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("cannot be part of a batch"), "{out}");
}

#[test]
fn misplaced_observation_flags_repair_to_the_right_field() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    let refused = json(
        cwd,
        &["hypothesis", "add", "H", "--limitations", "[\"one log\"]"],
        None,
        2,
    );
    let argv = refused["error"]["repair"]["argv"].to_string();
    assert!(
        argv.contains("\"--applicability\",\"one log\""),
        "{refused}"
    );
    let refused = json(
        cwd,
        &["hypothesis", "add", "H", "--validity", "valid"],
        None,
        2,
    );
    assert!(
        !refused["error"]["repair"]["argv"]
            .to_string()
            .contains("--validity"),
        "{refused}"
    );
    let refused = json(
        cwd,
        &[
            "assessment",
            "add",
            "hyp-x",
            "--relation",
            "supports",
            "--evidence",
            "obs-x",
            "--reason",
            "R",
            "--limitations",
            "one run",
        ],
        None,
        2,
    );
    assert!(
        refused["error"]["repair"]["argv"]
            .to_string()
            .contains("\"R Limitation: one run\""),
        "{refused}"
    );
}

#[test]
fn schema_names_a_nouns_operations_and_is_compact_by_default() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let schema = |args: &[&str]| {
        let output = invoke(cwd, args, None);
        assert_eq!(output.status.code(), Some(0), "{output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let out = schema(&["schema", "observation"]);
    assert!(
        out.contains("observation.add") && out.contains("observation.correct"),
        "{out}"
    );
    assert!(
        out.contains("investigation observation add TEXT --source"),
        "{out}"
    );
    for noun in ["hypothesis", "hypotheses", "conclusions"] {
        assert!(schema(&["schema", noun]).contains(".create"), "{noun}");
    }
    let compact = schema(&["schema", "observation.add"]);
    assert!(compact.len() < 2_000, "{} bytes: {compact}", compact.len());
    assert!(compact.contains("Payload fields:"), "{compact}");
    let full = schema(&["schema", "observation.add", "--full"]);
    assert!(full.contains("Payload schema"), "{}", full.len());
}

#[test]
fn record_fills_the_envelope_and_names_the_failing_field() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    // No case_id and no actor: both come from the command line.
    let envelope = json!({
        "schema_version": "inv.command.v1",
        "command_id": "fill-1",
        "preconditions": [],
        "operations": [{"op": "hypothesis.create", "payload": {
            "statement": "The migration ran twice", "question_ref": null,
            "possible_falsifiers": [], "rival_refs": [], "assumption_refs": [], "applicability": null
        }}],
    });
    std::fs::write(cwd.join("fill.json"), envelope.to_string()).unwrap();
    let (_, out) = text(cwd, &["record", "--input", "fill.json"], None);
    assert!(
        !out.contains("/case_id") && !out.contains("/actor"),
        "{out}"
    );
    // A missing field is named at its path.
    let mut missing = envelope.clone();
    missing.as_object_mut().unwrap().remove("command_id");
    std::fs::write(cwd.join("missing.json"), missing.to_string()).unwrap();
    let refused = json(cwd, &["record", "--input", "missing.json"], None, 2);
    assert_eq!(refused["error"]["path"], json!("/command_id"), "{refused}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("the required field `command_id` is missing"),
        "{refused}"
    );
}

#[test]
fn receipt_conclusion_amend_and_duplicate_sources() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let lines = format!(
        "o1: observation add 'Migration 0042 failed' --source {source} --quote 'migration 0042 failed' --validity valid\n\
         c1: conclusion add 'Migration 0042 broke the deploy' --support @o1 --scope 'The deploy' --significance 'Fix it' --caveat 'One log'\n"
    );
    let receipt = json(
        cwd,
        &["batch", "-", "--command-id", "amend-1"],
        Some(&lines),
        0,
    );
    let conclusion = receipt["items"]["c1"].as_str().unwrap().to_owned();

    // receipt needs no actor when one actor used the command ID.
    let output = invoke(
        cwd,
        &[
            "--workspace",
            "casework",
            "--format",
            "json",
            "receipt",
            "amend-1",
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let found: Value = serde_json::from_slice(&output.stdout).unwrap();
    assert_eq!(found["transaction_id"], receipt["transaction_id"]);

    // conclusion amend keeps the fields it is not given.
    json(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "The 14:02 deploy",
            "--reason",
            "Narrowed",
        ],
        None,
        0,
    );
    let shown = json(cwd, &["show", &conclusion, "--depth", "full"], None, 0).to_string();
    assert!(shown.contains("The 14:02 deploy"), "{shown}");
    assert!(
        shown.contains("One log") && shown.contains("Migration 0042 broke"),
        "{shown}"
    );

    // A second add of the same bytes warns and names the first source.
    let added = json(cwd, &["source", "add", "deploy.log"], None, 0);
    assert!(
        added
            .to_string()
            .contains(&format!("already holds these bytes as {source}")),
        "{added}"
    );
}
