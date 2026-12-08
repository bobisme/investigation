//! A Decision is titled by what it chose, never by its reopen trigger
//! (bn-1q4t). The Decision here has no `choice.reason`, only a trigger, and
//! every view that titles it must name the chosen option as `show` does.

use std::path::Path;

#[path = "support/choice.rs"]
mod choice;

use choice::Choice;

const TRIGGER: &str = "A trial loses a write";
const OPTION: &str = "Keep the current store";

fn text(ws: &Path, args: &[&str]) -> String {
    let empty_path = ws.parent().unwrap().join(".empty-path");
    let output = std::process::Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(ws.parent().unwrap())
        .env_clear()
        .env("PATH", &empty_path)
        .arg("--workspace")
        .arg(ws)
        .args(args)
        .args(["--format", "text"])
        .output()
        .unwrap();
    assert!(output.status.success(), "{args:?}: {output:?}");
    String::from_utf8(output.stdout).unwrap()
}

#[test]
fn a_decision_without_a_reason_is_titled_by_its_chosen_option_not_its_trigger() {
    let root =
        tempfile::tempdir_in(std::env::var("TMPDIR").unwrap_or_else(|_| "/tmp".into())).unwrap();
    let choice = Choice::new(root.path(), "title");
    let case = choice.case.as_str();
    let listed = text(&choice.ws, &["--case", case, "decision", "list"]);
    let line = listed
        .lines()
        .find(|line| line.contains(&choice.decision))
        .unwrap_or_else(|| panic!("no decision line: {listed}"));
    assert!(line.contains(OPTION), "{line}");
    assert!(!line.contains(TRIGGER), "{line}");
    // The option's own page lists the Decision that cites it by title.
    let option = choice.options[0]["id"].as_str().unwrap();
    let shown = text(&choice.ws, &["--case", case, "show", option]);
    let cited = shown
        .lines()
        .find(|line| line.contains(&format!("cited by {}", choice.decision)))
        .unwrap_or_else(|| panic!("no cited-by line: {shown}"));
    assert!(!cited.contains(TRIGGER), "{cited}");
}
