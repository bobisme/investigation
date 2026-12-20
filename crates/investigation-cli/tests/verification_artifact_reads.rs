//! bn-1yz1: a review packet lists the Artifacts that a cited measurement's
//! verification links to, binary ones included, each with a read command that
//! works; and the `--whole` refusal of a large binary Artifact suggests a
//! byte-range read, never a line read.

use std::{
    fs,
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:verification-reads";

fn run_raw(cwd: &Path, args: &[&str], stdin: Option<&Value>) -> (i32, Value, String) {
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
    let output = process.wait_with_output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let value = serde_json::from_str(&stdout).unwrap_or(Value::Null);
    (output.status.code().unwrap(), value, stdout)
}

fn run(cwd: &Path, args: &[&str], stdin: Option<&Value>) -> Value {
    let (code, value, stdout) = run_raw(cwd, args, stdin);
    assert_eq!(code, 0, "{args:?}: {stdout}");
    value
}

/// Run a printed argv (`investigation …`) as printed, in `cwd`.
fn run_printed(cwd: &Path, argv: &Value) -> (i32, Value, String) {
    let argv: Vec<&str> = argv
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part.as_str().unwrap())
        .collect();
    assert_eq!(argv[0], "investigation");
    run_raw(cwd, &argv[1..], None)
}

struct Fixture {
    root: std::path::PathBuf,
    case: String,
    text_source: Value,
    binary: String,
}

fn fixture(root: &Path, binary_size: usize) -> Fixture {
    run(root, &["init", ".", "--no-vault", "--json"], None);
    let config = root.join("investigation.toml");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("import_roots = []", "import_roots = [\".\"]"),
    )
    .unwrap();
    fs::write(root.join("gauge.txt"), "Gauge 12.5 units\n").unwrap();
    // Bytes that are not UTF-8: no text derivative.
    let bytes: Vec<u8> = (0..binary_size).map(|n| 0x80 | (n % 97) as u8).collect();
    fs::write(root.join("trace.bin"), bytes).unwrap();
    let started = run(
        root,
        &[
            "start",
            "Did the gauge drift?",
            "--attach",
            "gauge.txt",
            "--command-id",
            "start",
            "--actor",
            ACTOR,
            "--json",
        ],
        None,
    );
    let case = started["created"][0]["id"].as_str().unwrap().to_owned();
    let added = run(
        root,
        &[
            "--case",
            &case,
            "--actor",
            ACTOR,
            "source",
            "add",
            "trace.bin",
            "--json",
        ],
        None,
    );
    assert_eq!(added["items"][0]["text_status"], "invalid_utf8", "{added}");
    Fixture {
        root: root.to_owned(),
        case,
        text_source: started["items"][0].clone(),
        binary: added["items"][0]["artifact_id"]
            .as_str()
            .unwrap()
            .to_owned(),
    }
}

impl Fixture {
    fn submit(&self, key: &str, op: &str, payload: Value) -> Value {
        let command = json!({
            "schema_version":"inv.command.v1","command_id":key,"case_id":self.case,
            "actor":ACTOR,"preconditions":[],"operations":[{"op":op,"payload":payload}]
        });
        let receipt = run(
            &self.root,
            &["record", "--input", "-", "--json"],
            Some(&command),
        );
        let change = receipt["created"]
            .get(0)
            .or_else(|| receipt["updated"].get(0))
            .unwrap();
        json!({"id":change["id"],"revision":change["revision"]})
    }

    /// A conclusion that rests on a measurement whose instrument check is
    /// the binary Artifact.
    fn conclusion(&self) -> String {
        let selector = json!({"schema_version":"inv.selector.v1",
            "artifact_digest":self.text_source["digest"],
            "selector":{"type":"text_lines","start_line":1,"end_line":1,
                "encoding":"utf-8","parser_version":"inv.text.utf8.v1"}});
        let observation = self.submit("observe", "observation.add", json!({
            "value":{"kind":"text","statement":"The gauge log reads 12.5 units."},
            "basis":{"kind":"source","artifact_ref":{"id":self.text_source["derivative_id"],"revision":1},
                "selector":selector,"text_quote":{"exact":"Gauge 12.5 units"}},
            "validity":"unknown","quality":[],"limitations":[],
            "evidence_kind":"observational","variables_changed":[]
        }));
        let observation = self.submit(
            "assess",
            "measurement.assess",
            json!({
                "observation_ref":observation,"channel":null,"validity":"valid",
                "verification":[{"kind":"instrument_check",
                    "evidence_ref":{"id":self.binary,"revision":1},
                    "rationale":"The raw instrument trace shows the gauge was running."}],
                "rationale":"Judged from the raw trace.","limits":[]
            }),
        );
        let conclusion = self.submit("claim", "conclusion.create", json!({
            "statement":"The gauge drifted by 12.5 units.","scope":"The overnight log.",
            "significance":"Recalibrate.","support_refs":[observation],"contradiction_refs":[],
            "caveats":["One log."],
            "confidence":{"level":"low","rationale":"One log.","limitations":["One instrument."],
                "what_would_change_it":"A second gauge.","downgrade_reasons":null}
        }));
        conclusion["id"].as_str().unwrap().to_owned()
    }
}

