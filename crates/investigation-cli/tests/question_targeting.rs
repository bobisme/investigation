//! bn-1bpy: which question a line files under, and the refusals that say so.
use std::{fs, path::PathBuf, process::Command};

use tempfile::TempDir;

struct Case {
    _dir: TempDir,
    root: PathBuf,
}

fn run(root: &PathBuf, args: &[&str]) -> (i32, String) {
    let output = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(root)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(["--actor", "agent:cli-test"])
        .args(args)
        .output()
        .unwrap();
    (
        output.status.code().unwrap(),
        format!(
            "{}{}",
            String::from_utf8_lossy(&output.stdout),
            String::from_utf8_lossy(&output.stderr)
        ),
    )
}

impl Case {
    fn new() -> Case {
        let dir = TempDir::new().unwrap();
        let top = dir.path().to_path_buf();
        fs::write(top.join("log.txt"), "first line\nsecond line\n").unwrap();
        let (code, out) = run(&top, &["start", "Why slow?", "--attach", "./log.txt"]);
        assert_eq!(code, 0, "{out}");
        Case {
            root: top.join("casework"),
            _dir: dir,
        }
    }

    fn batch(&self, script: &str) -> (i32, String) {
        fs::write(self.root.join("lines.txt"), script).unwrap();
        run(&self.root, &["batch", "lines.txt"])
    }

    fn cmd(&self, args: &[&str]) -> (i32, String) {
        run(&self.root, args)
    }
}

fn id_after(out: &str, label: &str) -> String {
    let at = out
        .find(label)
        .unwrap_or_else(|| panic!("no {label} in {out}"));
    out[at + label.len()..]
        .split_whitespace()
        .next()
        .unwrap()
        .trim_end_matches(',')
        .to_owned()
}

#[test]
fn an_option_follows_the_question_its_batch_recorded() {
    let case = Case::new();
    let (code, out) = case.batch("q1: question add 'Which cache?'\no1: option add 'Redis'\n");
    assert_eq!(code, 0, "{out}");
    let question = id_after(&out, "@q1 ");
    let option = id_after(&out, "@o1 ");
    let (_, shown) = case.cmd(&["show", &option, "--depth", "full"]);
    assert!(shown.contains(&question), "{shown}");
    assert!(!out.contains("no open question"), "{out}");
}

#[test]
fn an_option_with_several_open_questions_is_refused_naming_them() {
    let case = Case::new();
    let (code, out) = case.batch("q1: question add 'Which cache?'\n");
    assert_eq!(code, 0, "{out}");
    let first = id_after(&out, "@q1 ");
    // A committed open question and one this batch records.
    let (code, out) = case.batch("q2: question add 'Which eviction?'\no1: option add 'LRU'\n");
    assert_eq!(code, 8, "{out}");
    assert!(out.contains("2 open questions"), "{out}");
    assert!(out.contains(&first) && out.contains("@q2"), "{out}");
    assert!(out.contains("--question"), "{out}");
    // Two committed questions, one command.
    let second = id_after(&out, "@q2 ");
    let (code, out) = case.cmd(&["option", "add", "LFU"]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains(&first) && out.contains(&second), "{out}");
    let (code, out) = case.cmd(&["option", "add", "LFU", "--question", &second]);
    assert_eq!(code, 0, "{out}");
}

#[test]
fn a_conclusion_has_no_question_flag_and_the_repair_names_confirms() {
    let case = Case::new();
    let (code, out) = case.cmd(&[
        "conclusion",
        "add",
        "X",
        "--question",
        "q-abc",
        "--scope",
        "s",
    ]);
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("--confirms"), "{out}");
    assert!(out.contains("hypothesis add --question"), "{out}");
    let (code, out) = case.batch("c: conclusion add X --question q-abc --scope s\n");
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("--confirms"), "{out}");
}

#[test]
fn a_decision_on_another_questions_option_names_both_questions() {
    let case = Case::new();
    let (code, out) = case.batch(
        "q1: question add 'Which cache?'\nq2: question add 'Which eviction?'\n\
         o1: option add 'Redis' --question @q1\n",
    );
    assert_eq!(code, 0, "{out}");
    let (first, second, option) = (
        id_after(&out, "@q1 "),
        id_after(&out, "@q2 "),
        id_after(&out, "@o1 "),
    );
    let (code, out) = case.cmd(&[
        "decision",
        "propose",
        &option,
        "--question",
        &second,
        "--reopen-trigger",
        "t",
        "--consequence",
        "c",
    ]);
    assert_ne!(code, 0, "{out}");
    assert!(
        out.contains(&format!("belongs to question {first} \"Which cache?\"")),
        "{out}"
    );
    assert!(
        out.contains(&format!("decision is on question {second}")),
        "{out}"
    );
    assert!(out.contains("option dispose"), "{out}");
}
