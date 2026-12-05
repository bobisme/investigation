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

/// A case with two observations: one a hypothesis's assessment cites, one
/// nothing cites. Returns (workspace, question, cited, uncited).
fn threaded_case() -> (tempfile::TempDir, PathBuf, String, String, String) {
    let (keep, root) = case_with_observations(2);
    let listed = json_of(&root, &["observation", "list"]);
    let (cited, uncited) = (ids(&listed)[0].clone(), ids(&listed)[1].clone());
    let case = listed["case"].as_str().unwrap().to_owned();
    let record = |key: &str, operations: Value| -> Value {
        let command = json!({"schema_version":"inv.command.v1","command_id":key,
            "case_id":case,"actor":ACTOR,"preconditions":[],"operations":operations});
        let stdout = invoke(
            &root,
            &["record", "--input", "-", "--json"],
            Some(&command),
            0,
        );
        serde_json::from_str(&stdout).expect(&stdout)
    };
    let question = record(
        "q",
        json!([{"op":"question.create","payload":{"importance":"normal","wording":"Which pool setting stalled?"}}]),
    )["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let hypothesis = record(
        "h",
        json!([{"op":"hypothesis.create","payload":{
            "question_ref":{"id":question,"revision":1},"statement":"The pool is too small.",
            "applicability":"Peak load","assumption_refs":[],"possible_falsifiers":["idle pool"],"rival_refs":[]}}]),
    )["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    record(
        "a",
        json!([{"op":"assessment.add","payload":{
            "subject_ref":{"id":hypothesis,"revision":1},
            "evidence_refs":[{"id":cited,"revision":1}],"relation":"supports",
            "rationale":"The pool log shows exhaustion."}}]),
    );
    (keep, root, question, cited, uncited)
}

#[test]
fn list_under_keeps_the_thread_and_counts_what_it_leaves_out() {
    let (_keep, root, question, cited, uncited) = threaded_case();
    let out = text(&root, &["observation", "list", "--under", &question]);
    let mut lines = out.lines();
    assert_eq!(
        lines.next().unwrap(),
        format!(
            "observations 1-1 of 1 under {question} title [authored_data]: \"Which pool setting stalled?\"; 1 more in the case, 1 of them linked to no record"
        )
    );
    assert!(out.contains(&cited) && !out.contains(&uncited), "{out}");

    let json = json_of(&root, &["observation", "list", "--under", &question]);
    assert_eq!(ids(&json), std::slice::from_ref(&cited));
    assert_eq!(json["total"], 1);
    assert_eq!(json["under"]["root"], question.as_str());
    assert_eq!(json["under"]["root_title"], "Which pool setting stalled?");
    assert_eq!(json["under"]["root_kind"], "q");
    assert_eq!(json["under"]["outside_scope"], 1);
    assert_eq!(json["under"]["unlinked"], 1);
    assert!(json["under"]["records_in_thread"].as_u64().unwrap() >= 4);

    // A unique prefix resolves, and a record in the thread roots it too.
    let by_prefix = json_of(&root, &["observation", "list", "--under", &question[..4]]);
    assert_eq!(ids(&by_prefix), std::slice::from_ref(&cited));
    let from_observation = json_of(&root, &["observation", "list", "--under", &cited]);
    assert_eq!(ids(&from_observation), [cited]);

    // Paging applies within the scope; a kind with no record in it says so.
    let past = text(
        &root,
        &["observation", "list", "--under", &question, "--offset", "5"],
    );
    assert!(
        past.starts_with("observations 0 of 1 under")
            && past.contains("; offset 5 is past the last one"),
        "{past}"
    );
    let none = text(&root, &["conclusion", "list", "--under", &question]);
    assert_eq!(
        none.lines().next().unwrap(),
        format!(
            "conclusions 0 of 0 under {question} title [authored_data]: \"Which pool setting stalled?\""
        )
    );
}

#[test]
fn an_unknown_under_id_is_refused_and_search_under_refuses_all_cases() {
    let (_keep, root, question, _cited, _uncited) = threaded_case();
    let refused = invoke(
        &root,
        &["observation", "list", "--under", "q-zzzz", "--json"],
        None,
        3,
    );
    assert!(
        refused.contains("--under") && refused.contains("question list"),
        "{refused}"
    );
    let json = invoke(
        &root,
        &["search", "pool", "--under", "q-zzzz", "--json"],
        None,
        3,
    );
    assert!(json.contains("UNKNOWN_REFERENCE"), "{json}");
    invoke(
        &root,
        &["search", "pool", "--under", &question, "--all-cases"],
        None,
        2,
    );
}

