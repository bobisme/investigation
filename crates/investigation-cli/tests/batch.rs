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

#[test]
fn help_example_adds_a_source_and_revises_an_observation() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let initial = format!(
        "o1: observation add 'Initial finding' --source {source} --lines 2 --caveat 'One log excerpt'\n"
    );
    let (exit, out) = text(cwd, &["batch", "-"], Some(&initial));
    assert_eq!(exit, 0, "{out}");
    std::fs::write(
        cwd.join("update.txt"),
        "update header\nnew deployment trace\nrevised result: migration completed once\n",
    )
    .unwrap();

    let example = "s2: source add ./update.txt\n\
o2: observation add 'Updated finding' --source @s2 --lines 2-3 \\\n  --caveat 'Only this excerpt was checked' --revises @o1 \\\n  --revision-note 'The added log changes the result'\n";
    let (exit, out) = text(cwd, &["batch", "-"], Some(example));
    assert_eq!(exit, 0, "{out}");
    assert!(out.contains("@s2: src-"), "{out}");
    assert!(out.contains("@o2 obs-"), "{out}");
    let observations = json(cwd, &["observation", "list"], None, 0);
    assert!(observations.to_string().contains("Updated finding"));
}

#[test]
fn bare_known_source_label_suggests_a_resend() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    std::fs::write(cwd.join("extra.txt"), "first line\nsecond line\n").unwrap();
    let result = json(
        cwd,
        &["batch", "-"],
        Some("s1: source add extra.txt\no1: observation add 'Found it' --source s1 --lines 1\n"),
        8,
    );
    let refused = &result["refused_lines"][0];
    assert!(
        refused["reason"]
            .as_str()
            .unwrap()
            .contains("Did you mean @s1? Batch labels take an @ prefix."),
        "{result:#}"
    );
    assert!(
        refused["resend"]
            .as_str()
            .unwrap()
            .contains("--source '@s1'"),
        "{result:#}"
    );
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some("o2: observation add 'Found it' --source s1 --lines 1\n"),
    );
    assert_eq!(exit, 2, "{out}");
    assert!(
        out.contains("Did you mean @s1? Batch labels take an @ prefix."),
        "{out}"
    );
    assert!(out.contains("Resend as:"), "{out}");
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some("o2: observation add 'Found it' --source @s1 --lines 1\n"),
    );
    assert_eq!(exit, 0, "{out}");
    let (_, out) = text(
        cwd,
        &["batch", "-"],
        Some("observation add 'Found it' --source unknown --lines 1\n"),
    );
    assert!(!out.contains("Did you mean @"), "{out}");
    let (_, out) = text(
        cwd,
        &["batch", "-"],
        Some(
            "h1: hypothesis add 'A hypothesis'\nobservation add 'Found it' --source h1 --lines 1\n",
        ),
    );
    assert!(!out.contains("Did you mean @h1"), "{out}");
}

#[test]
fn bare_typed_label_suggestion_checks_kind_and_resends() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let setup = format!(
        "h1: hypothesis add 'Hypothesis'\no1: observation add 'Evidence' --source {source} --lines 1\n"
    );
    let (exit, out) = text(cwd, &["batch", "-"], Some(&setup));
    assert_eq!(exit, 0, "{out}");
    let line = "a1: assessment add h1 --relation supports --evidence @o1 --reason 'Supports it'\n";
    let (_, out) = text(cwd, &["batch", "-"], Some(line));
    assert!(out.contains("Did you mean @h1?"), "{out}");
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some(&line.replace("add h1", "add @h1")),
    );
    assert_eq!(exit, 0, "{out}");
    let (_, out) = text(
        cwd,
        &["batch", "-"],
        Some("hypothesis add 'Another' --rival o1\n"),
    );
    assert!(!out.contains("Did you mean @o1"), "{out}");
}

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
        &["batch", "-", "--atomic"],
        Some("note add 'Check the schema history' --on @x\nn: note add 'Recheck'\n"),
    );
    assert_eq!(exit, 2, "{out}");
    assert!(
        out.contains("No earlier line of this batch or case is @x"),
        "{out}"
    );
    assert!(out.contains("Nothing was written"), "{out}");
    let (exit, out) = text(cwd, &["batch", "-"], Some("n1: hypothesis add 'H2'\n"));
    assert_eq!(exit, 0, "{out}");
    assert!(out.contains("Items: @n1 hyp-"), "{out}");
    // The case has an answer, so the closing line names its first finishing
    // step with the command to run (ADR 0031).
    assert!(
        out.contains("\nNext: Conclusion concl-")
            && out.contains(" neither confirms nor rules out ")
            && out.contains(" Run: investigation --workspace ")
            && out.contains(" conclusion amend concl-"),
        "{out}"
    );
}

#[test]
fn batch_refuses_per_line_actor_before_any_write() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    std::fs::write(cwd.join("new.log"), "another log\n").unwrap();

    let lines = "source add new.log\nhypothesis add 'Would otherwise write'\n\
                 note add 'Check later' --actor agent:wrong\n";
    let (exit, out) = text(cwd, &["batch", "-"], Some(lines));
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("Line 3: --actor is a global option"), "{out}");
    assert!(
        out.contains("investigation --actor agent:NAME batch FILE"),
        "{out}"
    );
    assert_eq!(
        json(cwd, &["source", "list"], None, 0)["sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
    assert!(ids(&json(cwd, &["hypothesis", "list"], None, 0)).is_empty());

    for line in [
        "n: investigation --actor=agent:wrong note add 'Check later'",
        "note add 'Check later' --actor",
    ] {
        let refused = json(cwd, &["batch", "--dry-run", "-"], Some(line), 2);
        assert_eq!(refused["error"]["path"], "--actor", "{refused:#}");
        assert!(
            refused["error"]["message"]
                .as_str()
                .unwrap()
                .contains("Line 1: --actor is a global option"),
            "{refused:#}"
        );
    }
}

#[test]
fn batch_attributes_writes_to_the_global_actor_and_preserves_actor_mentions() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    let written = json(
        cwd,
        &["batch", "-"],
        Some(
            "n: note add 'Document --actor agent:example'\n\
             literal: note add '--actor is documented'\n\
             h: hypothesis add 'The casing matters' --falsifier '--actor' --falsifier '--actor=agent:example'\n",
        ),
        0,
    );
    for (label, expected) in [
        ("n", "Document --actor agent:example"),
        ("literal", "--actor is documented"),
    ] {
        let note = json(
            cwd,
            &[
                "show",
                written["items"][label].as_str().unwrap(),
                "--depth",
                "full",
            ],
            None,
            0,
        );
        assert_eq!(
            note["record"]["body"]["content"]["text"], expected,
            "{note:#}"
        );
        assert_eq!(note["record"]["header"]["created_by"], ACTOR, "{note:#}");
    }
    let hypothesis = json(
        cwd,
        &[
            "show",
            written["items"]["h"].as_str().unwrap(),
            "--depth",
            "full",
        ],
        None,
        0,
    );
    assert_eq!(
        hypothesis["record"]["body"]["possible_falsifiers"],
        json!(["--actor", "--actor=agent:example"]),
        "{hypothesis:#}"
    );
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
         hypothesis amend @h2 --statement 'Ran three times' --reason r\n"
    );
    let (exit, out) = text(cwd, &["batch", "-", "--atomic"], Some(&lines));
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("Line 3 (brief)"), "{out}");
    assert!(out.contains("is not a write a batch holds"), "{out}");
    assert!(out.contains("Line 4"), "{out}");
    assert!(
        out.contains("No earlier line of this batch or case is @h2"),
        "{out}"
    );
    assert!(
        ids(&json(cwd, &["observation", "list"], None, 0)).is_empty(),
        "a refused batch wrote"
    );
    // A line that revises what an earlier line creates needs that line
    // committed first: --atomic takes one transaction, so it refuses the
    // batch, naming the line (bn-1ane, ADR 0032).
    let lines = format!(
        "o1: observation add 'Migration 0042 failed' --source {source} --quote 'migration 0042 failed' --validity valid\n\
         h1: hypothesis add 'The migration ran twice'\n\
         hypothesis amend @h1 --statement 'Ran three times' --reason r\n"
    );
    let (exit, out) = text(cwd, &["batch", "-", "--atomic"], Some(&lines));
    assert_eq!(exit, 2, "{out}");
    assert!(
        out.contains("line 3: This batch needs 2 transactions")
            && out.contains("names @h1, which line 2 of this batch creates"),
        "{out}"
    );
    assert!(
        ids(&json(cwd, &["observation", "list"], None, 0)).is_empty(),
        "a refused batch wrote"
    );
    // A store refusal at commit names its line too: the quote is not in the file.
    let lines = format!(
        "hypothesis add 'H'\nobservation add 'X' --source {source} --quote 'not in the file at all'\n"
    );
    let (exit, out) = text(cwd, &["batch", "-", "--atomic"], Some(&lines));
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("Line 2"), "{out}");
    assert!(ids(&json(cwd, &["hypothesis", "list"], None, 0)).is_empty());
    // A batch holds writes of its own case only.
    let (exit, out) = text(cwd, &["batch", "-"], Some("case new 'Other'\n"));
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("cannot be part of a batch"), "{out}");
    // An --atomic batch commits once, so it takes no source add (bn-2k5b).
    let (exit, out) = text(
        cwd,
        &["batch", "-", "--atomic"],
        Some("source add deploy.log --allow-duplicate\n"),
    );
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("--atomic"), "{out}");
    assert_eq!(
        json(cwd, &["source", "list"], None, 0)["sources"]
            .as_array()
            .unwrap()
            .len(),
        1
    );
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

