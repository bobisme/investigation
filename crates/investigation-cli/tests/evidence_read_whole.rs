//! bn-2yy4: `evidence read --whole` and `--lines START:END` print a source
//! without a selector file, through the same verified read and gates.

use std::{
    path::Path,
    process::{Command, Output, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:evidence-read-test";
const SOURCE: &str = "Station history\n  1998 gauge installed at north pier\n  2022 gauge relocated to the weir footbridge\n";

fn invoke(cwd: &Path, args: &[&str]) -> Output {
    Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(args)
        .stdin(Stdio::null())
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .output()
        .unwrap()
}

fn json(cwd: &Path, args: &[&str], exit: i32) -> Value {
    let output = invoke(
        cwd,
        &[&["--workspace", "casework", "--format", "json"], args].concat(),
    );
    assert_eq!(output.status.code(), Some(exit), "{output:?}");
    serde_json::from_slice(&output.stdout).unwrap()
}

/// A workspace with `source` attached; returns the attached Artifact ID.
fn workspace(cwd: &Path, source: &str) -> String {
    std::fs::write(cwd.join("station.txt"), source).unwrap();
    let init = invoke(
        cwd,
        &["init", "casework", "--import-root", ".", "--no-vault"],
    );
    assert_eq!(init.status.code(), Some(0), "{init:?}");
    let started = json(
        cwd,
        &[
            "--actor",
            ACTOR,
            "start",
            "Was the gauge moved?",
            "--attach",
            "station.txt",
            "--command-id",
            "start-1",
        ],
        0,
    );
    let source = started["items"][0]["source_id"].as_str().unwrap();
    let envelope = json(
        cwd,
        &[
            "--actor",
            ACTOR,
            "observation",
            "add",
            "x",
            "--source",
            source,
            "--print-envelope",
        ],
        0,
    );
    envelope["operations"][0]["payload"]["basis"]["artifact_ref"]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

#[test]
fn whole_and_lines_print_the_source_without_a_selector_file() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let artifact = workspace(cwd, SOURCE);

    let whole = json(cwd, &["source", "read", &artifact, "--whole"], 0);
    assert_eq!(whole["result"], "evidence_read");
    assert_eq!(whole["excerpt"]["text"], SOURCE);
    assert_eq!(whole["selector"]["selector"]["type"], "whole");
    assert_eq!(whole["content_trust"], "untrusted_evidence");
    // The text form fences the excerpt as quoted data.
    let text = invoke(
        cwd,
        &[
            "--workspace",
            "casework",
            "--read-only",
            "source",
            "read",
            &artifact,
            "--whole",
        ],
    );
    assert_eq!(text.status.code(), Some(0), "{text:?}");
    let text = String::from_utf8(text.stdout).unwrap();
    assert!(
        text.contains("```text\n  1 | Station history\n  2 |   1998 gauge"),
        "{text}"
    );

    let lines = json(cwd, &["source", "read", &artifact, "--lines", "2:3"], 0);
    assert_eq!(
        lines["excerpt"]["text"],
        "  1998 gauge installed at north pier\n  2022 gauge relocated to the weir footbridge\n"
    );
    assert_eq!(lines["selector"]["selector"]["type"], "text_lines");
    assert_eq!(lines["selector"]["selector"]["start_line"], 2);

    // A declared session records the read as any evidence read does.
    let session = json(
        cwd,
        &[
            "--actor",
            ACTOR,
            "--session",
            "s1",
            "source",
            "read",
            &artifact,
            "--whole",
        ],
        0,
    );
    assert_eq!(session["session_read"]["recorded"], true, "{session}");
}

/// bn-1bed (Gemini review, bn-thj4): `source read` numbers the lines it
/// prints, as `--lines` counts them, in text and JSON, and every `--lines`
/// takes N, N-M and N:M.
#[test]
fn source_read_numbers_its_lines_and_takes_every_line_form() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let artifact = workspace(cwd, SOURCE);
    let text = |lines: &str| {
        let output = invoke(
            cwd,
            &[
                "--workspace",
                "casework",
                "--read-only",
                "source",
                "read",
                &artifact,
                "--lines",
                lines,
            ],
        );
        assert_eq!(output.status.code(), Some(0), "{lines}: {output:?}");
        String::from_utf8(output.stdout).unwrap()
    };
    let numbered = "```text\n  2 |   1998 gauge installed at north pier\n  3 |   2022 gauge relocated to the weir footbridge\n```";
    for form in ["2-3", "2:3"] {
        let printed = text(form);
        assert!(printed.contains(numbered), "{form}: {printed}");
        assert!(printed.contains("not part of the text"), "{printed}");
    }
    assert!(text("3").contains("```text\n  3 |   2022 gauge relocated"));

    let read = json(cwd, &["source", "read", &artifact, "--lines", "2-3"], 0);
    assert_eq!(
        read["numbered_lines"],
        serde_json::json!([
            {"line": 2, "text": "  1998 gauge installed at north pier"},
            {"line": 3, "text": "  2022 gauge relocated to the weir footbridge"}
        ])
    );
    // The excerpt itself stays the exact text, without numbers.
    assert_eq!(
        read["excerpt"]["text"],
        "  1998 gauge installed at north pier\n  2022 gauge relocated to the weir footbridge\n"
    );
    let whole = json(cwd, &["source", "read", &artifact, "--whole"], 0);
    assert_eq!(whole["numbered_lines"][0]["line"], 1);
    assert_eq!(whole["numbered_lines"].as_array().unwrap().len(), 3);

    // observation add --lines takes the same three forms and quotes the
    // same text source read printed after the numbers.
    for form in ["3", "2-3", "2:3"] {
        let envelope = json(
            cwd,
            &[
                "--actor",
                ACTOR,
                "observation",
                "add",
                "x",
                "--source",
                &artifact,
                "--lines",
                form,
                "--print-envelope",
            ],
            0,
        );
        let quote = envelope["operations"][0]["payload"]["basis"]["text_quote"]["exact"]
            .as_str()
            .unwrap_or_default()
            .to_owned();
        assert!(quote.contains("2022 gauge relocated"), "{form}: {envelope}");
    }
}

#[test]
fn a_bad_range_or_selection_choice_is_refused_at_the_flag() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let artifact = workspace(cwd, SOURCE);

    // An end past the last line reads to the last line, and says so.
    let clamped = json(cwd, &["source", "read", &artifact, "--lines", "2:9"], 0);
    assert_eq!(clamped["lines"]["read"], "2:3", "{clamped}");
    assert_eq!(clamped["lines"]["line_count"], 3);
    assert_eq!(clamped["lines"]["clamped"], true);
    assert!(clamped["note"].as_str().unwrap().contains("has 3 line(s)"));
    assert_eq!(
        clamped["excerpt"]["text"],
        "  1998 gauge installed at north pier\n  2022 gauge relocated to the weir footbridge\n"
    );
    // A start past it is refused with the line count and an exact retry.
    let beyond = json(cwd, &["source", "read", &artifact, "--lines", "5:9"], 2);
    assert_eq!(beyond["error"]["path"], "--lines");
    assert_eq!(beyond["error"]["actual"]["line_count"], 3, "{beyond}");
    assert_eq!(beyond["error"]["expected"]["lines"], "1:3", "{beyond}");
    for args in [
        vec!["--lines", "0:2"],
        vec!["--lines", "3:2"],
        vec!["--lines", "3-2"],
        vec!["--lines", "0"],
        vec!["--lines", "2,3"],
        vec![],
        vec!["--whole", "--lines", "1:2"],
        vec!["--whole", "--selector-file", "selector.json"],
    ] {
        let refused = json(
            cwd,
            &[&["source", "read", artifact.as_str()][..], &args].concat(),
            2,
        );
        assert_eq!(
            refused["error"]["code"], "INVALID_INPUT",
            "{args:?}: {refused}"
        );
    }
}

