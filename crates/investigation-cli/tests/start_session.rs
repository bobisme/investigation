//! `start` stamps the declared session on the transaction that creates the
//! case and its source, as every later write does (bn-2ssw).

use std::{fs, path::Path, process::Command};

use serde_json::Value;

fn start(cwd: &Path, session_env: Option<&str>, session_flag: Option<&str>) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_investigation"));
    command
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(["start", "Why?", "--attach", "a.txt", "--actor", "agent:x"]);
    if let Some(session) = session_flag {
        command.args(["--session", session]);
    }
    if let Some(session) = session_env {
        command.env("INVESTIGATION_SESSION", session);
    }
    let output = command.output().unwrap();
    assert_eq!(
        output.status.code(),
        Some(0),
        "{}",
        String::from_utf8_lossy(&output.stderr)
    );
}

/// The `session_reads` stamp of the one event `start` committed, which holds
/// both the case.create and the source records.
fn stamp(cwd: &Path) -> (Value, Vec<String>) {
    let cases = cwd.join("casework/state/cases");
    let case = fs::read_dir(&cases)
        .unwrap()
        .next()
        .unwrap()
        .unwrap()
        .path();
    let events: Vec<_> = fs::read_dir(case.join("events")).unwrap().collect();
    assert_eq!(events.len(), 1);
    let event: Value =
        serde_json::from_slice(&fs::read(events[0].as_ref().unwrap().path()).unwrap()).unwrap();
    let kinds = event["accepted_operations"]["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["header"]["id"].as_str().unwrap().to_owned())
        .collect();
    (event["session_reads"].clone(), kinds)
}

#[test]
fn start_records_the_declared_session_from_the_environment() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
    start(dir.path(), Some("inv-s1"), None);
    let (reads, ids) = stamp(dir.path());
    assert_eq!(reads["session"], "inv-s1", "{reads}");
    assert!(ids.iter().any(|id| id.starts_with("case-")), "{ids:?}");
    assert!(ids.iter().any(|id| id.starts_with("src-")), "{ids:?}");
}

#[test]
fn start_records_the_session_flag() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
    start(dir.path(), None, Some("flag-s2"));
    assert_eq!(stamp(dir.path()).0["session"], "flag-s2");
}

#[test]
fn start_without_a_session_records_none() {
    let dir = tempfile::tempdir().unwrap();
    fs::write(dir.path().join("a.txt"), "hello\n").unwrap();
    start(dir.path(), None, None);
    assert!(stamp(dir.path()).0.is_null());
}