/// bn-qpu2: `conclusion add --evidence` is what agents write after
/// `option compare --evidence`; the refusal names `--support`, as a command
/// and as a batch line.
#[test]
fn a_conclusion_written_with_evidence_is_repaired_to_support() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let refused = json(
        cwd,
        &[
            "conclusion",
            "add",
            "A",
            "--evidence",
            "obs-x",
            "--evidence=obs-y",
            "--scope",
            "S",
        ],
        None,
        2,
    );
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.starts_with("A conclusion has no --evidence")
            && message.ends_with("renames --evidence to --support."),
        "{refused}"
    );
    let argv = refused["error"]["repair"]["argv"].to_string();
    assert!(
        argv.contains("\"--support\",\"obs-x\"")
            && argv.contains("\"--support=obs-y\"")
            && !argv.contains("--evidence"),
        "{refused}"
    );
    let (exit, out) = text(
        cwd,
        &["batch", "-", "--atomic"],
        Some(&format!(
            "o1: observation add 'O' --source {source} --quote 'deploy started' --validity valid\n\
             conclusion add 'A' --evidence @o1 --scope 'S'\n"
        )),
    );
    assert_eq!(exit, 2, "{out}");
    assert!(
        out.contains("A conclusion has no --evidence") && out.contains("--support"),
        "{out}"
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

    // A second add of the same bytes is refused and names the first source
    // (bn-2k5b); with --allow-duplicate it is added, with a warning.
    let refused = json(cwd, &["source", "add", "deploy.log"], None, 2);
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(&format!("same bytes as {source}"))
            && message.contains("--allow-duplicate"),
        "{refused:#}"
    );
    let added = json(
        cwd,
        &["source", "add", "deploy.log", "--allow-duplicate"],
        None,
        0,
    );
    assert!(
        added
            .to_string()
            .contains(&format!("already holds these bytes as {source}")),
        "{added}"
    );
}

/// bn-3jd7: agents read a receipt through `tail`: the lines not written come
/// last, Items is one wrapped line, a refused label is not an "earlier" one,
/// and a resend and `receipt KEY` still say which lines were not written.
#[test]
fn a_partly_refused_batch_ends_with_its_refused_lines_and_a_resend_repeats_them() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let (exit, _) = text(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "c1: hypothesis add 'First' --caveat x\nobs1: observation add 'One' --source {source} --lines 2 --validity valid --caveat 'One run'\n"
        )),
    );
    assert_eq!(exit, 0);
    let lines = format!(
        "o2: observation add 'Two' --source {source} --lines 2 --validity valid --caveat 'One run'\n\
         o3: observation add 'Other' --source {source} --quote 'not in the file at all'\n\
         c1: conclusion add 'Broke it' --support @o2 --scope 'The deploy' --significance 'Fix it'\n"
    );
    let (exit, out) = text(
        cwd,
        &["batch", "-", "--command-id", "k-partial"],
        Some(&lines),
    );
    assert_eq!(exit, 8, "{out}");
    let report = |out: &str| {
        let all: Vec<&str> = out.lines().collect();
        let next = all
            .iter()
            .rposition(|line| line.starts_with("Next: "))
            .unwrap();
        let heading = all
            .iter()
            .rposition(|line| line.starts_with("Not written: "))
            .unwrap_or_else(|| panic!("{out}"));
        // Only the lines not written sit between their heading and Next.
        assert!(
            all[heading + 1..next]
                .iter()
                .all(|line| line.starts_with(' ')),
            "{out}"
        );
        assert!(!out.contains("Warning: Not written"), "{out}");
        all[heading..next].join("\n")
    };
    let block = report(&out);
    assert!(block.contains("Line 2 (o3:"), "{block}");
    assert!(block.contains("Line 3 (c1: conclusion add"), "{block}");
    assert!(out.contains("\nItems: @o2 obs-"), "{out}");
    // c1 is this batch's own (refused) label, not an earlier batch's.
    assert!(
        out.contains("Earlier labels: @obs1 obs-") && !out.contains("@c1 hyp-"),
        "{out}"
    );

    // The identical batch again lists the same lines, not "nothing".
    let (exit, again) = text(
        cwd,
        &["batch", "-", "--command-id", "k-partial"],
        Some(&lines),
    );
    assert_eq!(exit, 8, "{again}");
    assert!(again.contains("already_committed"), "{again}");
    let block = report(&again);
    assert!(
        block.contains("Line 2 (o3:") && block.contains("Line 3 (c1:"),
        "{block}"
    );

    // `receipt KEY` says what the batch wrote and where to see the rest.
    let (_, receipt) = text(cwd, &["receipt", "k-partial"], None);
    assert!(receipt.contains("Items: @o2 obs-"), "{receipt}");
    assert!(receipt.contains("no resend is needed"), "{receipt}");
    assert!(receipt.contains("--command-id k-partial"), "{receipt}");
    assert!(
        receipt.contains("To check missing lines, resend the same batch"),
        "{receipt}"
    );
}

#[test]
fn a_batch_writes_its_valid_lines_and_lists_the_rest_with_their_dependants() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    // Line 3 is refused before commit, line 5 at commit (the quote is not in
    // the file); lines 4 and 6 name their items and are held back.
    let lines = format!(
        "o1: observation add 'Migration 0042 failed' --source {source} --lines 2 --validity valid --caveat 'One run'\n\
         h1: hypothesis add 'The migration ran twice' --caveat 'This deploy only'\n\
         a1: assessment add @h1 --relation weakens --evidence @o1 --reason 'The column existed'\n\
         note add 'Check later' --on @a1\n\
         o2: observation add 'Other' --source {source} --quote 'not in the file at all'\n\
         assessment add @h1 --relation supports --evidence @o2 --reason r\n\
         c1: conclusion add 'Migration 0042 broke the deploy' --support @o1 --scope 'The 14:02 deploy' --significance 'Fix it first'\n"
    );
    let (exit, out) = text(cwd, &["batch", "-"], Some(&lines));
    // Part written, part not: exit 8, distinct from every refusal (bn-22op).
    assert_eq!(exit, 8, "{out}");
    // The conclusion sums up the batch, so a refused line holds it back.
    assert!(out.contains("Not written: 5 line(s)"), "{out}");
    assert!(
        out.contains("Line 7 (c1: conclusion add 'Migration …) held back: another line in this batch was refused"),
        "{out}"
    );
    assert!(
        out.contains("Resend as: a1: assessment add '@h1' --relation contradicts"),
        "{out}"
    );
    assert!(out.contains("Line 5 (o2:"), "{out}");
    assert!(out.contains("--lines N"), "{out}");
    assert!(out.contains("Line 4 (note add"), "{out}");
    assert!(out.contains("held back: it names @a1"), "{out}");
    assert!(out.contains("Line 6 (assessment add"), "{out}");
    assert!(out.contains("Items: @h1 hyp-"), "{out}");
    let observations = json(cwd, &["observation", "list"], None, 0);
    assert_eq!(ids(&observations).len(), 1, "{observations}");
    let observation = json(
        cwd,
        &["show", &ids(&observations)[0], "--depth", "full"],
        None,
        0,
    );
    let shown = observation.to_string();
    // --lines 2 recorded the line's exact text; --caveat its limitation.
    assert!(shown.contains("ERROR migration 0042 failed"), "{shown}");
    assert!(shown.contains("One run"), "{shown}");

    // Resending only the fixed lines: the written items keep their labels.
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some(
            "a1: assessment add @h1 --relation contradicts --evidence @o1 --reason 'The column existed' --caveat 'One log'\nnote add 'Check later' --on @a1\n",
        ),
    );
    assert_eq!(exit, 0, "{out}");
    assert!(!out.contains("Not written"), "{out}");
    let assessments = json(cwd, &["assessment", "list"], None, 0).to_string();
    assert!(assessments.contains("contradicts"), "{assessments}");
    assert!(ids(&json(cwd, &["conclusion", "list"], None, 0)).is_empty());

    // A refusal at commit holds the summaries back too: the quote is not in
    // the file, and the conclusion rests only on a committed item.
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "o9: observation add 'Other' --source {source} --quote 'not in the file at all'\n\
             conclusion add 'Migration 0042 broke the deploy' --support @o1 --scope 'The 14:02 deploy' --significance 'Fix it first'\n\
             hypothesis add 'The disk filled'\n"
        )),
    );
    assert_eq!(exit, 8, "{out}");
    assert!(out.contains("Line 1 (o9:"), "{out}");
    assert!(
        out.contains("Line 2 (conclusion add 'Migration 0042 …) held back: another line"),
        "{out}"
    );
    assert!(ids(&json(cwd, &["conclusion", "list"], None, 0)).is_empty());
    // The JSON lists each line not written: one refused before commit and
    // its dependant held back (bn-22op).
    let partial = json(
        cwd,
        &["batch", "-"],
        Some(
            "h7: hypothesis add 'The cache was cold'\n\
             a7: assessment add @h7 --relation sideways --evidence @o1 --reason r\n\
             note add 'Check later' --on @a7\n",
        ),
        8,
    );
    assert_eq!(partial["ok"], true, "{partial:#}");
    assert_eq!(partial["result"], "committed", "{partial:#}");
    assert!(partial["items"]["h7"].is_string(), "{partial:#}");
    let refused = partial["refused_lines"].as_array().unwrap();
    assert_eq!(refused.len(), 2, "{partial:#}");
    assert_eq!(refused[0]["line"], 2);
    assert_eq!(refused[0]["label"], "a7");
    assert_eq!(
        refused[0]["command"],
        "a7: assessment add @h7 --relation sideways --evidence @o1 --reason r"
    );
    assert!(
        refused[0]["reason"].as_str().unwrap().contains("sideways"),
        "{partial:#}"
    );
    assert_eq!(refused[1]["line"], 3);
    assert!(refused[1]["label"].is_null());
    assert!(
        refused[1]["reason"]
            .as_str()
            .unwrap()
            .starts_with("held back: it names @a7"),
        "{partial:#}"
    );
    assert_eq!(refused[1]["resend"], "note add 'Check later' --on @a7");
    // A clean batch writes its conclusion.
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some(
            "conclusion add 'Migration 0042 broke the deploy' --support @o1 --scope 'The 14:02 deploy' --significance 'Fix it first'\n",
        ),
    );
    assert_eq!(exit, 0, "{out}");
    assert_eq!(ids(&json(cwd, &["conclusion", "list"], None, 0)).len(), 1);
    // The receipt ends with the case's state (bn-36nm), before Next.
    assert!(
        out.contains(
            "\nCase now: 1 observations (1 valid), 3 hypotheses, 1 assessments, 1 conclusions\n"
        ),
        "{out}"
    );
    assert!(out.contains("\nOpen question q-"), "{out}");
    assert!(
        out.contains(
            "candidate, confidence not recorded, 1 support, 0 caveat(s): \"Migration 0042 broke the deploy\""
        ),
        "{out}"
    );
    let receipt = json(
        cwd,
        &["batch", "-"],
        Some("hypothesis add 'The disk filled'\n"),
        0,
    );
    assert_eq!(
        receipt["case_state"]["counts"]["hypotheses"], 4,
        "{receipt}"
    );
    assert_eq!(
        receipt["case_state"]["conclusions"][0]["status"],
        "candidate"
    );

    // A comma list of lines is sugar for repeating the flag (bn-jps1):
    // a malformed element is refused, with the form that works.
    let refused = json(
        cwd,
        &[
            "observation",
            "add",
            "Two lines",
            "--source",
            &source,
            "--lines",
            "1,,3",
        ],
        None,
        2,
    );
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("empty element") && message.contains("--lines 9,14"),
        "{refused}"
    );

    // A single command names a batch item too.
    let (exit, out) = text(
        cwd,
        &["note", "add", "Recheck the hypothesis", "--on", "@h1"],
        None,
    );
    assert_eq!(exit, 0, "{out}");
}

