//! `NOUN list` and `search` page their output (bn-1u83): the count comes
//! first, `--limit` and `--offset` move through the records, and the JSON
//! says how many records the page left out.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:pager";

fn invoke(cwd: &Path, args: &[&str], stdin: Option<&Value>, exit: i32) -> String {
    let mut command = Command::new(env!("CARGO_BIN_EXE_investigation"));
    command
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
        });
    let mut process = command.spawn().unwrap();
    if let Some(stdin) = stdin {
        let mut pipe = process.stdin.take().unwrap();
        pipe.write_all(&serde_json::to_vec(stdin).unwrap()).unwrap();
    }
    let output = process.wait_with_output().unwrap();
    let stdout = String::from_utf8(output.stdout).unwrap();
    assert_eq!(output.status.code(), Some(exit), "{args:?}\n{stdout}");
    stdout
}

fn json_of(cwd: &Path, args: &[&str]) -> Value {
    let mut argv = args.to_vec();
    argv.push("--json");
    let stdout = invoke(cwd, &argv, None, 0);
    serde_json::from_str(&stdout).expect(&stdout)
}

fn text(cwd: &Path, args: &[&str]) -> String {
    invoke(cwd, args, None, 0)
}

/// A workspace with one case holding `count` observations that all mention
/// "pool".
fn case_with_observations(count: usize) -> (tempfile::TempDir, PathBuf) {
    let temporary = tempfile::tempdir().unwrap();
    let root = temporary.path().to_path_buf();
    json_of(&root, &["init", ".", "--no-vault"]);
    let config = root.join("investigation.toml");
    fs::write(
        &config,
        fs::read_to_string(&config)
            .unwrap()
            .replace("import_roots = []", "import_roots = [\".\"]"),
    )
    .unwrap();
    fs::write(root.join("a.log"), "pool\n").unwrap();
    let start = json_of(
        &root,
        &[
            "start",
            "Why did the pool stall?",
            "--attach",
            "a.log",
            "--command-id",
            "start-1",
            "--actor",
            ACTOR,
        ],
    );
    let case = start["created"][0]["id"].as_str().unwrap().to_owned();
    let derivative = start["items"][0]["derivative_id"].clone();
    let digest = start["items"][0]["digest"].clone();
    let selector = json!({"schema_version":"inv.selector.v1","artifact_digest":digest,
        "selector":{"type":"text_lines","start_line":1,"end_line":1,"encoding":"utf-8","parser_version":"inv.text.utf8.v1"}});
    let operations: Vec<Value> = (0..count)
        .map(|index| {
            json!({"op":"observation.add","payload":{
                "value":{"kind":"text","statement":format!("pool reading {index}")},
                "basis":{"kind":"source","artifact_ref":{"id":derivative,"revision":1},"selector":selector,
                    "text_quote":{"exact":"pool"}},
                "validity":"valid","quality":[],"limitations":[],"evidence_kind":"observational","variables_changed":[]
            }})
        })
        .collect();
    let command = json!({"schema_version":"inv.command.v1","command_id":"many",
        "case_id":case,"actor":ACTOR,"preconditions":[],"operations":operations});
    let stdout = invoke(
        &root,
        &["record", "--input", "-", "--json"],
        Some(&command),
        0,
    );
    let recorded: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        recorded["created"].as_array().unwrap().len(),
        count,
        "{stdout}"
    );
    (temporary, root)
}

