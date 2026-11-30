//! bn-3i61 (Gemini review, bn-thj4): `conclusion request-review`,
//! `conclusion validate` and `decision accept` fill in the transaction
//! preconditions their gate requires, from the current case, so they pass
//! as typed; and a refusal's text names the expected and actual values.
use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:cli-test";

fn invoke(cwd: &Path, args: &[&str], stdin: Option<&Value>) -> std::process::Output {
    let mut command = Command::new(env!("CARGO_BIN_EXE_investigation"));
    command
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
        });
    let mut process = command.spawn().unwrap();
    if let Some(stdin) = stdin {
        let mut pipe = process.stdin.take().unwrap();
        pipe.write_all(&serde_json::to_vec(stdin).unwrap()).unwrap();
    }
    process.wait_with_output().unwrap()
}

fn run(cwd: &Path, args: &[&str], stdin: Option<&Value>, exit: i32) -> Value {
    let output = invoke(cwd, args, stdin);
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{args:?}\n{stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout).expect(&stdout)
}

struct Case<'a> {
    root: &'a Path,
    id: String,
}

impl Case<'_> {
    fn one(&self, key: &str, op: &str, payload: Value) -> Value {
        let command = json!({
            "schema_version":"inv.command.v1", "command_id":key, "case_id":self.id,
            "actor":ACTOR, "preconditions":[], "operations":[{"op":op,"payload":payload}]
        });
        let receipt = run(
            self.root,
            &["record", "--input", "-", "--json"],
            Some(&command),
            0,
        );
        let change = receipt["created"]
            .get(0)
            .or_else(|| receipt["updated"].get(0))
            .unwrap();
        json!({"id":change["id"],"revision":change["revision"]})
    }

    fn basis(&self, subject: &Value) -> Value {
        run(
            self.root,
            &[
                "show",
                subject["id"].as_str().unwrap(),
                "--depth",
                "full",
                "--json",
            ],
            None,
            0,
        )["review_basis"]
            .clone()
    }

    fn review(&self, key: &str, subject: &Value) -> Value {
        let basis = self.basis(subject);
        self.one(key, "review.submit", json!({
            "kind":"validation","subject_ref":basis["subject_ref"],"basis_digest":basis["basis_digest"],
            "read_set":basis["read_set"],"method":"Read the recorded basis.","materials_examined":[],
            "shared_dependencies":[],"objection_refs":[],"verdict":"supports","caveats":["One reading."],
            "context_isolation":"fresh_context_unblinded","context":{
                "saw_original_conclusion":{"state":"known","value":true},
                "gathered_new_evidence":{"state":"known","value":false},
                "method_or_source_changes":[],"activity":"Read the recorded basis.",
                "dependencies":"shared","dependence_basis":"Same recorded data."}
        }))
    }

    /// A noun command as an agent types it: no preconditions anywhere.
    fn noun(&self, args: &[&str], actor: &str, exit: i32) -> Value {
        run(
            self.root,
            &[
                &["--actor", actor, "--case", self.id.as_str()][..],
                args,
                &["--json"],
            ]
            .concat(),
            None,
            exit,
        )
    }
}

fn start(root: &Path) -> (String, Value) {
    run(root, &["init", ".", "--no-vault", "--json"], None, 0);
    let config = root.join("investigation.toml");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("import_roots = []", "import_roots = [\".\"]"),
    )
    .unwrap();
    fs::write(root.join("reading.txt"), "Reading 12.5 units\n").unwrap();
    let start = run(
        root,
        &[
            "start",
            "Can the reading be interpreted?",
            "--attach",
            "reading.txt",
            "--command-id",
            "case",
            "--actor",
            ACTOR,
            "--json",
        ],
        None,
        0,
    );
    (
        start["created"][0]["id"].as_str().unwrap().to_owned(),
        start,
    )
}