#[test]
fn a_later_line_reads_the_revision_an_earlier_line_writes() {
    // bn-151c (Gemini review, bn-thj4): a line that revises a committed
    // record, then a line that cites or revises the same record, in one
    // batch. The second line read the pre-batch revision and was refused
    // as stale.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let setup = json(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "o1: observation add 'Migration 0042 failed' --source {source} --lines 2 --validity valid --caveat 'One run'\n\
             h1: hypothesis add 'The migration ran twice'\n\
             h2: hypothesis add 'The disk filled'\n\
             h3: hypothesis add 'A bad image'\n"
        )),
        0,
    );
    let h1 = setup["items"]["h1"].as_str().unwrap().to_owned();
    let h2 = setup["items"]["h2"].as_str().unwrap().to_owned();

    let both = json(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "hypothesis dispose {h1} --lifecycle active --reason 'In play'\n\
             assessment add @h1 --relation supports --evidence @o1 --reason 'The log shows it'\n\
             hypothesis dispose {h2} --lifecycle active --reason 'In play'\n\
             hypothesis amend {h2} --statement 'The data disk filled' --reason 'Sharper'\n"
        )),
        0,
    );
    let revisions: Vec<(String, u64)> = both["updated"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| {
            (
                change["id"].as_str().unwrap().to_owned(),
                change["revision"].as_u64().unwrap(),
            )
        })
        .collect();
    assert!(revisions.contains(&(h1.clone(), 2)), "{both:#}");
    assert!(revisions.contains(&(h2.clone(), 3)), "{both:#}");
    let assessment = both["items"]["2"].as_str().unwrap();
    let shown = json(cwd, &["show", assessment, "--depth", "full"], None, 0);
    assert_eq!(shown["freshness"]["state"], "current", "{shown:#}");
    assert!(
        shown
            .to_string()
            .contains(&format!(r#"{{"id":"{h1}","revision":2}}"#)),
        "{shown:#}"
    );

    // When the revising line is refused at commit, the line that reads its
    // revision is held back with it, and the rest is written.
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some(
            "hypothesis dispose @h3 --lifecycle rejected_within_scope --reason 'Ruled out'\n\
             assessment add @h3 --relation contradicts --evidence @o1 --reason 'The log shows the migration'\n\
             hypothesis add 'A network fault'\n",
        ),
    );
    assert_eq!(exit, 8, "{out}");
    assert!(
        out.contains("Line 2 (assessment add @h3 --relation …) held back: it builds on line 1"),
        "{out}"
    );
    assert!(out.contains("Items: @3 hyp-"), "{out}");
}

#[test]
fn ruling_an_option_out_then_comparing_and_proposing_in_one_batch_keeps_them_current() {
    // bn-1mjz (Gemini review, bn-thj4): `option dispose @opt --lifecycle
    // ruled_out`, then `option compare @opt` and `decision propose …
    // --alternative @opt` in one batch were refused as stale at 157a8b6c
    // ("Reference is stale"; bn-151c). Ruling the option out must not stale
    // the comparison that ruled it out, nor the proposal that weighed it.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    json(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "o1: observation add 'Migration 0042 failed' --source {source} --lines 2 --validity valid --caveat 'One run'\n\
             k1: option criterion 'Operator effort' --kind soft --direction lower --scale 'Hours per week' --unit h\n\
             p1: option add 'Run a cron poller'\n\
             p2: option add 'Use a queue table'\n"
        )),
        0,
    );
    let written = json(
        cwd,
        &["batch", "-"],
        Some(
            "option dispose @p1 --lifecycle eligible --reason Feasible\n\
             option dispose @p2 --lifecycle eligible --reason Feasible\n\
             option dispose @p1 --lifecycle ruled_out --reason 'Too much tending' --criterion @k1\n\
             option compare @p1 --criterion @k1 --outcome fails --reason 'Needs daily tending' --evidence @o1\n\
             option compare @p2 --criterion @k1 --outcome meets --reason 'No tending' --evidence @o1\n\
             decision propose @p2 --consequence 'Use the table' --reopen-trigger 'Load grows' --alternative @p1\n",
        ),
        0,
    );
    for line in ["4", "5", "6"] {
        let id = written["items"][line].as_str().unwrap();
        let shown = json(cwd, &["show", id], None, 0);
        assert_eq!(shown["freshness"]["state"], "current", "{shown:#}");
    }
    let comparison = json(
        cwd,
        &[
            "show",
            written["items"]["4"].as_str().unwrap(),
            "--depth",
            "full",
        ],
        None,
        0,
    )
    .to_string();
    // The comparison read the ruled-out revision of the option.
    let p1 = json(cwd, &["option", "list"], None, 0)["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|option| option["title"].to_string().contains("cron poller"))
        .unwrap()["id"]
        .as_str()
        .unwrap()
        .to_owned();
    assert!(
        comparison.contains(&format!(r#"{{"id":"{p1}","revision":3}}"#)),
        "{comparison}"
    );
}

#[test]
fn a_disposition_does_not_hide_the_assessments_of_a_hypothesis_from_next() {
    // bn-1mjz2 (Gemini review, bn-thj4): after `hypothesis dispose H
    // --lifecycle active`, next and brief said "No current Assessment
    // interprets evidence against this live Hypothesis" while the
    // assessments of H were current: the gap rule matched H's exact
    // revision.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let written = json(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "o1: observation add 'Migration 0042 failed' --source {source} --lines 2 --validity valid --caveat 'One run'\n\
             h1: hypothesis add 'The migration ran twice' --falsifier 'One run in the log'\n\
             assessment add @h1 --relation supports --evidence @o1 --reason 'The column existed'\n"
        )),
        0,
    );
    let hypothesis = written["items"]["h1"].as_str().unwrap().to_owned();
    let unassessed = |cwd: &Path| {
        let next = json(cwd, &["next"], None, 0).to_string();
        let (_, brief) = text(cwd, &["brief"], None);
        (
            next.contains("hypothesis.no_assessment"),
            brief.contains("No current Assessment interprets"),
        )
    };
    assert_eq!(unassessed(cwd), (false, false));
    json(
        cwd,
        &[
            "hypothesis",
            "dispose",
            &hypothesis,
            "--lifecycle",
            "active",
            "--reason",
            "In play",
        ],
        None,
        0,
    );
    assert_eq!(unassessed(cwd), (false, false));
    // A changed claim is new: the assessment no longer interprets it.
    json(
        cwd,
        &[
            "hypothesis",
            "amend",
            &hypothesis,
            "--statement",
            "The migration ran twice in parallel",
            "--reason",
            "Sharper",
        ],
        None,
        0,
    );
    assert!(unassessed(cwd).0);
}