fn ids(list: &Value) -> Vec<String> {
    list["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| record["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn a_list_opens_with_its_count_and_stops_at_the_default_limit() {
    let (_keep, root) = case_with_observations(55);
    let out = text(&root, &["observation", "list"]);
    let mut lines = out.lines();
    assert_eq!(
        lines.next().unwrap(),
        "observations 1-50 of 55; next page: --offset 50"
    );
    assert_eq!(
        lines
            .filter(|line| line.starts_with("obs-") || line.contains("title"))
            .count(),
        50,
        "{out}"
    );

    let all = json_of(&root, &["observation", "list"]);
    assert_eq!(all["total"], 55);
    assert_eq!(all["offset"], 0);
    assert_eq!(all["limit"], 50);
    assert_eq!(all["omitted_results"], 5);
    assert_eq!(all["records"].as_array().unwrap().len(), 50);
    assert!(all["case"].is_string());
}

#[test]
fn limit_and_offset_page_across_the_boundary() {
    let (_keep, root) = case_with_observations(55);
    let full = json_of(&root, &["observation", "list", "--limit", "500"]);
    assert_eq!(full["omitted_results"], 0);
    let everything = ids(&full);
    assert_eq!(everything.len(), 55);

    let second = json_of(&root, &["observation", "list", "--offset", "50"]);
    assert_eq!(ids(&second), everything[50..]);
    assert_eq!(second["omitted_results"], 0);
    let out = text(&root, &["observation", "list", "--offset", "50"]);
    assert_eq!(out.lines().next().unwrap(), "observations 51-55 of 55");

    let middle = json_of(
        &root,
        &["observation", "list", "--limit", "10", "--offset", "48"],
    );
    assert_eq!(ids(&middle), everything[48..]);
    assert_eq!(middle["omitted_results"], 0);
    let out = text(
        &root,
        &["observation", "list", "--limit", "10", "--offset", "40"],
    );
    assert_eq!(
        out.lines().next().unwrap(),
        "observations 41-50 of 55; next page: --offset 50"
    );
}

#[test]
fn an_offset_past_the_end_says_so_and_a_bad_limit_is_refused() {
    let (_keep, root) = case_with_observations(3);
    let out = text(&root, &["observation", "list", "--offset", "9"]);
    assert_eq!(
        out.lines().next().unwrap(),
        "observations 0 of 3; offset 9 is past the last one"
    );
    let past = json_of(&root, &["observation", "list", "--offset", "9"]);
    assert_eq!(past["total"], 3);
    assert_eq!(past["records"].as_array().unwrap().len(), 0);
    assert_eq!(past["omitted_results"], 0);

    invoke(&root, &["observation", "list", "--limit", "0"], None, 2);
    invoke(&root, &["observation", "list", "--limit", "501"], None, 2);
}

#[test]
fn an_empty_list_keeps_its_one_line() {
    let (_keep, root) = case_with_observations(1);
    let out = text(&root, &["hypothesis", "list"]);
    assert!(out.contains("no hypotheses yet"), "{out}");
    let json = json_of(&root, &["hypothesis", "list"]);
    assert_eq!(json["total"], 0);
}

#[test]
fn search_offset_keeps_absolute_positions_and_counts_what_remains() {
    let (_keep, root) = case_with_observations(30);
    let first = json_of(&root, &["search", "pool", "--limit", "5"]);
    // The 30 observations and the source's own line all match.
    let total = first["counts"]["matching_records"].as_u64().unwrap();
    assert!(total >= 30);
    assert_eq!(first["offset"], 0);
    assert_eq!(first["omitted_results"], total - 5);
    let all = json_of(&root, &["search", "pool", "--limit", "100"]);
    let all_ids: Vec<&str> = all["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| result["id"].as_str().unwrap())
        .collect();

    let page = json_of(&root, &["search", "pool", "--offset", "20", "--limit", "5"]);
    assert_eq!(page["offset"], 20);
    assert_eq!(page["counts"]["results"], 5);
    assert_eq!(page["counts"]["matching_records"], total);
    assert_eq!(page["omitted_results"], total - 25);
    let results = page["results"].as_array().unwrap();
    for (index, result) in results.iter().enumerate() {
        assert_eq!(result["relevance"]["position"], 21 + index);
        assert_eq!(result["id"], all_ids[20 + index]);
    }

    let out = text(&root, &["search", "pool", "--offset", "20", "--limit", "5"]);
    let header = out.lines().next().unwrap();
    assert!(
        header.starts_with(&format!("21-25 of {total} matching record(s)"))
            && header.ends_with("; next page: --offset 25"),
        "{header}"
    );
    assert!(out.contains("\n21. "), "{out}");

    let last = text(
        &root,
        &[
            "search",
            "pool",
            "--offset",
            &(total - 5).to_string(),
            "--limit",
            "5",
        ],
    );
    assert!(
        !last.lines().next().unwrap().contains("next page"),
        "{last}"
    );
    let past = json_of(&root, &["search", "pool", "--offset", "40"]);
    assert_eq!(past["counts"]["results"], 0);
    assert_eq!(past["omitted_results"], 0);
}
