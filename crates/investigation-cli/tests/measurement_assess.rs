//! bn-3xf8: `measurement assess` records the same judgment as the
//! `measurement.assess` envelope, as a command and as a batch line, and the
//! gap and next text that asks for it names the command.

use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

fn invoke(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
    let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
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
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

struct Case {
    root: tempfile::TempDir,
    case: String,
    commands: usize,
}

impl Case {
    fn new() -> Self {
        let root = tempfile::tempdir().unwrap();
        let here = root.path().to_str().unwrap().to_owned();
        let (code, out, err) = invoke(
            root.path(),
            &["init", ".", "--no-vault", "--import-root", &here, "--json"],
            None,
        );
        assert_eq!(code, 0, "{out}{err}");
        let mut case = Self {
            root,
            case: String::new(),
            commands: 0,
        };
        let receipt = case.submit(
            "case.create",
            json!({"title": "Latency", "mode": "explore"}),
        );
        case.case = receipt["created"][0]["id"].as_str().unwrap().to_owned();
        case
    }

    fn submit(&mut self, op: &str, payload: Value) -> Value {
        self.commands += 1;
        let input = json!({
            "schema_version": "inv.command.v1",
            "command_id": format!("assess-{}", self.commands),
            "case_id": if self.case.is_empty() { Value::Null } else { json!(self.case) },
            "actor": "agent:assess", "preconditions": [],
            "operations": [{"op": op, "payload": payload}],
        });
        let (code, out, err) = invoke(
            self.root.path(),
            &["record", "--input", "-", "--json"],
            Some(&input.to_string()),
        );
        assert_eq!(code, 0, "{op}: {out}{err}");
        serde_json::from_str(&out).unwrap()
    }

    /// One measurement Observation with no assessment; its ID.
    fn measured(&mut self, value: &str) -> String {
        let receipt = self.submit(
            "observation.add",
            json!({
                "value": {"kind": "measurement", "value": value, "unit": "ms"},
                "basis": {"kind": "assertion", "assertion": "Reported by the recorder.", "context": null},
                "validity": "unknown", "quality": [], "limitations": [],
                "evidence_kind": "observational", "variables_changed": []
            }),
        );
        receipt["created"][0]["id"].as_str().unwrap().to_owned()
    }

    fn run(&self, args: &[&str], stdin: Option<&str>) -> (i32, String, String) {
        let mut argv = vec!["--case", self.case.as_str(), "--actor", "agent:assess"];
        argv.extend_from_slice(args);
        invoke(self.root.path(), &argv, stdin)
    }

    fn json(&self, args: &[&str]) -> Value {
        let mut argv = args.to_vec();
        argv.extend(["--json"]);
        let (code, out, err) = self.run(&argv, None);
        assert_eq!(code, 0, "{args:?}: {out}{err}");
        serde_json::from_str(&out).unwrap()
    }

    fn judgment(&self, observation: &str) -> Value {
        let shown = self.json(&["show", observation, "--depth", "full"]);
        shown["record"]["body"]["measurement_assessment"]["judgments"][0].clone()
    }
}

/// The judgment without what differs between two records.
fn comparable(mut judgment: Value) -> Value {
    for key in ["accepted_at_sequence", "observation_revision"] {
        judgment.as_object_mut().unwrap().remove(key);
    }
    judgment
}

const CHECK: &str = "Compared the sample count with the instrument log";

#[test]
fn the_command_records_the_judgment_the_envelope_records() {
    let mut case = Case::new();
    let by_command = case.measured("175");
    let by_envelope = case.measured("175");
    let (code, out, err) = case.run(
        &[
            "measurement",
            "assess",
            &by_command,
            "--validity",
            "valid",
            "--reason",
            "No samples were dropped",
            "--check",
            CHECK,
            "--caveat",
            "One run only",
            "--channel",
            "p99",
        ],
        None,
    );
    assert_eq!(code, 0, "{out}{err}");
    case.submit(
        "measurement.assess",
        json!({
            "observation_ref": {"id": by_envelope, "revision": 1},
            "channel": "p99",
            "validity": "valid",
            "verification": [{"kind": "equivalent", "justification": CHECK, "evidence_refs": []}],
            "rationale": "No samples were dropped",
            "limits": ["One run only"],
        }),
    );
    let command = case.judgment(&by_command);
    assert_eq!(command["validity"], "valid");
    assert_eq!(
        command["verification"][0]["qualification"],
        "assessor_justified"
    );
    assert_eq!(comparable(command), comparable(case.judgment(&by_envelope)));
}

#[test]
fn invalid_needs_no_check_and_valid_without_one_is_refused() {
    let mut case = Case::new();
    let observation = case.measured("12");
    let (code, out, err) = case.run(
        &[
            "measurement",
            "assess",
            &observation,
            "--validity",
            "valid",
            "--reason",
            "Looks right",
        ],
        None,
    );
    assert_ne!(code, 0, "{out}{err}");
    let (code, out, err) = case.run(
        &[
            "measurement",
            "assess",
            &observation,
            "--validity",
            "invalid",
            "--reason",
            "Samples dropped",
        ],
        None,
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(case.judgment(&observation)["validity"], "invalid");
    let (code, _, err) = case.run(
        &[
            "measurement",
            "assess",
            &observation,
            "--validity",
            "invalid",
            "--reason",
            "x",
            "--evidence",
            &observation,
        ],
        None,
    );
    assert_ne!(code, 0);
    assert!(err.contains("--check"), "{err}");
}

#[test]
fn a_batch_line_assesses_a_committed_observation_by_id_or_earlier_label() {
    let mut case = Case::new();
    let by_id = case.measured("30");
    let (code, out, err) = case.run(
        &["batch", "-"],
        Some(&format!(
            "measurement assess {by_id} --validity invalid --reason 'Samples dropped in the window'\n"
        )),
    );
    assert_eq!(code, 0, "{out}{err}");
    assert_eq!(case.judgment(&by_id)["validity"], "invalid");

    // A label of an earlier batch names the committed observation.
    std::fs::write(case.root.path().join("run.log"), "latency 30 ms\n").unwrap();
    let (code, out, err) = case.run(&["source", "add", "run.log", "--json"], None);
    assert_eq!(code, 0, "{out}{err}");
    let added: Value = serde_json::from_str(&out).unwrap();
    let source = added["created"][0]["id"].as_str().unwrap().to_owned();
    let line = format!("m1: observation add 'Latency was 30 ms' --source {source} --lines 1\n");
    let (code, out, err) = case.run(&["batch", "-"], Some(&line));
    assert_eq!(code, 0, "{out}{err}");
    let (code, out, err) = case.run(
        &["batch", "-"],
        Some("measurement assess @m1 --validity invalid --reason 'Clock drift'\n"),
    );
    assert_eq!(code, 0, "{out}{err}");

    // A label of the same batch works too: the batch commits the
    // observation first and the assessment as its own transaction.
    let line = format!(
        "m2: observation add 'Latency was 31 ms' --source {source} --lines 1 --caveat 'x'\n\
         measurement assess @m2 --validity invalid --reason 'Clock drift'\n"
    );
    let (code, out, err) = case.run(&["batch", "-"], Some(&line));
    assert_eq!(code, 0, "{out}{err}");
    assert!(out.contains("2 transactions"), "{out}");
}

#[test]
fn the_gap_and_next_text_name_the_command() {
    let mut case = Case::new();
    let observation = case.measured("175");
    let gaps = case.json(&["gaps", "list"]);
    let gap = gaps["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|gap| gap["rule_id"] == "observation.validity_context_missing")
        .expect("the measurement has a validity gap");
    let command = gap["commands"][0]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect::<Vec<_>>()
        .join(" ");
    assert!(
        command.contains(&format!("measurement assess {observation}")),
        "{command}"
    );
    let (code, text, err) = case.run(&["gaps", "list"], None);
    assert_eq!(code, 0, "{err}");
    assert!(
        text.contains(&format!("measurement assess {observation}")),
        "{text}"
    );
}

#[test]
fn the_recorded_validity_warning_and_the_citation_repair_name_the_command() {
    let mut case = Case::new();
    let receipt = case.submit(
        "observation.add",
        json!({
            "value": {"kind": "measurement", "value": "9", "unit": "ms"},
            "basis": {"kind": "assertion", "assertion": "Reported by the recorder.", "context": null},
            "validity": "valid", "quality": [], "limitations": [],
            "evidence_kind": "observational", "variables_changed": []
        }),
    );
    let observation = receipt["created"][0]["id"].as_str().unwrap().to_owned();
    let warnings = receipt["warnings"].to_string();
    assert!(
        warnings.contains(&format!("measurement assess {observation}")),
        "{warnings}"
    );

    // Citing an unjudged measurement is refused, and the repair is the command.
    let unjudged = case.measured("11");
    let question = case.submit(
        "question.create",
        json!({"wording": "Which factor explains it?", "importance": "normal"}),
    );
    let hypothesis = case.submit(
        "hypothesis.create",
        json!({
            "question_ref": question["created"][0], "statement": "The cache is cold",
            "assumption_refs": [], "rival_refs": [], "applicability": "The fixture only.",
            "possible_falsifiers": ["Warm runs are slow too."]
        }),
    );
    let hypothesis = hypothesis["created"][0]["id"].as_str().unwrap().to_owned();
    let (code, out, err) = case.run(
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "supports",
            "--evidence",
            &unjudged,
            "--reason",
            "It fits",
            "--json",
        ],
        None,
    );
    assert_ne!(code, 0, "{out}{err}");
    let failure: Value =
        serde_json::from_str(&out).unwrap_or_else(|_| serde_json::from_str(&err).unwrap());
    let text = failure.to_string();
    assert!(
        text.contains(&format!("measurement assess {unjudged}")),
        "{text}"
    );
    assert!(!text.contains("observation correct"), "{text}");
}

#[test]
fn a_batch_cites_a_measurement_it_assessed_earlier_in_the_batch() {
    let case = Case::new();
    let added = case.json(&["hypothesis", "add", "The cache is cold"]);
    let hypothesis = added["created"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|item| item["id"].as_str().filter(|id| id.starts_with("hyp-")))
        .unwrap()
        .to_owned();
    std::fs::write(
        case.root.path().join("run.log"),
        "latency 30 ms\nlatency 31 ms\n",
    )
    .unwrap();
    let added = case.json(&["source", "add", "run.log"]);
    let source = added["created"][0]["id"].as_str().unwrap().to_owned();
    let (code, out, err) = case.run(
        &["batch", "-", "--json"],
        Some(&format!(
            "m1: observation add 'Latency was 30 ms' --source {source} --lines 1\n\
             m2: observation add 'Latency was 31 ms' --source {source} --lines 2\n"
        )),
    );
    assert_eq!(code, 0, "{out}{err}");
    let receipt: Value = serde_json::from_str(&out).unwrap();
    let by_id = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|item| item["id"].as_str().filter(|id| id.starts_with("obs-")))
        .unwrap()
        .to_owned();
    // The raw ID and an earlier batch's label both name the observation the
    // batch assessed; the lines after it cite the revision it wrote.
    for (target, other) in [(by_id.as_str(), "@m2"), ("@m2", by_id.as_str())] {
        let lines = format!(
            "measurement assess {target} --validity valid --reason 'Recorder is calibrated' --check 'Compared with the wall clock'\n\
             assessment add {hypothesis} --relation supports --evidence {target} --reason 'Cold reads are slow'\n\
             conclusion add 'The cache is cold ({other})' --support {target} --scope 'This run only'\n"
        );
        let (code, out, err) = case.run(&["batch", "-"], Some(&lines));
        assert_eq!(code, 0, "{target}: {out}{err}");
    }
}