#[test]
fn whole_over_one_read_repairs_to_the_first_line_range() {
    let temporary = tempfile::tempdir().unwrap();
    let cwd = temporary.path();
    let source: String = (1..=2_000)
        .map(|number| format!("Entry {number}: reading — ünïcödé ✓ {}\n", number % 13))
        .collect();
    assert!(source.len() > 32 * 1024);
    let artifact = workspace(cwd, &source);

    let refused = json(cwd, &["source", "read", &artifact, "--whole"], 2);
    assert_eq!(refused["error"]["path"], "--whole");
    assert_eq!(refused["error"]["actual"]["size_bytes"], source.len());
    assert_eq!(refused["error"]["expected"]["max_excerpt_bytes"], 32_768);
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .starts_with(&format!(
                "The source holds {} bytes; one read prints at most 32768.",
                source.len()
            )),
        "{refused}"
    );
    let argv: Vec<&str> = refused["error"]["repair"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part.as_str().unwrap())
        .collect();
    let at = argv.iter().position(|part| *part == "--lines").unwrap();
    let end: usize = argv[at + 1].strip_prefix("1:").unwrap().parse().unwrap();
    let output = invoke(cwd, &argv[1..]);
    assert_eq!(output.status.code(), Some(0), "{output:?}");
    let read: Value = serde_json::from_slice(&output.stdout).unwrap();
    let printed = read["excerpt"]["text"].as_str().unwrap();
    // The most whole lines one read holds: one more would not fit.
    let expected: String = source.split_inclusive('\n').take(end).collect();
    assert_eq!(printed, expected);
    let next_line = source.split_inclusive('\n').nth(end).unwrap();
    assert!(printed.len() + next_line.len() > 32 * 1024);
}
