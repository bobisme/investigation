//! A session hands off exactly what it added: `brief --since SNAPSHOT` takes
//! the snapshot sequence a brief or a batch receipt prints (bn-3qnh).

use std::{fs, path::Path, process::Command};

use serde_json::Value;

fn run(cwd: &Path, args: &[&str], exit: i32) -> (String, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(args)
        .output()
        .unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    assert_eq!(
        output.status.code(),
        Some(exit),
        "{args:?}\n{stdout}\n{stderr}"
    );
    (stdout, stderr)
}

fn json(cwd: &Path, args: &[&str]) -> Value {
    let mut args = args.to_vec();
    args.extend(["--format", "json"]);
    serde_json::from_str(&run(cwd, &args, 0).0).unwrap()
}

/// A workspace with one case, its source and `lines` log lines.
fn casework() -> (tempfile::TempDir, String) {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run(root, &["init", ".", "--no-vault", "--actor", "agent:t"], 0);
    let config = root.join("investigation.toml");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("import_roots = []", "import_roots = [\".\"]"),
    )
    .unwrap();
    let log: String = (1..=60).map(|n| format!("line {n}\n")).collect();
    fs::write(root.join("a.log"), log).unwrap();
    let start = json(
        root,
        &["start", "Why?", "--attach", "a.log", "--actor", "agent:t"],
    );
    let source = start["items"][0]["source_id"].as_str().unwrap().to_owned();
    (dir, source)
}

fn batch_file(root: &Path, source: &str, count: usize) {
    let mut text = String::new();
    for n in 1..=count {
        text.push_str(&format!(
            "o{n}: observation add 'Line {n}' --source {source} --lines {n}\n\
             h{n}: hypothesis add 'Hyp {n}' --falsifier 'not {n}'\n"
        ));
    }
    fs::write(root.join("b.txt"), text).unwrap();
}

#[test]
fn since_takes_the_snapshot_a_brief_header_prints_and_lists_every_added_record() {
    let (dir, source) = casework();
    let root = dir.path();
    let (before, _) = run(root, &["brief"], 0);
    let sequence = before
        .lines()
        .next()
        .unwrap()
        .split("snapshot ")
        .nth(1)
        .unwrap()
        .split_whitespace()
        .next()
        .unwrap()
        .to_owned();
    batch_file(root, &source, 30);
    let receipt = json(root, &["batch", "b.txt", "--actor", "agent:t"]);
    let added: Vec<String> = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(added.len() >= 60, "{added:?}");

    let (text, _) = run(root, &["brief", "--since", &sequence], 0);
    for id in &added {
        assert!(text.contains(id), "{id} missing from\n{text}");
    }
    assert!(text.contains("\nadded  "), "{text}");
    // Gaps the records open may be cut; no added record is.
    assert!(!text.contains("omitted  new_evidence"), "{text}");
    assert!(!text.contains("omitted  disposition_changes"), "{text}");
    assert!(text.len() < 16_384, "{} bytes", text.len());

    let delta = json(root, &["brief", "--since", &sequence]);
    assert_eq!(delta["result"], "brief_delta");
    assert_eq!(
        delta["since"]["snapshot"]["sequence"],
        sequence.parse::<u64>().unwrap()
    );
    assert_eq!(
        delta["added"]["records"].as_u64().unwrap() as usize,
        added.len()
    );
    assert_eq!(delta["added"]["by_type"]["obs"], 30);
}

#[test]
fn the_batch_receipt_prints_the_snapshot_before_it_as_the_handoff() {
    let (dir, source) = casework();
    let root = dir.path();
    let since = json(root, &["brief"])["snapshot"]["sequence"]
        .as_u64()
        .unwrap();
    batch_file(root, &source, 1);
    let receipt = json(root, &["batch", "b.txt", "--actor", "agent:t"]);
    assert_eq!(receipt["handoff"]["since"].as_u64().unwrap(), since);
    let argv: Vec<&str> = receipt["handoff"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part.as_str().unwrap())
        .collect();
    assert_eq!(
        &argv[argv.len() - 3..],
        ["brief", "--since", &since.to_string()]
    );
    assert_eq!(receipt["snapshot"]["sequence"].as_u64().unwrap(), since + 1);
    // A dry run writes nothing and prints none.
    let (text, _) = run(
        root,
        &["batch", "b.txt", "--dry-run", "--actor", "agent:t"],
        0,
    );
    assert!(
        !text.contains("Handoff:"),
        "a dry run writes nothing: {text}"
    );
}

#[test]
fn a_batch_text_receipt_names_the_handoff_before_next() {
    let (dir, source) = casework();
    let root = dir.path();
    batch_file(root, &source, 1);
    let (text, _) = run(root, &["batch", "b.txt", "--actor", "agent:t"], 0);
    let handoff = text.find("\nHandoff: `").expect(&text);
    assert!(handoff < text.rfind("\nNext: ").unwrap(), "{text}");
    assert!(text.contains("brief --since 1`"), "{text}");
}

#[test]
fn since_an_unknown_snapshot_is_refused_at_the_flag_and_a_transaction_still_works() {
    let (dir, source) = casework();
    let root = dir.path();
    batch_file(root, &source, 2);
    let receipt = json(root, &["batch", "b.txt", "--actor", "agent:t"]);
    let (out, _) = run(root, &["brief", "--since", "99", "--format", "json"], 3);
    let failure: Value = serde_json::from_str(&out).unwrap();
    assert_eq!(failure["error"]["code"], "UNKNOWN_REFERENCE");
    assert_eq!(failure["error"]["path"], "--since");

    // A transaction starts after it: its own records are not in the delta.
    let tx = receipt["transaction_id"].as_str().unwrap();
    let delta = json(root, &["brief", "--since", tx]);
    assert_eq!(delta["added"]["records"], 0);
    let delta = json(root, &["brief", "--since", "1"]);
    assert!(delta["added"]["records"].as_u64().unwrap() >= 4);
}