/// A case with a qualified observation and a candidate conclusion on it.
fn fixture(root: &Path) -> (Case<'_>, Value, Value) {
    let (id, started) = start(root);
    let case = Case { root, id };
    let artifact = started["items"][0]["derivative_id"].as_str().unwrap();
    let selector = json!({"schema_version":"inv.selector.v1","artifact_digest":started["items"][0]["digest"],"selector":{"type":"text_lines","start_line":1,"end_line":1,"encoding":"utf-8","parser_version":"inv.text.utf8.v1"}});
    let observation = case.one("observe", "observation.add", json!({
        "value":{"kind":"text","statement":"The recorded reading is 12.5 units."},
        "basis":{"kind":"source","artifact_ref":{"id":artifact,"revision":1},"selector":selector,
            "text_quote":{"exact":"Reading 12.5 units"}},
        "validity":"unknown","quality":[],"limitations":[],"evidence_kind":"observational","variables_changed":[]
    }));
    let observation = case.one("qualify", "measurement.assess", json!({
        "observation_ref":observation,"channel":null,"validity":"valid",
        "verification":[{"kind":"equivalent","justification":"The setup reproduced a known reference value."}],
        "rationale":"Judged from the recorded setup.","limits":[]
    }));
    let candidate = case.one(
        "claim",
        "conclusion.create",
        json!({
            "statement":"The reading is 12.5 units.","scope":"This recorded reading.",
            "significance":"Check the setup before reuse.","support_refs":[observation],
            "contradiction_refs":[],"caveats":["One reading."]
        }),
    );
    (case, observation, candidate)
}

#[test]
fn request_review_and_validate_pass_as_typed() {
    let dir = tempfile::tempdir().unwrap();
    let (case, observation, candidate) = fixture(dir.path());
    let id = candidate["id"].as_str().unwrap();

    // --print-envelope shows the preconditions the gate requires: the
    // conclusion's dependency closure and the conclusion itself.
    let envelope = case.noun(
        &["conclusion", "request-review", id, "--print-envelope"],
        ACTOR,
        0,
    );
    let preconditions = envelope["preconditions"].as_array().unwrap();
    assert!(preconditions.contains(&candidate), "{envelope:#}");
    assert!(preconditions.contains(&observation), "{envelope:#}");

    let ready = case.noun(&["conclusion", "request-review", id], ACTOR, 0);
    assert_eq!(ready["updated"][0]["revision"], 2, "{ready:#}");
    let ready = json!({"id":id,"revision":2});

    let review = case.review("review", &ready);
    let validated = case.noun(
        &[
            "conclusion",
            "validate",
            id,
            "--review",
            review["id"].as_str().unwrap(),
        ],
        "agent:validator",
        0,
    );
    assert_eq!(validated["updated"][0]["revision"], 3, "{validated:#}");
}

#[test]
fn decision_accept_passes_as_typed() {
    let dir = tempfile::tempdir().unwrap();
    let (case, observation, _) = fixture(dir.path());
    let question = case.one(
        "question",
        "question.create",
        json!({"importance":"normal","wording":"Which setup should be reused?"}),
    );
    let option = case.one("option", "option.create", json!({
        "question_ref":question,"description":"Reuse the bench setup","dependencies":[],"tradeoff_notes":[]
    }));
    let option = case.one(
        "eligible",
        "option.disposition",
        json!({"option_ref":option,"lifecycle":"eligible","reason":"Feasible"}),
    );
    let proposed = case.one("propose", "decision.propose", json!({
        "question_ref":question,"choice":{"kind":"select","option_ref":option},
        "compared_alternatives":[option],"comparison_refs":[],"hard_conditions":[],
        "evidence_refs":[observation],"assumption_refs":[],"tradeoffs":[],"consequences":["Reuse the setup."],
        "reopen_trigger":"A reading disagrees.","expected_outcome":null,"reversal_conditions":[]
    }));
    let review = case.review("decision-review", &proposed);
    let accepted = case.noun(
        &[
            "decision",
            "accept",
            proposed["id"].as_str().unwrap(),
            "--review",
            review["id"].as_str().unwrap(),
        ],
        "agent:decider",
        0,
    );
    assert_eq!(accepted["updated"][0]["revision"], 2, "{accepted:#}");
}

#[test]
fn a_gate_refusal_in_text_names_expected_and_actual() {
    let dir = tempfile::tempdir().unwrap();
    let (case, _, _) = fixture(dir.path());
    // A candidate without caveats is missing a promotion input; the text
    // names which (error.actual), not only the message.
    let bare = case.one(
        "bare",
        "conclusion.create",
        json!({
            "statement":"Bare claim.","scope":"Here.","significance":"None.",
            "support_refs":[],"contradiction_refs":[],"caveats":[]
        }),
    );
    let output = invoke(
        case.root,
        &[
            "--actor",
            ACTOR,
            "--case",
            case.id.as_str(),
            "conclusion",
            "request-review",
            bare["id"].as_str().unwrap(),
        ],
        None,
    );
    assert_eq!(output.status.code(), Some(5), "{output:?}");
    let text = String::from_utf8(output.stdout).unwrap() + &String::from_utf8_lossy(&output.stderr);
    assert!(
        text.contains("Actual:") && text.contains("limitations"),
        "{text}"
    );
}