#[test]
fn search_under_drops_matches_outside_the_thread_before_paging() {
    let (_keep, root, question, cited, uncited) = threaded_case();
    let all = json_of(&root, &["search", "pool"]);
    let total = all["counts"]["matching_records"].as_u64().unwrap();
    let scoped = json_of(&root, &["search", "pool", "--under", &question]);
    let found: Vec<&str> = scoped["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| result["id"].as_str().unwrap())
        .collect();
    assert!(
        found.contains(&cited.as_str()) && !found.contains(&uncited.as_str()),
        "{found:?}"
    );
    let inside = scoped["counts"]["matching_records"].as_u64().unwrap();
    assert_eq!(scoped["under"]["matches_outside"], total - inside);
    assert!(inside < total);
    assert_eq!(scoped["under"]["root"], question.as_str());
    assert_eq!(scoped["omitted_results"], 0);

    let out = text(&root, &["search", "pool", "--under", &question]);
    let header = out.lines().next().unwrap();
    assert!(
        header.contains(&format!(
            " under {question} title [authored_data]: \"Which pool setting stalled?\"; {} more matches outside it",
            total - inside
        )),
        "{header}"
    );
    // Positions start at 1 within the scope.
    assert!(out.contains("\n1. "), "{out}");
}

fn refusal(root: &Path, under: &str, exit: i32) -> Value {
    let stdout = invoke(
        root,
        &["observation", "list", "--under", under, "--json"],
        None,
        exit,
    );
    serde_json::from_str(&stdout).expect(&stdout)
}

#[test]
fn an_unresolved_under_value_lists_the_questions_its_words_match() {
    let (_keep, root, question, _cited, _uncited) = threaded_case();
    let case = json_of(&root, &["observation", "list"])["case"]
        .as_str()
        .unwrap()
        .to_owned();

    // A trial-name style value that appears in one question's text.
    let one = refusal(&root, "pool-setting", 2);
    assert_eq!(one["error"]["code"], "INVALID_INPUT");
    let message = one["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(&format!(
            "{question}  title [authored_data]: \"Which pool setting stalled?\""
        )),
        "{message}"
    );
    assert!(
        message.contains("Pass one of these IDs to --under."),
        "{message}"
    );
    assert_eq!(one["error"]["actual"]["matching_questions"], 1);
    assert_eq!(
        one["error"]["actual"]["candidates"][0]["id"],
        question.as_str()
    );
    let argv = one["error"]["repair"]["argv"].as_array().unwrap();
    let tail: Vec<&str> = argv
        .iter()
        .map(|word| word.as_str().unwrap())
        .rev()
        .take(4)
        .collect();
    assert_eq!(tail, [question.as_str(), "--under", "list", "observation"]);

    // A valid-shaped ID that names nothing, and a malformed one with no match.
    let invented = refusal(&root, "q-1su", 3);
    assert_eq!(invented["error"]["code"], "UNKNOWN_REFERENCE");
    let message = invented["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("No question's text matches") && message.contains("question list"),
        "{message}"
    );
    assert!(
        !message.contains(&question) && !message.contains(&case),
        "{message}"
    );
    assert!(invented["error"].get("actual").is_none());
    let malformed = refusal(&root, "no such words", 2);
    assert_eq!(malformed["error"]["code"], "INVALID_INPUT");
    let message = malformed["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("such as q-XXX") && !message.contains(&question),
        "{message}"
    );
}