#[test]
fn an_assessment_compares_its_live_rivals_with_rival_expectation() {
    // bn-1vsc (Gemini review, bn-thj4): rival expectations took only a
    // JSON payload flag without @items, and the refusal for a missing one
    // named neither the rivals nor a flag.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let setup = format!(
        "o1: observation add 'Migration 0042 failed' --source {source} --lines 2 --validity valid --caveat 'One run'\n\
         h1: hypothesis add 'The migration ran twice'\n\
         h2: hypothesis add 'The disk filled' --rival @h1\n"
    );
    json(cwd, &["batch", "-"], Some(&setup), 0);

    // Without an expectation for the rival: the refusal names it and the flag.
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some(
            "assessment add @h1 --relation supports --evidence @o1 --reason 'The column existed'\n",
        ),
    );
    assert_eq!(exit, 5, "{out}");
    assert!(out.contains("--rival-expectation hyp-"), "{out}");
    assert!(out.contains("\"The disk filled\""), "{out}");

    // With one, naming the rival by its batch item; the reason keeps its colon.
    let written = json(
        cwd,
        &["batch", "-"],
        Some(
            "assessment add @h1 --relation supports --evidence @o1 --reason 'The column existed' \
             --rival-expectation '@h2:less_expected:The log names the migration: not the disk'\n",
        ),
        0,
    );
    let assessment = written["items"]["1"].as_str().unwrap();
    let shown = json(cwd, &["show", assessment, "--depth", "full"], None, 0);
    let expectations = &shown["record"]["body"]["rival_expectations"];
    assert_eq!(expectations[0]["expectation"], "less_expected", "{shown:#}");
    assert_eq!(
        expectations[0]["rationale"],
        "The log names the migration: not the disk"
    );
    assert!(
        expectations[0]["rival_ref"]["id"]
            .as_str()
            .unwrap()
            .starts_with("hyp-")
    );

    // A word that is not an expectation is refused before anything is sent.
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some(
            "assessment add @h1 --relation supports --evidence @o1 --reason r --rival-expectation '@h2:likely:x'\n",
        ),
    );
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("\"likely\" is not an expectation"), "{out}");
}

#[test]
fn a_criterion_threshold_in_words_is_qualitative_and_a_hard_one_without_names_the_flag() {
    // bn-2ycn (Gemini review, bn-thj4): --threshold took only JSON, and a
    // hard criterion refused for having none did not name the flag.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    let criterion = |args: &[&str], exit| {
        json(
            cwd,
            &[
                &[
                    "option",
                    "criterion",
                    "Rollback",
                    "--kind",
                    "hard",
                    "--direction",
                    "lower",
                    "--scale",
                    "Minutes to roll back",
                ][..],
                args,
            ]
            .concat(),
            None,
            exit,
        )
    };
    let crit = |receipt: &Value| -> String {
        receipt["created"]
            .as_array()
            .unwrap()
            .iter()
            .map(|change| change["id"].as_str().unwrap().to_owned())
            .find(|id| id.starts_with("crit-"))
            .unwrap()
    };
    let refused = criterion(&[], 2);
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains("--threshold"), "{refused:#}");

    let words = criterion(&["--threshold", "Rolls back within ten minutes"], 0);
    let id = crit(&words);
    let shown = json(cwd, &["show", &id, "--depth", "full"], None, 0);
    assert_eq!(
        shown["record"]["body"]["threshold"],
        json!({"kind":"qualitative","requirement":"Rolls back within ten minutes"})
    );

    let measured = criterion(
        &[
            "--unit",
            "min",
            "--threshold",
            r#"{"kind":"measured","operator":"at_most","value":{"decimal":"10","unit":"min"}}"#,
        ],
        0,
    );
    let id = crit(&measured);
    let shown = json(cwd, &["show", &id, "--depth", "full"], None, 0);
    assert_eq!(shown["record"]["body"]["threshold"]["kind"], "measured");

    let broken = criterion(&["--threshold", "{oops"], 2);
    assert_eq!(broken["error"]["path"], "--threshold", "{broken:#}");
}

/// bn-2k5b: `source add` takes several paths, one Source each in one
/// transaction; bytes the case or the command already holds are refused,
/// and nothing is added, unless --allow-duplicate.
#[test]
fn source_add_takes_several_paths_and_refuses_duplicate_bytes() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let first = casework(cwd);
    for (name, text) in [
        ("api.log", "api up\n"),
        ("db.log", "db up\n"),
        ("db-copy.log", "db up\n"),
    ] {
        std::fs::write(cwd.join(name), text).unwrap();
    }
    let added = json(cwd, &["source", "add", "api.log", "db.log"], None, 0);
    let sources: Vec<&str> = added["items"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["source_id"].as_str().unwrap())
        .collect();
    assert_eq!(sources.len(), 2, "{added:#}");
    assert_ne!(sources[0], sources[1]);
    let listed = json(cwd, &["source", "list"], None, 0);
    assert_eq!(listed["sources"].as_array().unwrap().len(), 3, "{listed:#}");

    // A repeated file, in the case or in the same command: refused whole.
    let refused = json(cwd, &["source", "add", "db-copy.log"], None, 2);
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains(&format!("same bytes as {}", sources[1])),
        "{refused:#}"
    );
    std::fs::write(cwd.join("web.log"), "web up\n").unwrap();
    std::fs::write(cwd.join("web-copy.log"), "web up\n").unwrap();
    let refused = json(cwd, &["source", "add", "web.log", "web-copy.log"], None, 2);
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("given earlier in this command"),
        "{refused:#}"
    );
    let listed = json(cwd, &["source", "list"], None, 0);
    assert_eq!(
        listed["sources"].as_array().unwrap().len(),
        3,
        "nothing added: {listed:#}"
    );
    assert!(listed.to_string().contains(&first));

    // --identity names one Source, so several paths refuse it.
    let refused = json(
        cwd,
        &[
            "source",
            "add",
            "web.log",
            "api.log",
            "--identity",
            "x",
            "--allow-duplicate",
        ],
        None,
        2,
    );
    assert_eq!(refused["error"]["path"], "--identity", "{refused:#}");
}

/// bn-2k5b: a batch takes `source add` lines. They retain their files first,
/// each its own commit; later lines name the Source as `@LABEL` or `@N`. The
/// same batch resent with its command ID replays, and a refused source line
/// after a committed one says what was written.
#[test]
fn a_batch_adds_sources_first_and_later_lines_quote_them() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    std::fs::write(cwd.join("cache.log"), "cache miss rate 40%\nretry storm\n").unwrap();
    std::fs::write(cwd.join("pool.log"), "pool size 10\n").unwrap();
    let lines = "s1: source add cache.log --title 'Cache log'\n\
                 source add pool.log\n\
                 o1: observation add 'Cache miss rate was 40%' --source @s1 --lines 1 --validity valid\n\
                 o2: observation add 'Pool size is 10' --source=@2 --lines 1 --validity valid\n";
    let written = json(
        cwd,
        &["batch", "-", "--command-id", "sources"],
        Some(lines),
        0,
    );
    let added = written["batch_sources"].as_array().unwrap();
    assert_eq!(added.len(), 2, "{written:#}");
    assert_eq!(added[0]["label"], "s1");
    let cache = added[0]["sources"][0].as_str().unwrap();
    let pool = added[1]["sources"][0].as_str().unwrap();
    let observation = written["items"]["o1"].as_str().unwrap();
    let shown = json(cwd, &["show", observation, "--depth", "full"], None, 0).to_string();
    assert!(shown.contains(cache), "{shown}");
    let shown = json(
        cwd,
        &[
            "show",
            written["items"]["o2"].as_str().unwrap(),
            "--depth",
            "full",
        ],
        None,
        0,
    )
    .to_string();
    assert!(shown.contains(pool), "{shown}");

    // Resent with the same command ID: the same Sources and items, no copies.
    let again = json(
        cwd,
        &["batch", "-", "--command-id", "sources"],
        Some(lines),
        0,
    );
    assert_eq!(
        again["batch_sources"], written["batch_sources"],
        "{again:#}"
    );
    assert_eq!(again["items"], written["items"], "{again:#}");
    let listed = json(cwd, &["source", "list"], None, 0);
    assert_eq!(listed["sources"].as_array().unwrap().len(), 3, "{listed:#}");

    // A source line refused after a committed one: the batch is partly
    // written (exit 8, bn-b1ei), and the receipt says what was.
    std::fs::write(cwd.join("disk.log"), "disk full\n").unwrap();
    let refused = json(
        cwd,
        &["batch", "-", "--command-id", "dup"],
        Some("source add disk.log\nsource add pool.log\nnote add 'Check later'\n"),
        8,
    );
    assert_eq!(refused["batch_sources"][0]["line"], 1, "{refused:#}");
    let lines = refused["refused_lines"].as_array().unwrap();
    assert_eq!(lines.len(), 2, "{refused:#}");
    assert!(
        lines[0]["reason"]
            .as_str()
            .unwrap()
            .contains(&format!("same bytes as {pool}")),
        "{refused:#}"
    );
    assert!(
        lines[1]["reason"]
            .as_str()
            .unwrap()
            .contains("source add line 2 was refused"),
        "{refused:#}"
    );

    // An envelope cannot show a commit of its own; a dry run checks the
    // line and adds nothing (bn-28yx).
    let preview = json(
        cwd,
        &["batch", "-", "--print-envelope"],
        Some("source add cache.log --allow-duplicate\n"),
        2,
    );
    assert!(
        preview["error"]["message"]
            .as_str()
            .unwrap()
            .contains("--print-envelope"),
        "{preview:#}"
    );
    let preview = json(
        cwd,
        &["batch", "-", "--dry-run"],
        Some("source add cache.log --allow-duplicate\n"),
        0,
    );
    assert_eq!(preview["result"], "dry_run", "{preview:#}");
    let listed = json(cwd, &["source", "list"], None, 0);
    assert_eq!(listed["sources"].as_array().unwrap().len(), 4, "{listed:#}");
}

