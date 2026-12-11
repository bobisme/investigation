//! bn-2huj: `next`'s finishing block prints a Run line for every step, and
//! each printed command runs once its placeholders are filled.

use std::{
    path::Path,
    process::{Command, Stdio},
};

const ACTOR: &str = "agent:investigator";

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
        use std::io::Write as _;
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

fn ok(cwd: &Path, args: &[&str]) -> String {
    let (code, stdout, stderr) = run(cwd, args, None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

fn next_text(cwd: &Path) -> String {
    ok(cwd, &["--workspace", "casework", "--actor", ACTOR, "next"])
}

/// Split a printed command into words, honouring single quotes.
fn words(line: &str) -> Vec<String> {
    let (mut out, mut word, mut quoted, mut any) = (Vec::new(), String::new(), false, false);
    let mut chars = line.chars().peekable();
    while let Some(c) = chars.next() {
        match c {
            '\'' if quoted => {
                if chars.peek() == Some(&'\\') {
                    // '\'' escape
                    chars.next();
                    chars.next();
                    chars.next();
                    word.push('\'');
                } else {
                    quoted = false;
                }
            }
            '\'' => {
                quoted = true;
                any = true;
            }
            c if c.is_whitespace() && !quoted => {
                if any || !word.is_empty() {
                    out.push(std::mem::take(&mut word));
                    any = false;
                }
            }
            c => word.push(c),
        }
    }
    if any || !word.is_empty() {
        out.push(word);
    }
    out
}

/// Every `Run:` line of `next`, as argv.
fn run_lines(text: &str) -> Vec<Vec<String>> {
    text.lines()
        .filter_map(|line| line.trim_start().strip_prefix("Run: "))
        .map(words)
        .collect()
}

/// Execute a printed command, filling placeholders; returns stdout.
fn execute(cwd: &Path, argv: &[String], fill: &[(&str, &str)]) -> String {
    let argv: Vec<String> = argv
        .iter()
        .skip(1)
        .map(|word| {
            fill.iter()
                .find(|(placeholder, _)| placeholder == word)
                .map_or_else(|| word.clone(), |(_, value)| (*value).to_owned())
        })
        .collect();
    let mut with_format = vec!["--format".to_owned(), "json".to_owned()];
    with_format.extend(argv.clone());
    let refs: Vec<&str> = with_format.iter().map(String::as_str).collect();
    for word in &argv {
        assert!(
            ![
                "TEXT",
                "WHY",
                "VERDICT",
                "ISOLATION",
                "REV_ID",
                "RETRO_ID",
                "NAME"
            ]
            .contains(&word.as_str()),
            "unfilled {word} in {argv:?}"
        );
    }
    ok(cwd, &refs)
}

fn has(lines: &[Vec<String>], noun: &str, verb: &str) -> bool {
    lines.iter().any(|argv| {
        argv.windows(2)
            .any(|pair| pair[0] == noun && pair[1] == verb)
    })
}

#[test]
fn next_prints_a_runnable_command_for_each_finishing_step() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("pool.log"), "a held conn-7\nb released conn-7\n").unwrap();
    let (code, out, err) = run(
        cwd,
        &[
            "start",
            "What held the connection?",
            "--attach",
            "./pool.log",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{out}\n{err}");
    let source = {
        let list = ok(
            cwd,
            &[
                "--workspace",
                "casework",
                "--format",
                "json",
                "source",
                "list",
            ],
        );
        let value: serde_json::Value = serde_json::from_str(&list).unwrap();
        value["sources"][0]["id"].as_str().unwrap().to_owned()
    };
    let batch = format!(
        "o1: observation add 'Job 41 held conn-7' --source {source} --lines 1-2\n\
         c1: conclusion add 'The wait held the connection' --support @o1 --scope 'This log' \
         --caveat 'One log' --would-change 'A free connection during the wait'\n"
    );
    let (code, out, err) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "batch",
            "-",
        ],
        Some(&batch),
    );
    assert_eq!(code, 0, "{out}\n{err}");
    let receipt: serde_json::Value = serde_json::from_str(&out).unwrap();
    let c1 = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| {
            item["id"]
                .as_str()
                .is_some_and(|id| id.starts_with("concl-"))
        })
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .unwrap();

    // After the conclusion: a request-review command, and every later step's.
    let text = next_text(cwd);
    let lines = run_lines(&text);
    assert!(has(&lines, "conclusion", "request-review"), "{text}");
    assert!(has(&lines, "retrospective", "record"), "{text}");
    assert!(has(&lines, "case", "close"), "{text}");
    for argv in lines.iter().filter(|argv| {
        argv.windows(2)
            .any(|p| p[0] == "conclusion" && p[1] == "request-review")
    }) {
        execute(cwd, argv, &[]);
    }
    let review = ok(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "review",
            "submit",
            &c1,
            "--verdict",
            "supports",
            "--method",
            "Re-read",
            "--isolation",
            "same_session_self_review",
        ],
    );
    let review: serde_json::Value = serde_json::from_str(&review).unwrap();
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();

    // After validation: question resolve, retrospective record, case close.
    let validate = run_lines(&next_text(cwd))
        .into_iter()
        .find(|argv| {
            argv.windows(2)
                .any(|p| p[0] == "conclusion" && p[1] == "validate")
        })
        .expect("a validate line");
    execute(cwd, &validate, &[]);
    let text = next_text(cwd);
    let lines = run_lines(&text);
    assert!(has(&lines, "retrospective", "record"), "{text}");
    assert!(has(&lines, "case", "close"), "{text}");
    let _ = review;
    let fill = [
        ("TEXT", "The callback wait held the connection"),
        ("NAME", "Log tracing"),
        ("WHY", "Nothing misled; one log"),
    ];
    // Run each printed step line once, in the order of the steps.
    for (noun, verb) in [("question", "resolve"), ("retrospective", "record")] {
        if let Some(argv) = lines
            .iter()
            .find(|argv| argv.windows(2).any(|p| p[0] == noun && p[1] == verb))
        {
            execute(cwd, argv, &fill);
        }
    }
    let text = next_text(cwd);
    let close = run_lines(&text)
        .into_iter()
        .find(|argv| argv.windows(2).any(|p| p[0] == "case" && p[1] == "close"))
        .expect("a close line");
    assert!(
        !close.iter().any(|word| word == "RETRO_ID"),
        "the recorded retrospective's real ID: {close:?}"
    );
    execute(cwd, &close, &fill);
}

