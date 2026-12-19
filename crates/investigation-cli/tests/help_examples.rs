//! The core examples that `--help` and `docs tldr` print run as written in
//! a fixture workspace. The lines are read
//! from the help text itself, so an example that stops working fails here.
//! The lint in `src/help_lint.rs` checks that every example parses.

use std::{fs, path::Path, process::Command};

use serde_json::Value;

const BIN: &str = env!("CARGO_BIN_EXE_investigation");

fn run(cwd: &Path, args: &[String]) -> (i32, String) {
    let output = Command::new(BIN)
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_READ_ONLY")
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

fn args(line: &str) -> Vec<String> {
    shell_words(line).into_iter().skip(1).collect()
}

/// Split a help example into words; the examples use only plain quoting.
fn shell_words(line: &str) -> Vec<String> {
    let (mut words, mut word, mut quote) = (Vec::new(), String::new(), None);
    for c in line.chars() {
        match (quote, c) {
            (Some(q), c) if c == q => quote = None,
            (Some(_), c) => word.push(c),
            (None, '\'' | '"') => quote = Some(c),
            (None, c) if c.is_whitespace() => {
                if !word.is_empty() {
                    words.push(std::mem::take(&mut word));
                }
            }
            (None, c) => word.push(c),
        }
    }
    if !word.is_empty() {
        words.push(word);
    }
    words
}

/// The example line in `help` that starts with `investigation <prefix>`.
fn example(help: &[String], prefix: &str) -> String {
    let (_, text) = run(Path::new("."), help);
    let start = format!("investigation {prefix}");
    text.lines()
        .map(str::trim)
        .map(|line| line.strip_prefix("Example:").map_or(line, str::trim))
        .find(|line| line.starts_with(&start))
        .unwrap_or_else(|| panic!("no example starting `{start}` in {help:?}"))
        .to_owned()
}

/// Run a help line, adding `--format json` when the line has no format, as
/// the top-level help's examples do not (bn-5giq).
fn ok(cwd: &Path, line: &str) -> Value {
    // A redirect to a file is the shell's (bn-h5r7: brief > review.md).
    let line = line.split(" > ").next().unwrap_or(line);
    let mut argv = args(line);
    if !argv.iter().any(|word| word == "--format") {
        argv.extend(["--format".to_owned(), "json".to_owned()]);
    }
    let (code, stdout) = run(cwd, &argv);
    assert_eq!(code, 0, "`{line}` failed: {stdout}");
    serde_json::from_str(&stdout).unwrap_or(Value::Null)
}

fn quick_reference() -> Vec<String> {
    vec!["docs".to_owned(), "tldr".to_owned()]
}

#[test]
fn the_core_examples_in_help_run_in_a_fixture_workspace() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    fs::write(cwd.join("results.log"), "request waited 28 seconds\n").unwrap();

    // start, which creates ./casework (bn-h5r7), as the quick reference shows it, with only its two placeholders filled.
    let start = example(&quick_reference(), "start 'QUESTION'");
    let started = ok(
        cwd,
        &start
            .replace("'QUESTION'", "'Why did requests time out?'")
            .replace("./FILE", "./results.log"),
    );
    let case = started["created"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["client_ref"] == "case")
        .and_then(|item| item["id"].as_str())
        .unwrap()
        .to_owned();

    // Brief and next from the quick reference.
    ok(
        cwd,
        &example(&quick_reference(), "--workspace ./casework brief"),
    );
    ok(
        cwd,
        &example(&quick_reference(), "--workspace ./casework next"),
    );

    // show: the example's placeholder is the case ID the start receipt gave.
    let show = example(&["show".to_owned(), "--help".to_owned()], "--workspace");
    let shown = ok(cwd, &show.replace("<ID>", &case));
    assert_eq!(shown["ok"], true, "{shown}");

    // record: the transaction example printed by `schema case.create`.
    let (_, schema) = run(cwd, &args("investigation schema case.create --format json"));
    let schema: Value = serde_json::from_str(&schema).unwrap();
    let mut transaction = schema["transaction_example"]["input"].clone();
    transaction["actor"] = "agent:investigator".into();
    fs::write(cwd.join("case.json"), transaction.to_string()).unwrap();
    let record = example(&quick_reference(), "--workspace ./casework record")
        .replace("--input FILE", "--input case.json");
    let (code, stdout) = run(cwd, &args(&record));
    // A second case makes later reads ambiguous, so record runs last.
    assert_eq!(code, 0, "`{record}` failed: {stdout}");
}