/// Every file under `dir`, recursively: what a dry run must leave as it was.
fn files_under(dir: &Path) -> Vec<std::path::PathBuf> {
    let mut found = Vec::new();
    let mut pending = vec![dir.to_owned()];
    while let Some(dir) = pending.pop() {
        for entry in std::fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// bn-28yx: a dry run of a batch with `source add` lines checks each one
/// (the file exists, is under an import root and is no duplicate) and adds
/// nothing: no Source, event or retained bytes. Its receipt shows the case
/// as the batch would leave it, says its IDs are placeholders, and lists the
/// lines it could not check because they quote a Source it did not add.
#[test]
fn a_dry_run_checks_source_lines_and_shows_the_state_the_batch_would_leave() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    std::fs::write(cwd.join("cache.log"), "cache miss rate 40%\n").unwrap();
    let state = cwd.join("casework/state");
    let before = files_under(&state);
    let lines = format!(
        "c1: source add cache.log\n\
         o1: observation add 'Cache misses were 40%' --source @c1 --lines 1 --validity valid\n\
         o2: observation add 'Migration 0042 failed' --source {source} --lines 2 --validity valid\n\
         h1: hypothesis add 'The cache was cold'\n\
         assessment add @h1 --relation supports --evidence @o1 --reason 'Misses'\n"
    );
    let preview = json(cwd, &["batch", "-", "--dry-run"], Some(&lines), 0);
    assert_eq!(preview["result"], "dry_run", "{preview:#}");
    assert_eq!(preview["placeholder_ids"], true, "{preview:#}");
    assert_eq!(preview["batch_sources"][0]["label"], "c1", "{preview:#}");
    // The would-be state: the observation and hypothesis it checked.
    assert_eq!(
        preview["case_state"]["counts"]["observations"], 1,
        "{preview:#}"
    );
    assert_eq!(
        preview["case_state"]["counts"]["hypotheses"], 1,
        "{preview:#}"
    );
    let unchecked: Vec<u64> = preview["unchecked_lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["line"].as_u64().unwrap())
        .collect();
    assert_eq!(unchecked, [2, 5], "{preview:#}");
    assert_eq!(
        files_under(&state),
        before,
        "a dry run wrote to the workspace"
    );
    let listed = json(cwd, &["source", "list"], None, 0);
    assert_eq!(listed["sources"].as_array().unwrap().len(), 1, "{listed:#}");

    let (exit, out) = text(cwd, &["batch", "-", "--dry-run"], Some(&lines));
    assert_eq!(exit, 0, "{out}");
    assert!(
        out.contains(
            "Sources the batch would add first (placeholder IDs, not the real ones: the real \
             run replaces every ID listed here with a different one; do not copy them, name \
             items by label): line 1 @c1: src-"
        ),
        "{out}"
    );
    assert!(
        out.contains("Items (placeholder IDs, not the real ones: the real run replaces every ID listed here with a different one; do not copy them, name items by label):\n  @"),
        "{out}"
    );
    assert!(
        out.contains(
            "Line 2 (o1: observation add 'Cache …): it names @c1, a Source this dry run checks \
             but does not add; the batch checks this line when it runs."
        ),
        "{out}"
    );
    assert!(
        out.contains(
            "Case if this batch commits: 1 observations (1 valid), 1 hypotheses, 0 conclusions"
        ),
        "{out}"
    );
    assert_eq!(
        files_under(&state),
        before,
        "a dry run wrote to the workspace"
    );

    // A source line the commit would refuse is refused in the dry run too.
    let (exit, out) = text(
        cwd,
        &["batch", "-", "--dry-run"],
        Some("source add deploy.log\nsource add missing.log\n"),
    );
    assert_eq!(exit, 2, "{out}");
    assert!(out.contains("same bytes as"), "{out}");
    assert_eq!(
        files_under(&state),
        before,
        "a dry run wrote to the workspace"
    );

    // The batch then commits, and its own IDs are new.
    let written = json(cwd, &["batch", "-"], Some(&lines), 0);
    assert_ne!(
        written["items"]["o1"], preview["items"]["o1"],
        "{written:#}"
    );
    assert_eq!(
        written["case_state"]["counts"]["observations"], 2,
        "{written:#}"
    );
}

/// bn-28yx: the receipt's case state counts current records; retracted ones
/// are counted apart, by kind, and never as valid.
#[test]
fn receipt_counts_leave_retracted_records_out_and_name_them() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let written = json(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "o1: observation add 'The deploy started' --source {source} --lines 1 --validity valid\n\
             o2: observation add 'Migration 0042 failed' --source {source} --lines 2 --validity valid\n\
             h1: hypothesis add 'The migration ran twice'\n\
             a1: assessment add @h1 --relation supports --evidence @o2 --reason 'It failed'\n\
             a2: assessment add @h1 --relation supports --evidence @o1 --reason 'It started'\n"
        )),
        0,
    );
    let o1 = written["items"]["o1"].as_str().unwrap();
    let a2 = written["items"]["a2"].as_str().unwrap();
    json(
        cwd,
        &[
            "observation",
            "retract",
            o1,
            "--reason",
            "Claims more than its line",
        ],
        None,
        0,
    );
    json(
        cwd,
        &["assessment", "retract", a2, "--reason", "Rests on o1"],
        None,
        0,
    );
    let (exit, out) = text(
        cwd,
        &["batch", "-"],
        Some("h2: hypothesis add 'A second deploy ran'\n"),
    );
    assert_eq!(exit, 0, "{out}");
    assert!(
        out.contains(
            "Case now: 1 observations (1 valid), 2 hypotheses, 1 assessments, 0 conclusions; \
             retracted, not counted: 1 observations, 1 assessments"
        ),
        "{out}"
    );
    let receipt = json(cwd, &["batch", "-"], Some("hypothesis add 'A third'\n"), 0);
    let state = &receipt["case_state"];
    assert_eq!(state["counts"]["observations"], 1, "{state:#}");
    assert_eq!(state["valid_observations"], 1, "{state:#}");
    assert_eq!(state["counts"]["assessments"], 1, "{state:#}");
    assert_eq!(
        state["not_counted"]["retracted"]["observations"], 1,
        "{state:#}"
    );
    assert_eq!(
        state["not_counted"]["retracted"]["assessments"], 1,
        "{state:#}"
    );
}

/// bn-28yx: a file outside the import roots is refused with two ways on:
/// copying it under an existing root, or adding a root, which is said to
/// change the workspace's configuration.
#[test]
fn a_file_outside_the_import_roots_offers_a_copy_before_a_new_root() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::create_dir_all(cwd.join("evidence")).unwrap();
    std::fs::create_dir_all(cwd.join("outside")).unwrap();
    std::fs::write(cwd.join("evidence/deploy.log"), "deploy started\n").unwrap();
    std::fs::write(cwd.join("outside/far.txt"), "far away\n").unwrap();
    let init = invoke(
        cwd,
        &[
            "init",
            "casework",
            "--import-root",
            "evidence",
            "--no-vault",
        ],
        None,
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    json(
        cwd,
        &["start", "Why?", "--attach", "evidence/deploy.log"],
        None,
        0,
    );
    let (exit, out) = text(cwd, &["source", "add", "outside/far.txt"], None);
    assert_eq!(exit, 2, "{out}");
    let root = std::fs::canonicalize(cwd).unwrap();
    let (far, evidence) = (
        root.join("outside/far.txt").display().to_string(),
        root.join("evidence").display().to_string(),
    );
    let expected = format!(
        "PATH: outside/far.txt resolves to {far}, which is outside the import roots ({evidence}). \
         Copy the file under an import root and add the copy, for example: cp {far} {evidence}/, \
         then source add {evidence}/far.txt. Or add its directory to the workspace's import \
         roots, which changes the workspace configuration for every later command: \
         investigation init {casework} --import-root {outside}",
        casework = root.join("casework").display(),
        outside = root.join("outside").display(),
    );
    assert!(out.contains(&expected), "{out}\n---\n{expected}");
}

