//! bn-c6qc: an Observation whose text states a number that its quoted lines
//! do not hold gets a receipt warning, never a refusal. The warning is in the
//! JSON receipt's `warnings` and in the text, for `observation add` and for a
//! `batch` line alike.

use std::{
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

const LOG: &str = "\
bench before 147.4 us [146.8, 165.5] n=7
bench size 4096 bytes, begin_ns=7000403
after 98.25 us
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

fn workspace_args<'a>(format: &'a str, rest: &[&'a str]) -> Vec<&'a str> {
    let mut args = vec![
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "--format",
        format,
    ];
    args.extend_from_slice(rest);
    args
}

/// A case with one Source of three lines; the Source's ID.
fn setup(cwd: &Path) -> String {
    std::fs::write(cwd.join("run.log"), LOG).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "Why was latency high?",
            "--attach",
            "./run.log",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let (code, stdout, stderr) = run(cwd, &workspace_args("json", &["source", "list"]), None);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let sources: Value = serde_json::from_str(&stdout).unwrap();
    sources["sources"][0]["id"].as_str().unwrap().to_owned()
}

/// `observation add TEXT --source SRC --lines LINES` as a command: exit code,
/// the JSON receipt's warnings, and the text output.
fn add(cwd: &Path, src: &str, text: &str, lines: &str) -> (Vec<String>, String) {
    let rest = [
        "observation",
        "add",
        text,
        "--source",
        src,
        "--lines",
        lines,
    ];
    let (code, stdout, stderr) = run(cwd, &workspace_args("json", &rest), None);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let receipt: Value = serde_json::from_str(&stdout).unwrap();
    let warnings = warnings_of(&receipt);
    let (_, plain, _) = run(cwd, &workspace_args("text", &rest), None);
    (warnings, plain)
}

fn warnings_of(receipt: &Value) -> Vec<String> {
    receipt["warnings"]
        .as_array()
        .map(|list| {
            list.iter()
                .filter_map(|w| w.as_str().map(str::to_owned))
                .filter(|w| w.contains("quoted lines"))
                .collect()
        })
        .unwrap_or_default()
}

#[test]
fn a_drifted_number_warns_and_the_write_commits() {
    let dir = tempfile::tempdir().unwrap();
    let src = setup(dir.path());
    let (warnings, _) = add(dir.path(), &src, "Before the change it took 144.7 us.", "1");
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(warnings[0].contains("144.7"), "{warnings:?}");
    assert!(warnings[0].contains("line 1"), "{warnings:?}");
    assert!(warnings[0].contains("--lines"), "{warnings:?}");
    // The same warning in the text receipt.
    let (_, plain) = add(dir.path(), &src, "Before the change it took 144.7 us.", "1");
    assert!(
        plain.contains("144.7") && plain.contains("quoted lines"),
        "{plain}"
    );
}

#[test]
fn rounded_separated_converted_and_computed_numbers_do_not_warn() {
    let dir = tempfile::tempdir().unwrap();
    let src = setup(dir.path());
    for (text, lines) in [
        ("It took 147.4 us before.", "1"),
        ("It took 147 us before, n=7.", "1"),
        ("The size was 4,096 bytes.", "2"),
        ("Startup took 7.00 ms.", "2"),
        (
            "It fell by 33.4 percent and was 1.50x faster, 2 of 3.",
            "1-3",
        ),
    ] {
        let (warnings, _) = add(dir.path(), &src, text, lines);
        assert!(warnings.is_empty(), "{text}: {warnings:?}");
    }
}

#[test]
fn a_drifted_number_warns_on_a_batch_line_by_line_number() {
    let dir = tempfile::tempdir().unwrap();
    let src = setup(dir.path());
    let batch = format!(
        "observation add 'It took 147.4 us.' --source {src} --lines 1\n\
         observation add 'It took 144.7 us.' --source {src} --lines 1\n"
    );
    let (code, stdout, stderr) = run(
        dir.path(),
        &workspace_args("json", &["batch", "-"]),
        Some(&batch),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let receipt: Value = serde_json::from_str(&stdout).unwrap();
    let warnings = warnings_of(&receipt);
    assert_eq!(warnings.len(), 1, "{warnings:?}");
    assert!(
        warnings[0].starts_with("Line 2: ") && warnings[0].contains("144.7"),
        "{warnings:?}"
    );
}
