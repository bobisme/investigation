//! A record ID held by another case of the workspace is refused by naming
//! that case and the repair (bn-z9cw).

use std::{path::Path, process::Command};

use serde_json::Value;

const ACTOR: &str = "agent:cross-case-test";

fn run(cwd: &Path, args: &[&str]) -> (i32, Value) {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(["--format", "json"])
        .args(args)
        .output()
        .unwrap();
    let body = String::from_utf8(output.stdout).unwrap();
    // A write prints a command_id line before its JSON.
    let json = body.lines().find(|line| line.starts_with('{')).unwrap();
    (
        output.status.code().unwrap(),
        serde_json::from_str(json).unwrap(),
    )
}

fn start(cwd: &Path, question: &str, file: &str) -> (String, String) {
    let (code, started) = run(
        cwd,
        &["start", question, "--attach", file, "--actor", ACTOR],
    );
    assert_eq!(code, 0, "{started}");
    let created = started["created"].as_array().unwrap();
    let find = |prefix: &str| {
        created
            .iter()
            .find_map(|c| c["id"].as_str().filter(|id| id.starts_with(prefix)))
            .unwrap()
            .to_owned()
    };
    (find("case-"), find("src-"))
}

#[test]
fn a_source_of_another_case_names_that_case_and_the_repair() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    std::fs::write(cwd.join("a.txt"), "alpha text\n").unwrap();
    std::fs::write(cwd.join("b.txt"), "beta text\n").unwrap();
    let (code, _) = run(
        cwd,
        &["init", "./casework", "--import-root", ".", "--actor", ACTOR],
    );
    assert_eq!(code, 0);
    let (one, source_one) = start(cwd, "Question one", "a.txt");
    let (two, _) = start(cwd, "Question two", "b.txt");

    let (code, refused) = run(
        cwd,
        &[
            "--workspace",
            "./casework",
            "--case",
            &two,
            "observation",
            "add",
            "alpha",
            "--source",
            &source_one,
            "--actor",
            ACTOR,
        ],
    );
    assert_eq!(code, 3, "{refused}");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(message.contains(&one), "{message}");
    assert!(message.contains("source add FILE"), "{message}");
    assert!(message.contains(&format!("--case {one}")), "{message}");
    assert!(
        !message.contains("No Source or Artifact matches"),
        "{message}"
    );
    assert_eq!(refused["error"]["code"], "UNKNOWN_REFERENCE");

    // An ID no case holds keeps the generic refusal.
    let (code, refused) = run(
        cwd,
        &[
            "--workspace",
            "./casework",
            "--case",
            &two,
            "observation",
            "add",
            "alpha",
            "--source",
            "src-zzzzzz",
            "--actor",
            ACTOR,
        ],
    );
    assert_eq!(code, 3, "{refused}");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("No Source or Artifact matches"),
        "{message}"
    );
}
