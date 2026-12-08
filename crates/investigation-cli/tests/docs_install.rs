//! `docs agents --install FILE` and `--check FILE` (bn-3gmq): the agents page
//! as a managed, versioned block; the same markers as `integration apply`.

use std::{fs, path::Path, process::Command};

use serde_json::Value;

fn run(cwd: &Path, args: &[&str], json: bool) -> (i32, String, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_investigation"));
    command
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_READ_ONLY")
        .args(args);
    if json {
        command.args(["--format", "json"]);
    }
    let output = command.output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

fn page(cwd: &Path) -> String {
    run(cwd, &["docs", "agents"], false).1
}

const BEGIN: &str = "<!-- investigation:begin inv.agent-instructions.";
const END: &str = "<!-- investigation:end inv.agent-instructions.";

#[test]
fn a_fresh_file_gets_the_block_and_is_created() {
    let dir = tempfile::tempdir().unwrap();
    let (code, out, _) = run(
        dir.path(),
        &["docs", "agents", "--install", "AGENTS.md"],
        false,
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("created"), "{out}");
    let text = fs::read_to_string(dir.path().join("AGENTS.md")).unwrap();
    assert!(text.starts_with(BEGIN), "{text}");
    assert!(text.contains(&page(dir.path())));
    assert!(text.trim_end().lines().last().unwrap().starts_with(END));
}

#[test]
fn other_content_is_kept_and_a_rerun_changes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("AGENTS.md");
    let original = "# Rules\n\nKeep tests green.\n";
    fs::write(&file, original).unwrap();
    let (code, out, _) = run(
        dir.path(),
        &["docs", "agents", "--install", "AGENTS.md"],
        false,
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("appended"));
    let first = fs::read_to_string(&file).unwrap();
    assert!(first.starts_with(original));
    let (code, out, _) = run(
        dir.path(),
        &["docs", "agents", "--install", "AGENTS.md"],
        false,
    );
    assert_eq!(code, 0);
    assert!(out.contains("unchanged"), "{out}");
    assert_eq!(fs::read_to_string(&file).unwrap(), first);
}

#[test]
fn an_older_block_is_replaced_in_place_between_untouched_text() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("AGENTS.md");
    let old = format!("# Top\n\n{BEGIN}v21 -->\nold text\n{END}v21 -->\n\n## After\nmore\n");
    fs::write(&file, &old).unwrap();
    let (code, out, _) = run(
        dir.path(),
        &["docs", "agents", "--check", "AGENTS.md"],
        false,
    );
    assert_eq!(code, 1);
    assert_eq!(
        out.trim(),
        "AGENTS.md: v21, stale: run investigation docs agents --install AGENTS.md"
    );
    let (code, out, _) = run(
        dir.path(),
        &["docs", "agents", "--install", "AGENTS.md"],
        false,
    );
    assert_eq!(code, 0, "{out}");
    assert!(out.contains("replaced"));
    let text = fs::read_to_string(&file).unwrap();
    assert!(text.starts_with("# Top\n\n"));
    assert!(text.ends_with("\n\n## After\nmore\n"));
    assert!(!text.contains("old text") && text.contains(&page(dir.path())));
    let (code, out, _) = run(
        dir.path(),
        &["docs", "agents", "--check", "AGENTS.md"],
        false,
    );
    assert_eq!((code, out.trim()), (0, "AGENTS.md: v23, current"));
}

#[test]
fn check_reports_each_state_in_text_and_json() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let status = |args: &[&str]| -> (i32, Value) {
        let (code, out, _) = run(cwd, args, true);
        (code, serde_json::from_str(&out).unwrap())
    };
    let check = ["docs", "agents", "--check", "AGENTS.md"];
    // No file, and a file without a block.
    let (code, out, _) = run(cwd, &check, false);
    assert_eq!(
        (code, out.trim()),
        (
            1,
            "AGENTS.md: no investigation block; run investigation docs agents --install AGENTS.md"
        )
    );
    fs::write(cwd.join("AGENTS.md"), "# Mine\n").unwrap();
    let (code, value) = status(&check);
    assert_eq!((code, value["status"].as_str()), (1, Some("absent")));
    // Current.
    run(cwd, &["docs", "agents", "--install", "AGENTS.md"], false);
    let (code, value) = status(&check);
    assert_eq!(
        (code, value["status"].as_str(), value["current"].as_bool()),
        (0, Some("current"), Some(true))
    );
    // Edited inside the block.
    let text = fs::read_to_string(cwd.join("AGENTS.md")).unwrap();
    fs::write(
        cwd.join("AGENTS.md"),
        text.replace("# Investigation workflow", "# Mine"),
    )
    .unwrap();
    let (code, value) = status(&check);
    assert_eq!((code, value["status"].as_str()), (1, Some("edited")));
    // Newer than this binary.
    fs::write(
        cwd.join("AGENTS.md"),
        format!("{BEGIN}v9999 -->\nx\n{END}v9999 -->\n"),
    )
    .unwrap();
    let (code, value) = status(&check);
    assert_eq!((code, value["status"].as_str()), (1, Some("newer")));
    // Damaged markers: a failure, nothing written.
    let damaged = format!("{BEGIN}v21 -->\nno end\n");
    fs::write(cwd.join("AGENTS.md"), &damaged).unwrap();
    let (code, _) = status(&check);
    assert_eq!(code, 2);
    let (code, _, _) = run(cwd, &["docs", "agents", "--install", "AGENTS.md"], false);
    assert_eq!(code, 2);
    assert_eq!(fs::read_to_string(cwd.join("AGENTS.md")).unwrap(), damaged);
}

#[test]
fn a_hand_pasted_copy_is_refused_not_duplicated() {
    let dir = tempfile::tempdir().unwrap();
    let file = dir.path().join("AGENTS.md");
    let pasted = "# Mine\n<!-- inv.agent-instructions.v21 -->\nold\n";
    fs::write(&file, pasted).unwrap();
    let (code, out, _) = run(
        dir.path(),
        &["docs", "agents", "--check", "AGENTS.md"],
        false,
    );
    assert_eq!(code, 1);
    assert!(out.contains("pasted copy of v21"), "{out}");
    let (code, _, err) = run(
        dir.path(),
        &["docs", "agents", "--install", "AGENTS.md"],
        false,
    );
    assert_eq!(code, 2);
    assert!(err.contains("UNMARKED_COPY"), "{err}");
    assert_eq!(fs::read_to_string(&file).unwrap(), pasted);
}

#[test]
fn the_flags_belong_to_the_agents_page_and_the_page_text_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let (code, _, err) = run(dir.path(), &["docs", "skill", "--install", "S.md"], false);
    assert_eq!(code, 2, "{err}");
    assert!(!dir.path().join("S.md").exists());
    let plain = page(dir.path());
    assert!(plain.starts_with("<!-- inv.agent-instructions.v"));
    assert!(!plain.contains("investigation:begin") && !plain.contains("--install"));
    let (_, help, _) = run(dir.path(), &["docs", "--help"], false);
    assert!(help.contains("--install FILE") && help.contains("--check FILE"));
    // Read-only mode refuses the write and allows the check.
    let (code, _, _) = run(
        dir.path(),
        &["--read-only", "docs", "agents", "--install", "A.md"],
        false,
    );
    assert_ne!(code, 0);
    assert!(!dir.path().join("A.md").exists());
    let (code, _, _) = run(
        dir.path(),
        &["--read-only", "docs", "agents", "--check", "A.md"],
        false,
    );
    assert_eq!(code, 1);
}