/// Execute the rendered shell syntax, including heredocs and continuation lines.
fn shell_example(cwd: &Path, example: &str, actor: &str) -> Value {
    // An absolute POSIX shell: the Milestone B proof runs tests with a PATH of
    // python3 and openssl only (bn-2m65).
    let mut command = Command::new("/bin/sh");
    command
        .current_dir(cwd)
        .env("AGENT", actor)
        .env_remove("INVESTIGATION_READ_ONLY")
        .env("FORMAT", "json")
        .arg("-c")
        .arg(format!(
            "binary=$1\ninvestigation() {{ \"$binary\" \"$@\"; }}\n{example}"
        ))
        .args(["help-example", BIN]);
    let output = command.output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert!(
        output.status.success(),
        "`{example}` failed: {stdout}\n{}",
        String::from_utf8_lossy(&output.stderr)
    );
    serde_json::from_str(&stdout).unwrap()
}

#[test]
fn root_help_records_and_revises_evidence_then_recovers_the_receipt() {
    let directory = tempfile::tempdir().unwrap();
    let cwd = directory.path();
    fs::write(
        cwd.join("deploy.log"),
        format!("checking deploy\n{}12 failed checks\n", "…\n".repeat(10)),
    )
    .unwrap();
    fs::write(
        cwd.join("update.txt"),
        "Corrected export\nThe initial count included duplicate entries\n9 failed checks\n",
    )
    .unwrap();

    let (_, help) = run(cwd, &["--help".to_owned()]);
    let opening = help.lines().take(20).collect::<Vec<_>>().join("\n");
    let start = opening
        .lines()
        .map(str::trim)
        .find(|line| line.starts_with("investigation start "))
        .expect("start is visible in the first twenty lines");
    let started = shell_example(cwd, start, "agent:investigator");
    let source = started["items"][0]["source_id"].as_str().unwrap();

    let batch_open = "investigation --workspace ./casework batch - <<'EOF'\n";
    let first = |text: &str| {
        let start = text.find(batch_open).expect("find the batch command");
        let (body, _) = text[start..]
            .split_once("\nEOF")
            .expect("find the end of the batch");
        format!("{body}\nEOF\n")
    };
    let initial = shell_example(
        cwd,
        &first(&opening).replace("SOURCE_ID", source),
        "agent:investigator",
    );
    let prior = initial["items"]["o1"].as_str().unwrap();

    let (_, update) = help
        .split_once("\nEOF\n")
        .expect("the follow-up comes after the first batch");
    let revised = shell_example(cwd, &first(update), "agent:successor");
    let key = revised["command_id"].as_str().unwrap();
    let receipt = example(&["--help".to_owned()], "--workspace ./casework receipt KEY");
    let recovered = shell_example(cwd, &receipt.replace("KEY", key), "agent:successor");
    assert_eq!(recovered["command_id"], key, "{recovered:#}");
    assert_eq!(
        recovered["transaction_id"], revised["transaction_id"],
        "{recovered:#}"
    );
    assert_eq!(
        revised["attribution"]["actor"], "agent:successor",
        "{revised:#}"
    );

    assert_eq!(revised["observation_checks"][0]["quote_state"], "verified");
    let observation = revised["items"]["2"].as_str().unwrap();
    let shown = ok(
        cwd,
        &format!("investigation --workspace ./casework show {observation} --depth full"),
    );
    let body = &shown["record"]["body"];
    assert_eq!(body["revises"][0]["observation_ref"]["id"], prior);
    assert_eq!(
        body["revises"][0]["note"],
        "The initial count included duplicate entries"
    );
    let detail = shown.to_string();
    for expected in ["One deploy only", "duplicate entries", "9 failed checks"] {
        assert!(detail.contains(expected), "{expected}: {shown:#}");
    }

    ok(
        cwd,
        &example(&["--help".to_owned()], "--workspace ./casework brief"),
    );
    ok(
        cwd,
        &example(&["--help".to_owned()], "--workspace ./casework case finish"),
    );
}