/// A step waiting behind another (here the review waits behind a missing
/// would-change) still prints its command.
#[test]
fn a_waiting_review_step_prints_its_request_review_command() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("pool.log"), "a held conn-7\nb released conn-7\n").unwrap();
    let (code, out, err) = run(
        cwd,
        &[
            "start",
            "What held the connection?",
            "--attach",
            "./pool.log",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{out}\n{err}");
    let list = ok(
        cwd,
        &[
            "--workspace",
            "casework",
            "--format",
            "json",
            "source",
            "list",
        ],
    );
    let value: serde_json::Value = serde_json::from_str(&list).unwrap();
    let source = value["sources"][0]["id"].as_str().unwrap().to_owned();
    let batch = format!(
        "o1: observation add 'Job 41 held conn-7' --source {source} --lines 1-2\n\
         c1: conclusion add 'The wait held the connection' --support @o1 --scope 'This log' --caveat 'One log'\n"
    );
    let (code, out, err) = run(
        cwd,
        &["--workspace", "casework", "--actor", ACTOR, "batch", "-"],
        Some(&batch),
    );
    assert_eq!(code, 0, "{out}\n{err}");
    let text = next_text(cwd);
    let lines = run_lines(&text);
    assert!(has(&lines, "conclusion", "request-review"), "{text}");
    assert!(has(&lines, "case", "close"), "{text}");
}

/// bn-17mp: many conclusions of one shape print as grouped entries, the
/// review routes once, and the text stays small; the grouped Run lines run.
#[test]
fn many_same_shape_steps_group_and_stay_small() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("pool.log"), "a held conn-7\nb released conn-7\n").unwrap();
    let (code, out, err) = run(
        cwd,
        &[
            "start",
            "What held the connection?",
            "--attach",
            "./pool.log",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{out}\n{err}");
    let list = ok(
        cwd,
        &[
            "--workspace",
            "casework",
            "--format",
            "json",
            "source",
            "list",
        ],
    );
    let value: serde_json::Value = serde_json::from_str(&list).unwrap();
    let source = value["sources"][0]["id"].as_str().unwrap().to_owned();
    let mut batch = String::new();
    for i in 0..9 {
        batch.push_str(&format!(
            "o{i}: observation add 'Job {i} held conn-7' --source {source} --lines 1-2\n\
             c{i}: conclusion add 'Wait {i} held the connection' --support @o{i} --scope 'This log' --caveat 'One log'\n"
        ));
    }
    let (code, out, err) = run(
        cwd,
        &["--workspace", "casework", "--actor", ACTOR, "batch", "-"],
        Some(&batch),
    );
    assert_eq!(code, 0, "{out}\n{err}");
    let text = next_text(cwd);
    assert!(text.len() < 12_000, "{} bytes\n{text}", text.len());
    assert_eq!(
        text.matches("Review routes: ").count(),
        text.matches("Review routes: as for step").count() + 1,
        "{text}"
    );
    assert!(text.contains("Same for"), "{text}");
    // The grouped request-review Run line runs.
    let lines = run_lines(&text);
    let request = lines
        .iter()
        .find(|argv| {
            argv.windows(2)
                .any(|p| p[0] == "conclusion" && p[1] == "request-review")
        })
        .expect("a grouped request-review line");
    execute(cwd, request, &[]);
}