#[test]
fn more_than_five_matching_questions_are_counted_and_cut() {
    let (_keep, root, _question, _cited, _uncited) = threaded_case();
    let case = json_of(&root, &["observation", "list"])["case"]
        .as_str()
        .unwrap()
        .to_owned();
    let operations: Vec<Value> = (0..7)
        .map(|index| json!({"op":"question.create","payload":{"importance":"normal","wording":format!("Does gauge {index} read the pool?")}}))
        .collect();
    let command = json!({"schema_version":"inv.command.v1","command_id":"many-q",
        "case_id":case,"actor":ACTOR,"preconditions":[],"operations":operations});
    invoke(
        &root,
        &["record", "--input", "-", "--json"],
        Some(&command),
        0,
    );

    let refused = refusal(&root, "gauge", 2);
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains("7 questions match those words; the first 5:"),
        "{message}"
    );
    assert_eq!(message.matches("\nq-").count(), 5, "{message}");
    assert_eq!(refused["error"]["actual"]["matching_questions"], 7);
    assert!(refused["error"].get("repair").is_none(), "{refused}");
    assert_eq!(
        refused["error"]["actual"]["candidates"]
            .as_array()
            .unwrap()
            .len(),
        5
    );
}

/// `hypothesis list` shows how the evidence stands (bn-3jbt): the current
/// assessments on each hypothesis by relation, one line per hypothesis; a
/// superseded assessment is not counted; `--unassessed` and `--newest` find
/// the hypotheses an agent must decide about.
#[test]
fn hypothesis_list_counts_current_assessments_by_relation() {
    let (_keep, root) = case_with_observations(2);
    let observations = ids(&json_of(&root, &["observation", "list"]));
    let add = |statement: &str| {
        let receipt = json_of(&root, &["--actor", ACTOR, "hypothesis", "add", statement]);
        receipt["created"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|created| created["id"].as_str())
            .find(|id| id.starts_with("hyp-"))
            .unwrap()
            .to_owned()
    };
    let (first, second, third) = (add("The pool leaked"), add("A timeout fired"), add("Load"));
    let weigh = |hypothesis: &str, relation: &str, observation: &str| {
        let receipt = json_of(
            &root,
            &[
                "--actor",
                ACTOR,
                "assessment",
                "add",
                hypothesis,
                "--relation",
                relation,
                "--evidence",
                observation,
                "--reason",
                "The reading bears on it",
            ],
        );
        receipt["created"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|created| created["id"].as_str())
            .find(|id| id.starts_with("assess-"))
            .unwrap()
            .to_owned()
    };
    weigh(&first, "supports", &observations[0]);
    weigh(&first, "contradicts", &observations[1]);
    let replaced = weigh(&first, "non_diagnostic", &observations[0]);
    weigh(&second, "supports", &observations[0]);
    json_of(
        &root,
        &[
            "--actor",
            ACTOR,
            "assessment",
            "supersede",
            &replaced,
            "--relation",
            "supports",
            "--evidence",
            &observations[1],
            "--reason",
            "On a second reading it supports",
        ],
    );

    let list = json_of(&root, &["hypothesis", "list"]);
    let row = |id: &str| {
        list["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|record| record["id"] == id)
            .unwrap_or_else(|| panic!("{id} in {list}"))["assessments"]
            .clone()
    };
    // The superseded non_diagnostic assessment is gone; its replacement counts.
    assert_eq!(
        row(&first),
        json!({"total":3,"supports":2,"contradicts":1,"non_diagnostic":0,"inconclusive":0})
    );
    assert_eq!(row(&second)["total"], 1);
    assert_eq!(row(&third)["total"], 0);

    let out = text(&root, &["hypothesis", "list"]);
    let line_of = |id: &str| {
        out.lines()
            .find(|line| line.starts_with(id))
            .unwrap()
            .to_owned()
    };
    assert!(
        line_of(&first).contains("assessed 3 (supports 2, contradicts 1)"),
        "{out}"
    );
    assert!(
        line_of(&second).contains("assessed 1 (supports 1)"),
        "{out}"
    );
    assert!(line_of(&third).contains("assessed 0"), "{out}");

    let unassessed = json_of(&root, &["hypothesis", "list", "--unassessed"]);
    assert_eq!(ids(&unassessed), std::slice::from_ref(&third));
    assert_eq!(unassessed["total"], 1);
    let newest = json_of(&root, &["hypothesis", "list", "--newest", "--limit", "2"]);
    assert_eq!(ids(&newest), [third, second]);
    // Other lists take --newest but not --unassessed.
    invoke(&root, &["observation", "list", "--unassessed"], None, 2);
    let observations_newest = json_of(&root, &["observation", "list", "--newest"]);
    assert_eq!(ids(&observations_newest)[0], observations[1]);
}
