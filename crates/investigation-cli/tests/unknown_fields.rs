//! bn-317n (ADR 0014 addendum): a record whose body holds a field this
//! program does not know, as a newer program would write it, is read as
//! before, but no new revision of it is written. Before this change an
//! older program's `conclusion amend` rebuilt the conclusion from the fields
//! it knew and silently dropped the newer one (`kept_open`, which decides
//! whether a rival is addressed).
//!
//! The newer field is simulated: the event that created the conclusion is
//! re-encoded with one more body field, exactly as this program encodes an
//! event, so the journal verifies as before.

use std::{
    fs,
    os::unix::fs::PermissionsExt,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use investigation_store::journal::Event;
use serde_json::{Value, json};

const ACTOR: &str = "agent:investigator";
/// Sorts first among a conclusion's body keys, as an encoded body's keys
/// are sorted.
const NEWER_FIELD: &str = "a_field_from_a_newer_program";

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
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// `args` in the case workspace, as JSON; asserts the exit code.
fn json_of(cwd: &Path, args: &[&str], stdin: Option<&str>, exit: i32) -> Value {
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
    let (code, stdout, stderr) = run(cwd, &args, stdin);
    assert_eq!(code, exit, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}\n{stderr}"))
}

/// Every event file of the workspace, sorted by path.
fn event_files(root: &Path) -> Vec<PathBuf> {
    let mut found = Vec::new();
    let mut stack = vec![root.to_path_buf()];
    while let Some(dir) = stack.pop() {
        for entry in fs::read_dir(&dir).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                stack.push(path);
            } else if path.parent().and_then(Path::file_name) == Some("events".as_ref()) {
                found.push(path);
            }
        }
    }
    found.sort();
    found
}

/// The body of the latest revision of `id` in the journal.
fn latest_body(cwd: &Path, id: &str) -> Value {
    let mut latest = None;
    for path in event_files(&cwd.join("casework")) {
        let event: Event = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
        for record in event.accepted.records {
            if record.header.id.to_string() == id {
                latest = Some(record.body);
            }
        }
    }
    latest.expect("the journal holds the record")
}

/// A case with one observation and a conclusion on it; the conclusion's ID.
fn case_with_conclusion(cwd: &Path) -> String {
    fs::write(cwd.join("pool.log"), "12:00:31 pool: wait timeout\n").unwrap();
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
    let sources = json_of(cwd, &["source", "list"], None, 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    let receipt = json_of(
        cwd,
        &["batch", "-"],
        Some(&format!(
            "o1: observation add 'The pool timed out' --source {source} --lines 1\n\
             c1: conclusion add 'The pool timed out' --support @o1 --scope 'This log'\n"
        )),
        0,
    );
    receipt["items"]["c1"].as_str().unwrap().to_owned()
}

/// Re-encode the event that wrote `id` with `field` added to its body, as a
/// newer program would have written it, and drop the disposable caches.
fn add_newer_field(cwd: &Path, id: &str, field: &str, value: Value) {
    let workspace = cwd.join("casework");
    let path = event_files(&workspace)
        .into_iter()
        .rev()
        .find(|path| fs::read_to_string(path).unwrap().contains(id))
        .expect("an event writes the record");
    let mut event: Event = serde_json::from_slice(&fs::read(&path).unwrap()).unwrap();
    let record = event
        .accepted
        .records
        .iter_mut()
        .rev()
        .find(|record| record.header.id.to_string() == id)
        .unwrap();
    record.body[field] = value;
    // Event files are written read-only; restore the mode after the edit.
    let permissions = fs::metadata(&path).unwrap().permissions();
    let mut writable = permissions.clone();
    writable.set_mode(0o644);
    fs::set_permissions(&path, writable).unwrap();
    fs::write(&path, event.to_bytes().unwrap()).unwrap();
    fs::set_permissions(&path, permissions).unwrap();
    let cache = workspace.join("cache");
    let _ = fs::remove_dir_all(cache.join("journal-heads"));
    let _ = fs::remove_file(cache.join("index.sqlite"));
}

#[test]
fn an_amend_of_a_record_with_a_field_this_program_does_not_know_is_refused_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = case_with_conclusion(cwd);
    add_newer_field(
        cwd,
        &conclusion,
        NEWER_FIELD,
        json!([{"note": "what a newer program recorded"}]),
    );

    // The journal still verifies and the record still reads, field included.
    json_of(cwd, &["workspace", "check"], None, 0);
    json_of(cwd, &["show", &conclusion], None, 0);
    let stored = latest_body(cwd, &conclusion);
    assert!(stored.get(NEWER_FIELD).is_some(), "{stored}");

    let events = event_files(&cwd.join("casework"));
    let before: Vec<Vec<u8>> = events.iter().map(|path| fs::read(path).unwrap()).collect();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "Every log",
            "--reason",
            "Wider scope",
        ],
        None,
    );
    assert_ne!(code, 0, "the amend was accepted:\n{stdout}\n{stderr}");
    let refusal: Value =
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}\n{stderr}"));
    assert_eq!(refusal["error"]["code"], "GATE_FAILED", "{refusal}");
    assert_eq!(
        refusal["error"]["expected"]["reason"], "RECORD_FIELDS_UNKNOWN",
        "{refusal}"
    );
    assert_eq!(
        refusal["error"]["actual"]["unknown_fields"],
        json!([NEWER_FIELD]),
        "{refusal}"
    );
    let message = refusal["error"]["message"].as_str().unwrap();
    assert!(message.contains(&conclusion), "{message}");
    assert!(message.contains("nothing was changed"), "{message}");
    assert!(message.contains("newer"), "{message}");

    // Nothing was written: the same event files, byte for byte.
    assert_eq!(event_files(&cwd.join("casework")), events);
    let after: Vec<Vec<u8>> = events.iter().map(|path| fs::read(path).unwrap()).collect();
    assert!(before == after, "an event changed");
    json_of(cwd, &["show", &conclusion], None, 0);
    let stored = latest_body(cwd, &conclusion);
    assert!(stored.get(NEWER_FIELD).is_some(), "{stored}");
}

#[test]
fn an_amend_of_a_record_whose_fields_this_program_knows_goes_on() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let conclusion = case_with_conclusion(cwd);
    json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "Every log",
            "--reason",
            "Wider scope",
        ],
        None,
        0,
    );
}