#[test]
fn brief_help_names_the_snapshot_form() {
    let (help, _) = run(Path::new("."), &["brief", "--help"], 0);
    assert!(help.contains("--since SNAPSHOT | TRANSACTION_ID"), "{help}");
    assert!(
        help.contains("brief --case <ID> --since <SNAPSHOT>"),
        "{help}"
    );
}

/// bn-4nd3: every committed write receipt names the handoff, not only a batch.
#[test]
fn a_source_add_receipt_names_the_handoff_from_the_snapshot_before_it() {
    let (dir, _) = casework();
    let root = dir.path();
    fs::write(root.join("b.log"), "other 1\nother 2\n").unwrap();
    let (text, _) = run(root, &["source", "add", "b.log", "--actor", "agent:t"], 0);
    let handoff = text.find("\nHandoff: `").expect(&text);
    assert!(
        handoff < text.rfind("\nNext: ").unwrap_or(text.len()),
        "{text}"
    );
    assert_eq!(text.matches("Handoff:").count(), 1, "{text}");
    assert!(
        text.lines()
            .filter(|l| l.starts_with("Handoff:"))
            .all(|l| l.replace(root.to_str().unwrap(), "WORKSPACE").len() < 260)
    );

    fs::write(root.join("c.log"), "third 1\n").unwrap();
    let receipt = json(root, &["source", "add", "c.log", "--actor", "agent:t"]);
    let since = receipt["handoff"]["since"].as_u64().unwrap();
    assert_eq!(receipt["snapshot"]["sequence"].as_u64().unwrap(), since + 1);
    let argv = receipt["handoff"]["argv"].as_array().unwrap();
    assert_eq!(argv[argv.len() - 3], "brief");
    // The command lists the source this write added.
    let source = receipt["created"][0]["id"].as_str().unwrap().to_owned();
    let delta = json(root, &["brief", "--since", &since.to_string()]);
    assert!(delta.to_string().contains(&source), "{delta}");

    // The first source's number precedes it too.
    let first: u64 = text
        .split("--since ")
        .nth(1)
        .unwrap()
        .split(|c: char| !c.is_ascii_digit())
        .next()
        .unwrap()
        .parse()
        .unwrap();
    assert_eq!(first + 1, since);
}

#[test]
fn a_later_single_write_names_its_own_snapshot_and_a_dry_run_names_none() {
    let (dir, source) = casework();
    let root = dir.path();
    let args = [
        "observation",
        "add",
        "Line 3",
        "--source",
        source.as_str(),
        "--lines",
        "3",
        "--actor",
        "agent:t",
    ];
    let mut dry = args.to_vec();
    dry.push("--dry-run");
    let (text, _) = run(root, &dry, 0);
    assert!(
        !text.contains("Handoff:"),
        "a dry run writes nothing: {text}"
    );
    let mut dry_json = dry.clone();
    dry_json.extend(["--format", "json"]);
    let value: Value = serde_json::from_str(&run(root, &dry_json, 0).0).unwrap();
    assert!(value.get("handoff").is_none(), "{value}");

    let receipt = json(root, &args);
    let since = receipt["handoff"]["since"].as_u64().unwrap();
    assert_eq!(receipt["snapshot"]["sequence"].as_u64().unwrap(), since + 1);
    let (text, _) = run(
        root,
        &["receipt", receipt["command_id"].as_str().unwrap()],
        0,
    );
    assert!(
        !text.contains("Handoff:"),
        "a lookup is not a write: {text}"
    );
}

/// bn-23rh: the write that creates the case prints `brief --since 0`; the
/// command exactly as printed must run and list the whole case as new.
#[test]
fn the_handoff_a_case_creating_write_prints_runs_and_lists_the_case_as_new() {
    let dir = tempfile::tempdir().unwrap();
    let root = dir.path();
    run(root, &["init", ".", "--no-vault", "--actor", "agent:t"], 0);
    let config = root.join("investigation.toml");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("import_roots = []", "import_roots = [\".\"]"),
    )
    .unwrap();
    fs::write(root.join("a.log"), "line 1\nline 2\n").unwrap();
    let (text, _) = run(
        root,
        &["start", "Why?", "--attach", "a.log", "--actor", "agent:t"],
        0,
    );
    let line = text
        .lines()
        .find(|l| l.starts_with("Handoff: `"))
        .unwrap_or_else(|| panic!("no Handoff line in\n{text}"));
    let command = line.split('`').nth(1).unwrap();
    assert!(command.ends_with("brief --since 0"), "{command}");
    // Run it exactly as printed (the printed paths hold no spaces).
    let words: Vec<String> = command
        .split_whitespace()
        .skip(1)
        .map(|word| word.trim_matches('\'').to_owned())
        .collect();
    let args: Vec<&str> = words.iter().map(String::as_str).collect();
    let (out, _) = run(root, &args, 0);
    assert!(out.contains("since case start"), "{out}");
    assert!(out.contains("\nadded  "), "{out}");
    let mut json_args = args.clone();
    json_args.extend(["--format", "json"]);
    let delta: Value = serde_json::from_str(&run(root, &json_args, 0).0).unwrap();
    assert_eq!(delta["result"], "brief_delta");
    assert_eq!(delta["since"]["snapshot"]["sequence"], 0);
    assert!(delta["since"]["transaction_id"].is_null());
    let case = delta["case"]["id"].as_str().unwrap();
    assert!(out.contains(case), "{out}");
    assert!(delta["added"]["records"].as_u64().unwrap() >= 2, "{delta}");
}