#[test]
fn the_review_packet_lists_a_binary_verification_artifact_with_a_working_read() {
    let dir = tempfile::tempdir().unwrap();
    let f = fixture(dir.path(), 50_000);
    let conclusion = f.conclusion();
    let packet = run(
        dir.path(),
        &["--case", &f.case, "review", "packet", &conclusion, "--json"],
        None,
    );
    let listed = packet["verification_artifacts"].as_array().unwrap();
    assert_eq!(listed.len(), 1, "{packet:#}");
    let item = &listed[0];
    assert_eq!(item["ref"]["id"], f.binary.as_str());
    assert_eq!(item["verification_kind"], "instrument_check");
    assert_eq!(item["read"]["kind"], "binary_byte_range");
    let argv = item["read"]["argv"].as_array().unwrap();
    assert!(argv.iter().any(|part| part == "--bytes"), "{argv:?}");
    assert!(!argv.iter().any(|part| part == "--lines"), "{argv:?}");
    // The printed read runs and returns digest-bound bytes.
    let (code, read, stdout) = run_printed(dir.path(), &item["read"]["argv"]);
    assert_eq!(code, 0, "{stdout}");
    assert_eq!(read["selector"]["selector"]["type"], "byte_range");
    assert_eq!(read["excerpt"]["availability"], "binary");
    assert_eq!(
        read["selector"]["artifact_digest"],
        item["fields"]["digest"]
    );
    assert_eq!(read["artifact"], item["ref"]);
    assert_eq!(read["excerpt"]["start"], 0);
    assert_eq!(read["excerpt"]["end"], 32768);
    let mut wrong = item["read"]["argv"].clone();
    let argv = wrong.as_array_mut().unwrap();
    let digest_arg = argv
        .iter()
        .position(|arg| arg == "--expect-digest")
        .unwrap()
        + 1;
    argv[digest_arg] = json!(format!("sha256:{}", "0".repeat(64)));
    assert_ne!(run_printed(dir.path(), &wrong).0, 0);
    let mut wrong = item["read"]["argv"].clone();
    let argv = wrong.as_array_mut().unwrap();
    let revision_arg = argv
        .iter()
        .position(|arg| arg == "--expect-revision")
        .unwrap()
        + 1;
    argv[revision_arg] = json!("2");
    assert_ne!(run_printed(dir.path(), &wrong).0, 0);

    // The text form names the artifact and the command.
    let text = run_raw(
        dir.path(),
        &[
            "--case",
            &f.case,
            "review",
            "packet",
            &conclusion,
            "--format",
            "text",
        ],
        None,
    )
    .2;
    assert!(text.contains("Verification artifacts: 1"), "{text}");
    assert!(text.contains(&f.binary), "{text}");
    assert!(text.contains("--bytes 0:32768"), "{text}");
}

#[test]
fn verification_artifact_reads_fail_closed_when_missing_corrupt_or_restricted() {
    let dir = tempfile::tempdir().unwrap();
    let f = fixture(dir.path(), 700);
    let conclusion = f.conclusion();
    let get = |kind| {
        run(
            dir.path(),
            &[
                "--case",
                &f.case,
                kind,
                if kind == "review" {
                    "packet"
                } else {
                    "evidence"
                },
                &conclusion,
                "--json",
            ],
            None,
        )
    };
    let review = get("review");
    let item = &review["verification_artifacts"][0];
    let digest = item["fields"]["digest"].as_str().unwrap();
    let hex = digest.strip_prefix("sha256:").unwrap();
    let blob = dir
        .path()
        .join(format!("state/blobs/sha256/{}/{hex}", &hex[..2]));
    let bytes = fs::read(&blob).unwrap();
    let mut corrupted = bytes.clone();
    corrupted[699] ^= 1;
    fs::remove_file(&blob).unwrap();
    fs::write(&blob, corrupted).unwrap();
    for _ in 0..2 {
        let review = get("review");
        assert_eq!(
            review["verification_artifacts"][0]["archive"]["bytes_state"],
            "unavailable"
        );
        assert!(review["verification_artifacts"][0]["read"].is_null());
        let report = get("report");
        let archive = &report["records"][&f.binary][0];
        assert_eq!(archive["source"]["digest"], digest);
        assert_eq!(archive["linked_artifact"]["bytes_state"], "unavailable");
        assert!(archive["source"]["read_argv"].is_null());
        if blob.exists() {
            fs::remove_file(&blob).unwrap();
        }
    }
    fs::write(&blob, bytes).unwrap();
    let source = &item["fields"]["source"];
    f.submit(
        "raise-source",
        "classification.raise",
        json!({
            "subject_ref": source, "level": "restricted", "reason": "Private raw trace."
        }),
    );
    for kind in ["review", "report"] {
        let shown = get(kind).to_string();
        assert!(!shown.contains(&f.binary), "{shown}");
        assert!(!shown.contains(digest), "{shown}");
    }
}

#[test]
fn a_binary_whole_refusal_suggests_a_byte_range_that_runs() {
    let dir = tempfile::tempdir().unwrap();
    let f = fixture(dir.path(), 50_000);
    let (code, refusal, stdout) = run_raw(
        dir.path(),
        &[
            "--case", &f.case, "source", "read", &f.binary, "--whole", "--json",
        ],
        None,
    );
    assert_eq!(code, 2, "{stdout}");
    let message = refusal["error"]["message"].as_str().unwrap();
    assert!(message.contains("--bytes"), "{message}");
    assert!(!message.contains("--lines"), "{message}");
    let argv = &refusal["error"]["repair"]["argv"];
    assert!(
        !argv
            .as_array()
            .unwrap()
            .iter()
            .any(|part| part == "--lines"),
        "{argv}"
    );
    let (code, read, stdout) = run_printed(dir.path(), argv);
    assert_eq!(code, 0, "{stdout}");
    assert_eq!(read["excerpt"]["end"], 32768);
    // The rest reads as the message says.
    let (code, _, stdout) = run_raw(
        dir.path(),
        &[
            "--case",
            &f.case,
            "source",
            "read",
            &f.binary,
            "--bytes",
            "32768:50000",
            "--json",
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}");
}
