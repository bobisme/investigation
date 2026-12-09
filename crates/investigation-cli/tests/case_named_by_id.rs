//! bn-3dnp: a write without `--case` that names a record ID held by exactly
//! one case is refused with that case named and the repaired argv. The case
//! is never selected for the caller. An unknown ID keeps the list of cases.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const WORKER: &str = "agent:worker";
const LEAD: &str = "agent:lead";

const NOTE: &str = "\
Option A, plain CSV, is readable without vendor software.
Option B, Lattice 2, is readable without vendor software and fits in 3 TB.
Option C, the vendor format, needs the vendor reader to open.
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

fn inv(cwd: &Path, actor: &str, words: &[&str]) -> (i32, String) {
    let all = [&["--workspace", "casework", "--actor", actor], words].concat();
    let (code, stdout, stderr) = run(cwd, &all, None);
    (code, format!("{stdout}{stderr}"))
}

fn json(cwd: &Path, actor: &str, words: &[&str], stdin: Option<&str>) -> Value {
    let all = [
        &[
            "--workspace",
            "casework",
            "--actor",
            actor,
            "--format",
            "json",
        ],
        words,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &all, stdin);
    assert_eq!(code, 0, "{all:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

/// A case in which the worker proposes the choice of option B. Returns the
/// decision's ID.
fn proposed(cwd: &Path) -> String {
    proposed_with(cwd, " --hard-condition @k1='Read once from the note'")
}

/// As [`proposed`], with the proposal's extra flags.
fn proposed_with(cwd: &Path, flags: &str) -> String {
    proposed_as(cwd, flags, WORKER)
}

/// As [`proposed_with`], recorded by `worker`.
fn proposed_as(cwd: &Path, flags: &str, worker: &str) -> String {
    std::fs::write(cwd.join("note.txt"), NOTE).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "Which archive format should we use?",
            "--attach",
            "./note.txt",
            "--actor",
            worker,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let source = json(cwd, worker, &["source", "list"], None)["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let receipt = json(
        cwd,
        worker,
        &["batch", "-"],
        Some(&format!(
            "\
o1: observation add 'A is readable without vendor software' --source {source} --lines 1
o2: observation add 'B is readable without vendor software and fits' --source {source} --lines 2
o3: observation add 'C needs the vendor reader' --source {source} --lines 3
k1: option criterion 'No vendor software' --kind hard --threshold 'Readable without vendor software'
p1: option add 'Option A, plain CSV'
p2: option add 'Option B, Lattice 2'
p3: option add 'Option C, vendor format'
option compare @p1 --criterion @k1 --outcome meets --reason 'Plain text' --evidence @o1
option compare @p2 --criterion @k1 --outcome meets --reason 'Open spec' --evidence @o2
option compare @p3 --criterion @k1 --outcome fails --reason 'Vendor reader' --evidence @o3
option dispose @p3 --lifecycle ruled_out --criterion @k1 --reason 'Needs the vendor reader'
option dispose @p1 --lifecycle eligible --reason 'Meets the hard criterion but is larger'
d: decision propose @p2 --consequence 'Archive in Lattice 2' --reopen-trigger 'B fails a read test' --alternative @p1 --alternative @p3{flags}
"
        )),
    );
    receipt["items"]["d"].as_str().unwrap().to_owned()
}

fn second_case(cwd: &Path) {
    json(cwd, LEAD, &["case", "new", "Another question"], None);
}

#[test]
fn a_write_naming_an_id_one_case_holds_names_that_case_and_the_repair_runs() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    second_case(cwd);
    let case = json(cwd, LEAD, &["case", "list"], None)["cases"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    let all = [
        "--workspace",
        "casework",
        "--actor",
        LEAD,
        "--format",
        "json",
        "decision",
        "accept",
        &decision,
    ];
    let (code, stdout, _) = run(cwd, &all, None);
    assert_ne!(code, 0);
    let refused: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(refused["error"]["code"], "CASE_REQUIRED");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.starts_with(&format!("{decision} is in {case}.")),
        "{message}"
    );
    assert!(!message.contains("The workspace has"), "{message}");
    let argv: Vec<String> = refused["error"]["repair"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap().to_owned())
        .collect();
    assert!(
        argv.windows(2)
            .any(|pair| pair == ["--case", case.as_str()]),
        "{argv:?}"
    );
    // The refusal wrote nothing: the decision is not accepted yet.
    let (_, shown) = inv(cwd, LEAD, &["--case", &case, "show", &decision]);
    assert!(!shown.contains(&format!("{decision}  accepted")), "{shown}");

    // The repair runs.
    let words: Vec<&str> = argv[1..].iter().map(String::as_str).collect();
    let (code, stdout, stderr) = run(cwd, &words, None);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let (_, shown) = inv(cwd, LEAD, &["--case", &case, "show", &decision]);
    assert!(shown.contains(&format!("{decision}  accepted")), "{shown}");
}

#[test]
fn a_batch_without_case_naming_an_id_one_case_holds_names_that_case() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let decision = proposed(cwd);
    second_case(cwd);
    let case = json(cwd, LEAD, &["case", "list"], None)["cases"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let line = format!("decision accept {decision}\n");
    let all = [
        "--workspace",
        "casework",
        "--actor",
        LEAD,
        "--format",
        "json",
        "batch",
        "-",
    ];
    let (code, stdout, _) = run(cwd, &all, Some(&line));
    assert_ne!(code, 0);
    let refused: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(refused["error"]["code"], "CASE_REQUIRED");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.starts_with(&format!("{decision} is in {case}.")),
        "{message}"
    );
}

#[test]
fn an_unknown_id_keeps_the_list_of_cases() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    proposed(cwd);
    second_case(cwd);
    let all = [
        "--workspace",
        "casework",
        "--actor",
        LEAD,
        "--format",
        "json",
        "decision",
        "accept",
        "dec-zzzz",
    ];
    let (code, stdout, _) = run(cwd, &all, None);
    assert_ne!(code, 0);
    let refused: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(refused["error"]["code"], "CASE_REQUIRED");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.starts_with("Select a case with --case ID. The workspace has 2 cases: "),
        "{message}"
    );
}
