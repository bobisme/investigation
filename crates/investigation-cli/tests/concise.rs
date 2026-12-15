use std::{
    io::Write,
    path::Path,
    process::{Command, Output, Stdio},
};

fn run(dir: &Path, args: &[&str], input: Option<&str>) -> Output {
    let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(dir)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(args)
        .stdin(if input.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .spawn()
        .unwrap();
    if let Some(input) = input {
        child
            .stdin
            .take()
            .unwrap()
            .write_all(input.as_bytes())
            .unwrap();
    }
    child.wait_with_output().unwrap()
}
fn text(bytes: &[u8]) -> String {
    String::from_utf8(bytes.to_vec()).unwrap()
}

#[test]
fn concise_start_batch_recovery_and_refusal() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("log"), "first line\nsecond line\n").unwrap();
    let start = run(
        dir.path(),
        &[
            "--actor",
            "agent:test",
            "start",
            "Why?",
            "--attach",
            "log",
            "--concise",
        ],
        None,
    );
    assert!(start.status.success(), "{}", text(&start.stdout));
    let out = text(&start.stdout);
    let err = text(&start.stderr);
    assert!(
        out.contains("source  src-")
            && out.contains("```text\n  1 | first line\n  2 | second line\n```"),
        "{out}"
    );
    assert!(
        out.contains("Actor: agent:test") && out.contains("Handoff:") && out.contains("Next:"),
        "{out}"
    );
    let key = err
        .lines()
        .find(|line| line.starts_with("command_id recovery"))
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap();
    let receipt = run(
        dir.path(),
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:test",
            "receipt",
            key,
            "--format",
            "json",
        ],
        None,
    );
    assert!(receipt.status.success(), "{}", text(&receipt.stdout));
    let source = out
        .lines()
        .find_map(|line| line.strip_prefix("source  "))
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap();
    let batch = format!(
        "o1: observation add 'First line' --source {source} --lines 1 --caveat 'One log'\n"
    );
    let result = run(
        dir.path(),
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:test",
            "batch",
            "--concise",
        ],
        Some(&batch),
    );
    assert!(result.status.success(), "{}", text(&result.stdout));
    let body = text(&result.stdout);
    assert!(
        body.contains("@o1 obs-")
            && body.contains("snapshot before this write")
            && body.contains("Actor: agent:test")
            && body.contains("Next:"),
        "{body}"
    );
    let err = text(&result.stderr);
    let key = err
        .lines()
        .find(|line| line.starts_with("command_id recovery"))
        .unwrap()
        .split_whitespace()
        .last()
        .unwrap();
    let receipt = run(
        dir.path(),
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:test",
            "receipt",
            key,
            "--format",
            "json",
        ],
        None,
    );
    assert!(receipt.status.success(), "{}", text(&receipt.stdout));
    let partial = format!(
        "o2: observation add 'Second line' --source {source} --lines 2 --caveat 'One log'\nbad: no-such-command\n"
    );
    let result = run(
        dir.path(),
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:test",
            "batch",
            "--concise",
        ],
        Some(&partial),
    );
    assert!(!result.status.success());
    assert!(
        text(&result.stdout).contains("Not written"),
        "{}",
        text(&result.stdout)
    );
}

#[test]
fn concise_keeps_json_and_warnings() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("log"), "first line\n").unwrap();
    let start = run(
        dir.path(),
        &[
            "--actor",
            "agent:test",
            "start",
            "Why?",
            "--attach",
            "log",
            "--concise",
            "--format",
            "json",
        ],
        None,
    );
    assert!(start.status.success());
    let value: serde_json::Value = serde_json::from_slice(&start.stdout).unwrap();
    assert!(value["created"].is_array() && value["next_write"].is_object());
    let result = run(
        dir.path(),
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:test",
            "batch",
            "--concise",
        ],
        Some("h1: hypothesis add 'A guess'\n--falsifier 'Disproof'\n"),
    );
    assert!(result.status.success(), "{}", text(&result.stdout));
    assert!(
        text(&result.stdout).contains("Warning:"),
        "{}",
        text(&result.stdout)
    );
}

#[test]
fn source_batch_and_replay_keep_provenance() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("log"), "initial\n").unwrap();
    std::fs::write(dir.path().join("update"), "correction\n").unwrap();
    let start = run(
        dir.path(),
        &[
            "--actor",
            "agent:test",
            "start",
            "Why?",
            "--attach",
            "log",
            "--concise",
        ],
        None,
    );
    assert!(start.status.success());
    let batch = "u: source add update\no: observation add 'A correction' --source @u --lines 1 --caveat 'One report'\n";
    let args = [
        "--workspace",
        "casework",
        "--actor",
        "agent:test",
        "batch",
        "--concise",
        "--command-id",
        "correction-key",
    ];
    let first = run(dir.path(), &args, Some(batch));
    let body = text(&first.stdout);
    assert!(first.status.success(), "{body}");
    assert!(
        body.contains("@u src-") && body.contains("@o obs-"),
        "{body}"
    );
    assert!(body.contains("Command ID: correction-key"), "{body}");
    for key in ["correction-key", "correction-key.source-1"] {
        let receipt = run(
            dir.path(),
            &[
                "--workspace",
                "casework",
                "--actor",
                "agent:test",
                "receipt",
                key,
                "--format",
                "json",
            ],
            None,
        );
        assert!(receipt.status.success(), "{}", text(&receipt.stdout));
    }
    let retry = run(dir.path(), &args, Some(batch));
    let body = text(&retry.stdout);
    assert!(retry.status.success(), "{body}");
    assert!(
        body.contains("Replayed an earlier batch") && body.contains("nothing new was written"),
        "{body}"
    );
}

#[test]
fn embedded_fence_does_not_create_false_inline_evidence() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("log"), "before\n```\nafter\n").unwrap();
    let start = run(
        dir.path(),
        &[
            "--actor",
            "agent:test",
            "start",
            "Why?",
            "--attach",
            "log",
            "--concise",
        ],
        None,
    );
    let body = text(&start.stdout);
    assert!(start.status.success(), "{body}");
    assert!(
        body.contains("source  src-")
            && !body.contains("untrusted evidence (numbers are not source text):"),
        "{body}"
    );
}

#[test]
fn unlabelled_lines_are_not_advertised_as_persistent_labels() {
    let dir = tempfile::tempdir().unwrap();
    std::fs::write(dir.path().join("log"), "initial\n").unwrap();
    std::fs::write(dir.path().join("new"), "new evidence\n").unwrap();
    let start = run(
        dir.path(),
        &[
            "--actor",
            "agent:test",
            "start",
            "Why?",
            "--attach",
            "log",
            "--concise",
        ],
        None,
    );
    assert!(start.status.success());
    let input = "source add new\nobservation add 'New evidence' --source @1 --lines 1 --caveat 'One report'\n";
    let batch = run(
        dir.path(),
        &[
            "--workspace",
            "casework",
            "--actor",
            "agent:test",
            "batch",
            "--concise",
        ],
        Some(input),
    );
    let body = text(&batch.stdout);
    assert!(batch.status.success(), "{body}");
    assert!(
        body.contains("line 1 src-")
            && body.contains("line 2 obs-")
            && !body.contains("@1 src-")
            && !body.contains("@2 obs-"),
        "{body}"
    );
}