/// bn-b1ei, the notes-drop repro: four labelled `source add` lines commit
/// first and both observation lines are refused (`--lines` twice over the
/// same line: once repeating it cites several ranges, ADR 0034). The
/// receipt says the batch is partly written (exit 8) and lists each Source
/// it added, with its ID; the case keeps their labels. The same batch,
/// fixed and resent without a command ID, skips those lines, says so, and
/// writes the rest with no duplicate refusal.
#[test]
fn a_batch_refused_after_its_sources_lists_them_and_resends_without_duplicates() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    std::fs::create_dir(cwd.join("evidence")).unwrap();
    for (name, text) in [
        ("plan-diff", "plan a\nplan b\n"),
        ("notes", "notes a\n"),
        ("grades", "grades\n"),
        ("runs", "runs\n"),
    ] {
        std::fs::write(cwd.join(format!("evidence/{name}.txt")), text).unwrap();
    }
    let batch = |observations: &str| {
        format!(
            "pd: source add evidence/plan-diff.txt\n\
             nt: source add evidence/notes.txt\n\
             gr: source add evidence/grades.txt\n\
             rn: source add evidence/runs.txt\n\
             observation add 'The deploy started and failed' --source {source} {observations} --validity valid\n\
             observation add 'The plans differ' --source @pd {observations} --validity valid\n"
        )
    };
    let (exit, out) = text(cwd, &["batch", "-"], Some(&batch("--lines 1-2 --lines 2")));
    assert_eq!(exit, 8, "{out}");
    assert!(!out.contains("Nothing was written"), "{out}");
    let listed = json(cwd, &["source", "list"], None, 0);
    let added: Vec<&str> = listed["sources"].as_array().unwrap()[1..]
        .iter()
        .map(|source| source["id"].as_str().unwrap())
        .collect();
    assert_eq!(added.len(), 4, "{listed:#}");
    assert!(
        out.contains(&format!(
            "Sources added first (committed): line 1 @pd: {}; line 2 @nt: {}; line 3 @gr: {}; \
             line 4 @rn: {}. The other lines were not written.",
            added[0], added[1], added[2], added[3]
        )),
        "{out}"
    );
    assert!(out.contains("Not written: 2 line(s)."), "{out}");
    assert!(
        out.contains("Line 5 (observation add") && out.contains("Line 6 (observation add"),
        "{out}"
    );
    assert!(
        out.contains("Next: fix the lines not written and resend only them in another batch."),
        "{out}"
    );

    // Resent fixed, as a new command: the source lines are skipped.
    let resent = json(cwd, &["batch", "-"], Some(&batch("--lines 1-2")), 0);
    let lines = resent["batch_sources"].as_array().unwrap();
    assert_eq!(lines.len(), 4, "{resent:#}");
    for (line, id) in lines.iter().zip(&added) {
        assert_eq!(line["sources"][0], *id, "{resent:#}");
        assert_eq!(line["skipped"], true, "{resent:#}");
    }
    assert!(resent["items"]["5"].as_str().unwrap().starts_with("obs-"));
    let plans = resent["items"]["6"].as_str().unwrap();
    let shown = json(cwd, &["show", plans, "--depth", "full"], None, 0).to_string();
    assert!(shown.contains(added[0]), "{shown}");
    let (exit, out) = text(cwd, &["batch", "-"], Some(&batch("--lines 1")));
    assert_eq!(exit, 0, "{out}");
    assert!(
        out.contains(&format!(
            "line 1 @pd: {} (already added under @pd; not added again)",
            added[0]
        )),
        "{out}"
    );
    let listed = json(cwd, &["source", "list"], None, 0);
    assert_eq!(listed["sources"].as_array().unwrap().len(), 5, "{listed:#}");

    // A later batch names an earlier batch's Source by its label alone.
    let later = json(
        cwd,
        &["batch", "-"],
        Some("observation add 'The notes say a' --source @nt --lines 1 --validity valid\n"),
        0,
    );
    let shown = json(
        cwd,
        &[
            "show",
            later["items"]["1"].as_str().unwrap(),
            "--depth",
            "full",
        ],
        None,
        0,
    )
    .to_string();
    assert!(shown.contains(added[1]), "{shown}");

    // The JSON receipt of a batch refused after its sources carries them.
    std::fs::write(cwd.join("evidence/extra.txt"), "extra\n").unwrap();
    let partial = json(
        cwd,
        &["batch", "-", "--command-id", "extra"],
        Some(
            "x1: source add evidence/extra.txt\nobservation add 'X' --source @x1 --lines 1 --lines 1\n",
        ),
        8,
    );
    let extra = partial["batch_sources"][0]["sources"][0].as_str().unwrap();
    assert!(extra.starts_with("src-"), "{partial:#}");
    assert_eq!(partial["batch_sources"][0]["label"], "x1", "{partial:#}");
    assert_eq!(partial["refused_lines"][0]["line"], 2, "{partial:#}");
    assert_eq!(
        partial["case_state"]["counts"]["observations"], 5,
        "{partial:#}"
    );
    // Its receipt lookup lists the committed line.
    let lookup = json(cwd, &["receipt", "extra"], None, 0);
    assert_eq!(lookup["result"], "not_found_at_snapshot", "{lookup:#}");
    assert_eq!(
        lookup["batch_sources"][0]["sources"][0], extra,
        "{lookup:#}"
    );
}

/// The Source `id` as the journal records it: its body, with the acquisition
/// time left out, and the `client_ref` of the change that created it.
fn journaled_source(cwd: &Path, id: &str) -> (Value, Value) {
    let cases = cwd.join("casework/state/cases");
    for case in std::fs::read_dir(cases).unwrap() {
        for event in std::fs::read_dir(case.unwrap().path().join("events")).unwrap() {
            let event: Value =
                serde_json::from_slice(&std::fs::read(event.unwrap().path()).unwrap()).unwrap();
            let accepted = &event["accepted_operations"];
            let Some(record) = accepted["records"]
                .as_array()
                .unwrap()
                .iter()
                .find(|record| record["header"]["id"] == id)
            else {
                continue;
            };
            let change = accepted["created"]
                .as_array()
                .unwrap()
                .iter()
                .find(|change| change["id"] == id)
                .unwrap();
            let mut body = record["body"].clone();
            body["acquisition"]["acquired_at"]["timestamp"] = Value::Null;
            return (body, change["client_ref"].clone());
        }
    }
    panic!("{id} is not in the journal");
}

/// bn-b1ei: a batch line's label names the change that created its Source,
/// as `batch-LABEL` names every other batch item; the Source itself is the
/// one `source add` records without a label, body for body.
#[test]
fn a_labelled_source_line_names_the_change_and_leaves_the_source_as_it_is() {
    let labelled = tempfile::tempdir().unwrap();
    let plain = tempfile::tempdir().unwrap();
    let mut found = Vec::new();
    for (dir, lines) in [
        (&labelled, "s1: source add cache.log --title 'Cache log'\n"),
        (&plain, "source add cache.log --title 'Cache log'\n"),
    ] {
        let cwd = dir.path();
        casework(cwd);
        std::fs::write(cwd.join("cache.log"), "cache miss rate 40%\n").unwrap();
        let written = json(cwd, &["batch", "-"], Some(lines), 0);
        let id = written["batch_sources"][0][0]["source_id"]
            .as_str()
            .unwrap()
            .to_owned();
        found.push(journaled_source(cwd, &id));
    }
    assert_eq!(found[0].1, "batch-s1");
    assert_eq!(found[1].1, "source:0");
    assert_eq!(found[0].0, found[1].0, "the label changed the Source");
}

/// bn-1xwe: `comparison revise CMP_ID --reason WHY` revises a comparison
/// without JSON: unchanged fields are kept, the option and criterion stay,
/// a worded basis follows the new outcome and rationale, and a later batch
/// names the comparison by its label.
#[test]
fn comparison_revise_keeps_what_it_does_not_change_and_takes_a_batch_label() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let written = json(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "o1: observation add 'Migration 0042 failed' --source {source} --lines 2 --validity valid --caveat 'One run'\n\
             k1: option criterion 'Operator effort' --kind soft --direction lower --scale 'Hours per week' --unit h\n\
             p1: option add 'Run a cron poller'\n\
             c1: option compare @p1 --criterion @k1 --outcome fails --reason 'Needs daily tending' --evidence @o1 --method 'Ops review'\n"
        )),
        0,
    );
    let comparison = written["items"]["c1"].as_str().unwrap();
    let before = json(cwd, &["show", comparison, "--depth", "full"], None, 0);

    let printed = json(
        cwd,
        &[
            "comparison",
            "revise",
            comparison,
            "--reason",
            "The poller now self-heals",
            "--outcome",
            "meets",
            "--rationale",
            "Weekly tending only",
            "--print-envelope",
        ],
        None,
        0,
    );
    let payload = &printed["operations"][0]["payload"];
    assert_eq!(payload["comparison_ref"]["revision"], 1, "{printed:#}");
    let replacement = &payload["replacement"];
    assert_eq!(replacement["outcome"], "meets");
    assert_eq!(replacement["method"], "Ops review", "kept: {printed:#}");
    assert_eq!(
        replacement["basis"],
        json!({"kind":"qualitative","statement":"Weekly tending only"})
    );
    assert_eq!(replacement["evidence_refs"].as_array().unwrap().len(), 1);
    assert!(
        before
            .to_string()
            .contains(replacement["option_ref"]["id"].as_str().unwrap())
    );

    // A later batch names it by its label; the revision is committed.
    let revised = json(
        cwd,
        &["batch", "-"],
        Some(
            "comparison revise @c1 --reason 'The poller now self-heals' --outcome meets --rationale 'Weekly tending only'\n",
        ),
        0,
    );
    assert_eq!(revised["updated"][0]["id"], comparison, "{revised:#}");
    assert_eq!(revised["updated"][0]["revision"], 2, "{revised:#}");
    let shown = json(cwd, &["show", comparison, "--depth", "full"], None, 0).to_string();
    assert!(shown.contains("Weekly tending only"), "{shown}");

    // A revision needs its reason.
    let output = invoke(
        cwd,
        &[
            "--workspace",
            "casework",
            "comparison",
            "revise",
            comparison,
            "--outcome",
            "fails",
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(2), "{output:?}");
}

