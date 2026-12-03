//! `show ID` lists the current records that cite it (bn-1o6o): every citing
//! record at its default and full depth, `cited by: none` when nothing cites
//! it, a cap of 20 with the count left out and `--all` to lift it, and no
//! reverse links on a historical `--at` read.

use std::{
    io::Write,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:cited-by-test";

/// Run the binary in `cwd`; returns the exit code and stdout.
fn invoke(cwd: &Path, args: &[&str], stdin: Option<&Value>) -> (i32, String) {
    let mut process = Command::new(env!("CARGO_BIN_EXE_investigation"))
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        })
        .spawn()
        .unwrap();
    if let Some(stdin) = stdin {
        let mut pipe = process.stdin.take().unwrap();
        pipe.write_all(&serde_json::to_vec(stdin).unwrap()).unwrap();
    }
    let output = process.wait_with_output().unwrap();
    (
        output.status.code().unwrap(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

fn json(cwd: &Path, args: &[&str], stdin: Option<&Value>, code: i32) -> Value {
    let mut args = args.to_vec();
    args.extend(["--format", "json"]);
    let (status, stdout) = invoke(cwd, &args, stdin);
    assert_eq!(status, code, "{args:?}\n{stdout}");
    serde_json::from_str(&stdout).expect(&stdout)
}

/// A workspace with one case and one question; returns them.
fn casework(root: &Path) -> (String, Value) {
    json(
        root,
        &["init", "./ws", "--actor", ACTOR, "--no-vault"],
        None,
        0,
    );
    let ws = root.join("ws");
    let started = {
        let mut process = Command::new(env!("CARGO_BIN_EXE_investigation"))
            .current_dir(&ws)
            .env_remove("AGENT")
            .args([
                "--actor",
                ACTOR,
                "start",
                "Why do bursts stall?",
                "--attach",
                "-",
                "--format",
                "json",
            ])
            .stdin(Stdio::piped())
            .stdout(Stdio::piped())
            .spawn()
            .unwrap();
        process
            .stdin
            .take()
            .unwrap()
            .write_all(b"burst 1 stalled 40 ms\n")
            .unwrap();
        let output = process.wait_with_output().unwrap();
        serde_json::from_slice::<Value>(&output.stdout).unwrap()
    };
    let case = started["created"][0]["id"].as_str().unwrap().to_owned();
    assert!(case.starts_with("case-"), "{started}");
    let question = submit(
        &ws,
        &case,
        "question",
        json!([{"op":"question.create",
            "payload":{"wording":"Why do bursts stall?", "importance":"normal"}}]),
        0,
    );
    let question = question["created"][0].clone();
    (
        case,
        json!({"id":question["id"], "revision":question["revision"]}),
    )
}

fn submit(ws: &Path, case: &str, key: &str, operations: Value, code: i32) -> Value {
    json(
        ws,
        &["record", "--input", "-"],
        Some(&json!({
            "schema_version":"inv.command.v1", "command_id":key, "case_id":case,
            "actor":ACTOR, "preconditions":[], "operations":operations
        })),
        code,
    )
}

fn hypothesis(alias: &str, question: &Value) -> Value {
    json!({"op":"hypothesis.create", "client_ref":alias, "payload":{
        "question_ref":question, "statement":format!("Explanation {alias}."),
        "applicability":null, "possible_falsifiers":[format!("{alias} is ruled out.")],
        "assumption_refs":[], "rival_refs":[]}})
}

fn create(ws: &Path, case: &str, key: &str, count: usize, question: &Value) -> Vec<String> {
    let operations: Vec<Value> = (0..count)
        .map(|n| hypothesis(&format!("h{n}"), question))
        .collect();
    submit(ws, case, key, json!(operations), 0)["created"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn show_lists_the_records_that_cite_it_and_none_when_nothing_does() {
    let directory = tempfile::tempdir().unwrap();
    let (case, question) = casework(directory.path());
    let ws = directory.path().join("ws");
    let ids = create(&ws, &case, "two", 2, &question);
    let question_id = question["id"].as_str().unwrap();

    let shown = json(&ws, &["--case", &case, "show", question_id], None, 0);
    assert_eq!(shown["cited_by_total"], 2, "{shown}");
    let cited: Vec<&str> = shown["cited_by"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    let mut expected: Vec<&str> = ids.iter().map(String::as_str).collect();
    expected.sort();
    assert_eq!(cited, expected);
    let first = &shown["cited_by"][0];
    assert_eq!(first["kind"], "hyp");
    assert_eq!(first["field"], "question_ref");
    assert!(first["title"].as_str().unwrap().starts_with("Explanation"));
    assert!(shown.get("cited_by_argv").is_none());

    for depth in [None, Some("full")] {
        let mut args = vec!["--case", case.as_str(), "show", question_id];
        if let Some(depth) = depth {
            args.extend(["--depth", depth]);
        }
        let (code, text) = invoke(&ws, &args, None);
        assert_eq!(code, 0, "{text}");
        assert!(text.contains("cited by 2 records:"), "{text}");
        for id in &ids {
            let line = text
                .lines()
                .find(|line| line.trim_start().starts_with(&format!("cited by {id}")))
                .unwrap_or_else(|| panic!("{id}\n{text}"));
            assert!(line.contains("hyp  question_ref  \"Explanation"), "{line}");
        }
        // Header plus one row per citing record, each saying `cited by`.
        assert_eq!(text.matches("cited by").count(), 3, "{text}");
        assert_eq!(
            text.lines()
                .filter(|line| line.contains("cited by"))
                .count(),
            3,
            "{text}"
        );
    }

    // Nothing cites a hypothesis here.
    let (code, text) = invoke(&ws, &["--case", &case, "show", &ids[0]], None);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("\ncited by: none"), "{text}");
    let shown = json(&ws, &["--case", &case, "show", &ids[0]], None, 0);
    assert_eq!(shown["cited_by"], json!([]));
    assert_eq!(shown["cited_by_total"], 0);

    // Title depth stays bare; a historical read has no reverse links.
    let title = json(
        &ws,
        &["--case", &case, "show", question_id, "--depth", "title"],
        None,
        0,
    );
    assert!(title.get("cited_by").is_none(), "{title}");
    let old = json(
        &ws,
        &["--case", &case, "show", question_id, "--at", "1"],
        None,
        0,
    );
    assert!(old.get("cited_by").is_none(), "{old}");
}

#[test]
fn the_list_is_capped_at_twenty_and_all_lifts_the_cap() {
    let directory = tempfile::tempdir().unwrap();
    let (case, question) = casework(directory.path());
    let ws = directory.path().join("ws");
    let question_id = question["id"].as_str().unwrap();
    create(&ws, &case, "many", 23, &question);

    let shown = json(&ws, &["--case", &case, "show", question_id], None, 0);
    assert_eq!(shown["cited_by_total"], 23, "{shown}");
    assert_eq!(shown["cited_by"].as_array().unwrap().len(), 20);
    let argv: Vec<&str> = shown["cited_by_argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert_eq!(&argv[argv.len() - 3..], ["show", question_id, "--all"]);

    let (code, text) = invoke(&ws, &["--case", &case, "show", question_id], None);
    assert_eq!(code, 0, "{text}");
    assert!(text.contains("cited by 23 records:"), "{text}");
    assert!(text.contains("  cited by 3 more: "), "{text}");
    assert!(
        text.contains(&format!("show {question_id} --all")),
        "{text}"
    );
    assert_eq!(text.matches("  hyp  ").count(), 20, "{text}");

    let all = json(
        &ws,
        &["--case", &case, "show", question_id, "--all"],
        None,
        0,
    );
    assert_eq!(all["cited_by"].as_array().unwrap().len(), 23);
    assert!(all.get("cited_by_argv").is_none());
}