/// bn-3a7k: the receipt maps each label to its ID on a line of its own, and a
/// dry run says its IDs are placeholders that the real run replaces.
#[test]
fn a_receipt_lists_one_label_and_id_per_line_and_a_dry_run_says_its_ids_are_placeholders() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let lines = format!(
        "o1: observation add 'Migration 0042 failed' --source {source} --quote 'migration 0042 failed' --validity valid --limitations '[\"One run\"]'\n\
         h1: hypothesis add 'The migration ran twice' --falsifier 'Only one run is logged'\n\
         h2: hypothesis add 'The column was added by hand' --falsifier 'No manual change is logged'\n"
    );

    let (exit, dry) = text(cwd, &["batch", "-", "--dry-run"], Some(&lines));
    assert_eq!(exit, 0, "{dry}");
    let (exit, real) = text(cwd, &["batch", "-"], Some(&lines));
    assert_eq!(exit, 0, "{real}");

    // The pairs wrap on a few lines under one heading (bn-3jd7): `@label ID,`.
    let items = |out: &str| -> Vec<(String, String)> {
        let at = out.find("Items").expect("an Items heading");
        let mut block = String::new();
        for (number, line) in out[at..].lines().enumerate() {
            if number > 0 && !line.starts_with(' ') {
                break;
            }
            block.push_str(line);
            block.push(' ');
        }
        let words: Vec<&str> = block.split_whitespace().collect();
        words
            .windows(2)
            .filter(|pair| pair[0].starts_with('@') && !pair[0].ends_with(','))
            .map(|pair| (pair[0].to_owned(), pair[1].trim_end_matches(',').to_owned()))
            .collect()
    };
    assert!(real.contains("\nItems: @"), "{real}");
    let real_items = items(&real);
    assert_eq!(
        real_items
            .iter()
            .map(|(l, _)| l.as_str())
            .collect::<Vec<_>>(),
        ["@h1", "@h2", "@o1"],
        "{real}"
    );
    assert!(!real.contains("placeholder"), "{real}");

    // The dry run lists the same labels, says plainly that the IDs are
    // placeholders and that the real run replaces them.
    let dry_items = items(&dry);
    assert_eq!(
        dry_items.iter().map(|(l, _)| l).collect::<Vec<_>>(),
        real_items.iter().map(|(l, _)| l).collect::<Vec<_>>(),
        "{dry}"
    );
    assert!(
        dry.contains("Items (placeholder IDs, not the real ones: the real run replaces every ID listed here with a different one; do not copy them, name items by label):\n  @"),
        "{dry}"
    );
    for ((_, planned), (_, committed)) in dry_items.iter().zip(&real_items) {
        assert_ne!(planned, committed, "{dry}\n{real}");
    }

    // JSON keeps its `items` map, and flags a dry run's IDs.
    let again = json(cwd, &["batch", "-", "--dry-run"], Some(&lines), 0);
    assert_eq!(again["placeholder_ids"], true, "{again:#}");
    assert!(again["items"]["h1"].is_string(), "{again:#}");
}

/// bn-3qvw: a `source add` receipt and `source list` do not grow with the case.
#[test]
fn source_add_and_source_list_stay_small_as_the_case_grows() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let mut lines = String::new();
    for n in 0..60 {
        lines.push_str(&format!(
            "o{n}: observation add 'Observation number {n}' --source {source} --quote 'deploy started' --validity valid\n"
        ));
    }
    let (exit, out) = text(cwd, &["batch", "-"], Some(&lines));
    assert_eq!(exit, 0, "{out}");
    std::fs::write(cwd.join("second.log"), "a second file\nwith two lines\n").unwrap();
    let (exit, added) = text(cwd, &["source", "add", "second.log"], None);
    assert_eq!(exit, 0, "{added}");
    assert!(added.len() < 800, "{} bytes: {added}", added.len());
    assert!(!added.contains("Case now"), "{added}");
    assert!(!added.contains("obs-"), "{added}");
    let (exit, listed) = text(cwd, &["source", "list"], None);
    assert_eq!(exit, 0, "{listed}");
    assert_eq!(listed.lines().count(), 2, "{listed}");
    assert!(listed.len() < 400, "{} bytes: {listed}", listed.len());
}

fn hypothesis_count(cwd: &Path) -> usize {
    ids(&json(cwd, &["hypothesis", "list"], None, 0)).len()
}

const KEYLESS: &str = "h1: hypothesis add 'The migration ran twice' --falsifier 'One run only'\n\
                       h2: hypothesis add 'The disk filled' --falsifier 'Disk had room'\n";

#[test]
fn the_same_batch_content_again_replays_and_writes_nothing() {
    // bn-37vu: a batch run twice by mistake wrote every record again.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    std::fs::write(cwd.join("again.batch"), KEYLESS).unwrap();
    let first = json(cwd, &["batch", "again.batch"], None, 0);
    let key = first["batch_command_id"].as_str().unwrap().to_owned();
    assert_eq!(first["key_derived"], true, "{first}");
    assert_eq!(first["replayed"], false, "{first}");
    assert_eq!(hypothesis_count(cwd), 2);

    let second = json(cwd, &["batch", "again.batch"], None, 0);
    assert_eq!(second["result"], "already_committed", "{second}");
    assert_eq!(second["replayed"], true, "{second}");
    assert_eq!(second["batch_command_id"], key.as_str(), "{second}");
    assert_eq!(hypothesis_count(cwd), 2, "a replay writes nothing new");
    let (exit, shown) = text(cwd, &["batch", "again.batch"], None);
    assert_eq!(exit, 0, "{shown}");
    assert!(shown.contains(&format!("Command ID: {key}")), "{shown}");
    assert!(shown.contains("Replayed an earlier batch"), "{shown}");
    assert!(shown.contains("nothing new was written"), "{shown}");
    assert!(shown.contains("--command-id"), "{shown}");
    assert_eq!(hypothesis_count(cwd), 2);

    // On purpose: a new key writes the content again.
    let again = json(
        cwd,
        &["batch", "again.batch", "--command-id", "on-purpose-1"],
        None,
        0,
    );
    assert_eq!(again["key_derived"], false, "{again}");
    assert_eq!(again["batch_command_id"], "on-purpose-1", "{again}");
    assert_eq!(hypothesis_count(cwd), 4);
}

#[test]
fn one_changed_byte_is_a_new_batch_and_stdin_matches_the_file() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    std::fs::write(cwd.join("a.batch"), KEYLESS).unwrap();
    json(cwd, &["batch", "a.batch"], None, 0);
    assert_eq!(hypothesis_count(cwd), 2);

    // The same bytes on stdin are the same batch.
    let replay = json(cwd, &["batch", "-"], Some(KEYLESS), 0);
    assert_eq!(replay["result"], "already_committed", "{replay}");
    assert_eq!(hypothesis_count(cwd), 2);

    // One byte changed writes.
    let changed = KEYLESS.replace("filled", "filler");
    let written = json(cwd, &["batch", "-"], Some(&changed), 0);
    assert_eq!(written["replayed"], false, "{written}");
    assert_eq!(hypothesis_count(cwd), 4);
    // And that one replays on its own stdin.
    let replay = json(cwd, &["batch", "-"], Some(&changed), 0);
    assert_eq!(replay["replayed"], true, "{replay}");
    assert_eq!(hypothesis_count(cwd), 4);
}

#[test]
fn an_explicit_command_id_still_replays_by_its_key_and_a_dry_run_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    // A dry run writes nothing and does not use up the content's key.
    let dry = json(cwd, &["batch", "-", "--dry-run"], Some(KEYLESS), 0);
    assert_eq!(dry["result"], "dry_run", "{dry}");
    assert_eq!(hypothesis_count(cwd), 0);
    json(cwd, &["batch", "-"], Some(KEYLESS), 0);
    assert_eq!(hypothesis_count(cwd), 2);
    let dry = json(cwd, &["batch", "-", "--dry-run"], Some(KEYLESS), 0);
    assert_eq!(dry["would_result"], "already_committed", "{dry}");
    assert_eq!(hypothesis_count(cwd), 2);

    // Explicit keys: the same key replays, a different key writes, whatever
    // the content.
    let args = ["batch", "-", "--command-id", "mine-1"];
    json(cwd, &args, Some(KEYLESS), 0);
    assert_eq!(hypothesis_count(cwd), 4);
    let replay = json(cwd, &args, Some(KEYLESS), 0);
    assert_eq!(replay["result"], "already_committed", "{replay}");
    assert_eq!(replay["key_derived"], false, "{replay}");
    assert_eq!(hypothesis_count(cwd), 4);
    json(
        cwd,
        &["batch", "-", "--command-id", "mine-2"],
        Some(KEYLESS),
        0,
    );
    assert_eq!(hypothesis_count(cwd), 6);
}

#[test]
fn a_hypothesis_line_names_a_rival_or_a_question_by_batch_label() {
    // bn-2mqt: --rival @label of the same batch, like --evidence @label.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    casework(cwd);
    let lines = "q1: question add 'Which fix first?'\n\
         h1: hypothesis add 'The migration ran twice' --falsifier 'One run only' --question @q1\n\
         h2: hypothesis add 'The disk filled' --falsifier 'Disk had room' --rival @h1 --question @q1\n\
         h3: hypothesis add 'A lock timed out' --falsifier 'No lock wait' --rival @h1 @h2 --question @q1\n\
         hypothesis amend @h3 --rival @h2,@h1 --reason 'Both rivals matter'\n";
    let receipt = json(cwd, &["batch", "-"], Some(lines), 0);
    let items = &receipt["items"];
    let h1 = items["h1"].as_str().unwrap();
    let h2 = items["h2"].as_str().unwrap();
    let h3 = items["h3"].as_str().unwrap();
    let rivals = |id: &str| -> Vec<String> {
        let shown = json(cwd, &["show", id, "--depth", "full"], None, 0);
        shown["record"]["body"]["rival_refs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|reference| reference["id"].as_str().unwrap().to_owned())
            .collect()
    };
    assert_eq!(rivals(h2), vec![h1.to_owned()]);
    assert_eq!(rivals(h3), vec![h2.to_owned(), h1.to_owned()]);

    // A label of an earlier batch works too.
    let later = json(
        cwd,
        &["batch", "-"],
        Some(
            "hypothesis add 'A cache was stale' --falsifier 'Cache cold' --question @q1 --rival @h1 --rival @h3\n",
        ),
        0,
    );
    assert!(later["created"].as_array().unwrap().len() == 1, "{later}");
}

#[test]
fn labels_of_earlier_batches_show_in_the_receipt_the_refusal_and_the_brief() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let first = format!(
        "o1: observation add 'Migration failed' --source {source} --lines 2 --validity valid\n\
         h1: hypothesis add 'Ran twice'\n"
    );
    let (exit, out) = text(cwd, &["batch", "-"], Some(&first));
    assert_eq!(exit, 0, "{out}");
    assert!(!out.contains("Earlier labels"), "{out}");

    // A later batch (a new process) resolves @h1 and lists the case's labels.
    let second = format!(
        "o2: observation add 'Second' --source {source} --lines 3 --validity valid\n\
         assessment add @h1 --relation supports --evidence @o2 --reason r\n"
    );
    let (exit, out) = text(cwd, &["batch", "-"], Some(&second));
    assert_eq!(exit, 0, "{out}");
    assert!(
        out.contains("Items: @2 assess-") && out.contains(", @o2 obs-"),
        "{out}"
    );
    assert!(
        out.contains("\nEarlier labels: @h1 hyp-") && out.contains(", @o1 obs-"),
        "{out}"
    );
    assert!(!out.contains("Earlier labels: @o2"), "{out}");

    // An unknown label names the known ones with their IDs.
    let (exit, out) = text(
        cwd,
        &["batch", "-", "--atomic"],
        Some("assessment add @h1 --relation supports --evidence @o9 --reason r\n"),
    );
    assert_eq!(exit, 2, "{out}");
    assert!(
        out.contains("is @o9") && out.contains("@h1 hyp-") && out.contains("@o1 obs-"),
        "{out}"
    );

    // The brief shows each label beside its record's ID.
    let (exit, out) = text(cwd, &["brief"], None);
    assert_eq!(exit, 0, "{out}");
    let labelled = |id: &str, label: &str| {
        out.lines()
            .any(|line| line.starts_with(id) && line.ends_with(label))
    };
    assert!(labelled("obs-", "  @o1"), "{out}");
    assert!(labelled("obs-", "  @o2"), "{out}");
    let (exit, out) = text(cwd, &["brief", "--since", "1"], None);
    assert_eq!(exit, 0, "{out}");
    assert!(out.contains("  @h1\n"), "{out}");
}

/// The `gaps list` entries of one rule.
fn gaps_of(cwd: &Path, rule: &str) -> Vec<Value> {
    json(cwd, &["gaps", "list"], None, 0)["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|gap| gap["rule_id"] == rule)
        .cloned()
        .collect()
}

#[test]
fn ruling_an_option_out_leaves_its_comparisons_current_in_next_and_gaps() {
    // bn-2egi: ruling out an option against a criterion revised the option,
    // and `next` then listed every comparison of it as stale although `show`
    // judged them current. A changed description still stales them.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let written = json(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "oa: option add 'Option A'\n\
             ob: option add 'Option B'\n\
             k1: option criterion 'Speed' --kind soft\n\
             k2: option criterion 'Cost' --kind soft\n\
             o1: observation add 'Migration 0042 failed' --source {source} --lines 2 --caveat 'One run'\n\
             option compare @oa --criterion @k1 --outcome fails --reason r1 --evidence @o1\n\
             option compare @oa --criterion @k2 --outcome meets --reason r2 --evidence @o1\n\
             option compare @ob --criterion @k1 --outcome meets --reason r3 --evidence @o1\n\
             option compare @ob --criterion @k2 --outcome meets --reason r4 --evidence @o1\n\
             option dispose @oa --lifecycle ruled_out --criterion @k1 --reason 'Too slow'\n"
        )),
        0,
    );
    let rule = "comparison.stale_dependency_revision";
    assert!(gaps_of(cwd, rule).is_empty(), "{:#?}", gaps_of(cwd, rule));
    for line in ["6", "7", "8", "9"] {
        let id = written["items"][line].as_str().unwrap();
        let shown = json(cwd, &["show", id], None, 0);
        assert_eq!(shown["freshness"]["state"], "current", "{shown:#}");
    }
    let (exit, next) = text(cwd, &["next"], None);
    assert_eq!(exit, 0, "{next}");
    assert!(!next.contains("earlier Option or Criterion"), "{next}");
    // Control: a changed description is a change in substance.
    let option = written["items"]["oa"].as_str().unwrap();
    json(
        cwd,
        &[
            "option",
            "amend",
            option,
            "--reason",
            "Clarify",
            "--description",
            "Option A, nightly",
        ],
        None,
        0,
    );
    assert_eq!(gaps_of(cwd, rule).len(), 2, "{:#?}", gaps_of(cwd, rule));
}

#[test]
fn a_finished_run_asks_what_it_showed_not_for_reconciliation() {
    // bn-3qfh: a failed run with a recorded status was listed in `next` as a
    // Run with "a partial or unknown outcome" to reconcile, the same as a
    // run still running. A finished run has a result; what is missing is an
    // Observation of what it showed, and that clears the gap.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = casework(cwd);
    let case = json(cwd, &["case", "list"], None, 0)["cases"][0]["id"].clone();
    let record = |key: &str, status: &str| {
        let envelope = json!({
            "schema_version":"inv.command.v1","command_id":key,"case_id":case,"actor":ACTOR,
            "preconditions":[],"operations":[{"op":"run.record","payload":{
                "intent":{"kind":"exploration","intent":format!("Run {key}.")},
                "producer":ACTOR,"artifact_refs":[],"execution_status":status,
                "evidence_completeness":"missing","evidence_kind":"observational",
                "variables_changed":[]}}],
        });
        let receipt = json(
            cwd,
            &["record", "--input", "-"],
            Some(&envelope.to_string()),
            0,
        );
        receipt["created"][0]["id"].as_str().unwrap().to_owned()
    };
    let failed = record("failed-run", "failed");
    let running = record("live-run", "running");
    let rule = "run.outcome_incomplete_or_unknown";
    let reason_of = |id: &str| {
        gaps_of(cwd, rule)
            .iter()
            .find(|gap| gap["subject_refs"][0]["id"] == id)
            .map(|gap| gap["reason"].as_str().unwrap().to_owned())
    };
    let failed_reason = reason_of(&failed).expect("a failed run with missing evidence is listed");
    assert!(
        failed_reason.contains("no Observation records what it showed"),
        "{failed_reason}"
    );
    assert!(
        !failed_reason.contains("partial or unknown"),
        "{failed_reason}"
    );
    let running_reason = reason_of(&running).expect("a running run is listed");
    assert!(
        running_reason.contains("partial or unknown outcome"),
        "{running_reason}"
    );
    let (_, next) = text(cwd, &["next"], None);
    assert!(
        next.contains("no Observation records what it showed"),
        "{next}"
    );

    json(
        cwd,
        &[
            "observation",
            "add",
            "The suite failed at migration 0042",
            "--source",
            &source,
            "--lines",
            "2",
            "--caveat",
            "One run",
            "--run-ref",
            &format!(r#"{{"id":"{failed}","revision":1}}"#),
        ],
        None,
        0,
    );
    assert!(
        reason_of(&failed).is_none(),
        "an observed failed run needs nothing"
    );
    assert!(
        reason_of(&running).is_some(),
        "a running run is still unfinished"
    );
}
