//! `search WORDS --under ID` ranks the thread by any word when no record has
//! every word (bn-nax4, ADR 0036 item 2).

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:any-word";

fn invoke(cwd: &Path, args: &[&str], stdin: Option<&Value>, exit: i32) -> String {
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

struct Fixture {
    _keep: tempfile::TempDir,
    root: PathBuf,
    case: String,
    question: String,
    derivative: Value,
    digest: Value,
    keys: u32,
}

impl Fixture {
    fn new() -> Self {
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
        fs::write(root.join("a.log"), "log entry\n").unwrap();
        let start = json_of(
            &root,
            &[
                "start",
                "Which scheduler setting misbehaved?",
                "--attach",
                "a.log",
                "--command-id",
                "start-1",
                "--actor",
                ACTOR,
            ],
        );
        let mut fixture = Self {
            case: start["created"][0]["id"].as_str().unwrap().to_owned(),
            question: String::new(),
            derivative: start["items"][0]["derivative_id"].clone(),
            digest: start["items"][0]["digest"].clone(),
            keys: 0,
            root,
            _keep: temporary,
        };
        fixture.question = fixture.record(json!([{"op":"question.create","payload":
            {"importance":"normal","wording":"Which timer misbehaved?"}}]))["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        fixture
    }

    fn record(&mut self, operations: Value) -> Value {
        self.keys += 1;
        let command = json!({"schema_version":"inv.command.v1","command_id":format!("k-{}", self.keys),
            "case_id":self.case,"actor":ACTOR,"preconditions":[],"operations":operations});
        let stdout = invoke(
            &self.root,
            &["record", "--input", "-", "--json"],
            Some(&command),
            0,
        );
        serde_json::from_str(&stdout).expect(&stdout)
    }

    /// An observation whose statement is `statement`; its quote is always `log entry`.
    fn observe(&mut self, statement: &str) -> String {
        let selector = json!({"schema_version":"inv.selector.v1","artifact_digest":self.digest,
            "selector":{"type":"text_lines","start_line":1,"end_line":1,"encoding":"utf-8","parser_version":"inv.text.utf8.v1"}});
        let operations = json!([{"op":"observation.add","payload":{
            "value":{"kind":"text","statement":statement},
            "basis":{"kind":"source","artifact_ref":{"id":self.derivative,"revision":1},"selector":selector,
                "text_quote":{"exact":"log entry"}},
            "validity":"valid","quality":[],"limitations":[],"evidence_kind":"observational","variables_changed":[]
        }}]);
        self.record(operations)["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned()
    }

    /// A hypothesis under the question and an assessment citing `cited`.
    fn thread(&mut self, cited: &[&str]) {
        let hypothesis = self.record(json!([{"op":"hypothesis.create","payload":{
            "question_ref":{"id":self.question,"revision":1},"statement":"The scheduler is too slow.",
            "applicability":"Peak load","assumption_refs":[],"possible_falsifiers":["idle"],"rival_refs":[]}}]))
            ["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        let evidence: Vec<Value> = cited
            .iter()
            .map(|id| json!({"id":id,"revision":1}))
            .collect();
        self.record(json!([{"op":"assessment.add","payload":{
            "subject_ref":{"id":hypothesis,"revision":1},
            "evidence_refs":evidence,"relation":"supports",
            "rationale":"Reads as support."}}]));
    }

    fn search(&self, args: &[&str]) -> Value {
        let mut argv = vec!["search"];
        argv.extend_from_slice(args);
        json_of(&self.root, &argv)
    }

    fn text(&self, args: &[&str]) -> String {
        let mut argv = vec!["search"];
        argv.extend_from_slice(args);
        invoke(&self.root, &argv, None, 0)
    }
}

fn ids(search: &Value) -> Vec<String> {
    search["results"]
        .as_array()
        .unwrap()
        .iter()
        .map(|result| result["id"].as_str().unwrap().to_owned())
        .collect()
}

/// Observations: `both` has the words in two fields (clock in the statement,
/// log in the quote), `twice` repeats clock, `quote_only` has only log.
struct Cast {
    both: String,
    twice: String,
    quote_only: String,
    outside: String,
}

fn cast() -> (Fixture, Cast) {
    let mut fixture = Fixture::new();
    let both = fixture.observe("The clock drifted five seconds");
    let twice = fixture.observe("The clock drifted and the clock slipped again");
    let quote_only = fixture.observe("Rotation happened nightly");
    let outside = fixture.observe("An unrelated clock reading");
    fixture.thread(&[&both, &twice, &quote_only]);
    (
        fixture,
        Cast {
            both,
            twice,
            quote_only,
            outside,
        },
    )
}

#[test]
fn a_paraphrase_falls_back_to_any_word_and_ranks_the_best_record_first() {
    let (fixture, cast) = cast();
    let question = fixture.question.clone();
    let found = fixture.search(&["clock", "log", "--under", &question]);
    assert_eq!(found["ranking"], "any_word", "{found}");
    assert_eq!(found["counts"]["matching_records"], 0);
    let ranked = ids(&found);
    assert_eq!(found["counts"]["any_word_matches"], ranked.len());
    assert!(
        ranked.contains(&cast.both) && ranked.contains(&cast.twice),
        "{ranked:?}"
    );
    assert!(ranked.contains(&cast.quote_only), "{ranked:?}");
    let first = &found["results"][0];
    assert_eq!(first["matched_terms"], json!(["clock", "log"]));
    assert_eq!(first["relevance"]["position"], 1);
    let partial = found["results"]
        .as_array()
        .unwrap()
        .iter()
        .find(|result| result["id"] == cast.quote_only.as_str())
        .unwrap();
    assert_eq!(partial["matched_terms"], json!(["log"]));
    assert!(found.get("hint").is_none());
    // The excerpt of a partial match centres on the word that is there.
    assert!(
        first["matches"]
            .as_array()
            .unwrap()
            .iter()
            .any(|found| found["excerpt"]
                .as_str()
                .unwrap()
                .to_lowercase()
                .contains("clock")),
        "{first}"
    );

    let out = fixture.text(&["clock", "log", "--under", &question]);
    let header = out.lines().next().unwrap();
    assert!(
        header.starts_with(&format!(
            "0 of 0 records have every word under {question} title [authored_data]: \"Which timer misbehaved?\"; "
        )) && header.contains(" in the thread ranked by any word"),
        "{header}"
    );
    assert!(out.contains("\n   matched: clock, log"), "{out}");
    assert!(out.contains("\n   matched: log"), "{out}");
    assert!(out.contains("Search results are pointers, not evidence"));
}

#[test]
fn ranking_puts_more_of_the_words_first() {
    let (fixture, cast) = cast();
    let found = fixture.search(&["clock", "log", "--under", &fixture.question.clone()]);
    let ranked = ids(&found);
    let position = |id: &String| ranked.iter().position(|r| r == id).unwrap();
    assert!(position(&cast.both) < position(&cast.quote_only));
    assert!(position(&cast.twice) < position(&cast.quote_only));
}

#[test]
fn an_all_words_match_means_no_fallback() {
    let (fixture, cast) = cast();
    let question = fixture.question.clone();
    let found = fixture.search(&["clock", "drifted", "--under", &question]);
    assert_eq!(found["ranking"], "all_words");
    assert!(found["counts"].get("any_word_matches").is_none());
    assert_eq!(found["counts"]["matching_records"], 2);
    for result in found["results"].as_array().unwrap() {
        assert!(result.get("matched_terms").is_none());
        assert!(
            result["relevance"]["reason"]
                .as_str()
                .unwrap()
                .starts_with("All 2 query term(s)")
        );
    }
    assert!(ids(&found).contains(&cast.both));
    let out = fixture.text(&["clock", "drifted", "--under", &question]);
    assert!(
        out.starts_with("2 of 2 matching record(s)") && !out.contains("matched:"),
        "{out}"
    );
}

#[test]
fn unscoped_search_never_falls_back() {
    let (fixture, _cast) = cast();
    let found = fixture.search(&["clock", "log"]);
    assert_eq!(found["ranking"], "all_words");
    assert_eq!(found["counts"]["matching_records"], 0);
    assert_eq!(found["results"], json!([]));
    assert!(found["counts"].get("any_word_matches").is_none());
    let out = fixture.text(&["clock", "log"]);
    assert!(out.starts_with("0 of 0 matching record(s)"), "{out}");
}

#[test]
fn a_record_outside_the_thread_never_appears() {
    let (fixture, cast) = cast();
    let found = fixture.search(&["clock", "log", "--under", &fixture.question.clone()]);
    assert!(!ids(&found).contains(&cast.outside));
}

#[test]
fn a_restricted_record_never_appears_without_the_opt_in() {
    let mut fixture = Fixture::new();
    let open = fixture.observe("The clock drifted");
    let secret = fixture.observe("Clock clock clock clock secret");
    fixture.thread(&[&open, &secret]);
    fixture.record(json!([{"op":"classification.raise","payload":{
        "subject_ref":{"id":secret,"revision":1},"level":"restricted","reason":"Private."}}]));
    let question = fixture.question.clone();
    let hidden = fixture.search(&["clock", "log", "--under", &question]);
    assert_eq!(hidden["ranking"], "any_word", "{hidden}");
    assert!(!ids(&hidden).contains(&secret), "{hidden}");
    assert!(ids(&hidden).contains(&open));
    assert!(!hidden.to_string().contains("secret"), "{hidden}");
    let shown = fixture.search(&["clock", "log", "--under", &question, "--include-restricted"]);
    assert!(ids(&shown).contains(&secret), "{shown}");
    assert_eq!(shown["results"][0]["id"], secret.as_str());
}

#[test]
fn paging_keeps_absolute_positions() {
    let (fixture, _cast) = cast();
    let question = fixture.question.clone();
    let all = fixture.search(&["clock", "log", "--under", &question]);
    let total = ids(&all).len();
    assert!(total >= 3);
    let page = fixture.search(&[
        "clock", "log", "--under", &question, "--limit", "1", "--offset", "1",
    ]);
    assert_eq!(page["ranking"], "any_word");
    assert_eq!(ids(&page), vec![ids(&all)[1].clone()]);
    assert_eq!(page["results"][0]["relevance"]["position"], 2);
    assert_eq!(page["omitted_results"], total - 2);
    assert_eq!(page["counts"]["any_word_matches"], total);
    let out = fixture.text(&[
        "clock", "log", "--under", &question, "--limit", "1", "--offset", "1",
    ]);
    assert!(out.lines().next().unwrap().contains("showing 2-2"), "{out}");
    assert!(out.contains("; next page: --offset 2"), "{out}");
}

#[test]
fn equal_scores_keep_record_id_order() {
    let mut fixture = Fixture::new();
    let first = fixture.observe("Timer tick alpha");
    let second = fixture.observe("Timer tick alpha");
    let third = fixture.observe("Timer tick alpha");
    fixture.thread(&[&first, &second, &third]);
    let question = fixture.question.clone();
    let found = fixture.search(&["tick", "zebra", "--under", &question]);
    assert_eq!(found["ranking"], "any_word", "{found}");
    let ranked = ids(&found);
    let mut expected = vec![first, second, third];
    expected.sort();
    assert_eq!(ranked, expected);
    let again = fixture.search(&["tick", "zebra", "--under", &question]);
    assert_eq!(ids(&again), ranked);
}

#[test]
fn no_word_in_the_thread_keeps_todays_output() {
    let (fixture, _cast) = cast();
    let question = fixture.question.clone();
    let found = fixture.search(&["zebra", "giraffe", "--under", &question]);
    assert_eq!(found["ranking"], "all_words");
    assert_eq!(found["results"], json!([]));
    assert_eq!(found["counts"]["matching_records"], 0);
    assert!(found["counts"].get("any_word_matches").is_none());
    let out = fixture.text(&["zebra", "giraffe", "--under", &question]);
    assert!(
        out.starts_with(&format!(
            "0 of 0 matching record(s), 0 source hit(s); restricted material excluded; under {question}"
        )) && !out.contains("ranked by any word"),
        "{out}"
    );
}

fn hint_argv_tail(found: &Value, n: usize) -> Vec<String> {
    let argv: Vec<String> = found["hint"]["argv"]
        .as_array()
        .expect("hint argv")
        .iter()
        .map(|word| word.as_str().unwrap().to_owned())
        .collect();
    argv[argv.len() - n..].to_vec()
}

#[test]
fn an_empty_case_search_points_at_the_one_question_with_the_full_command() {
    let (fixture, _cast) = cast();
    let question = fixture.question.clone();
    let found = fixture.search(&["clock", "log"]);
    assert_eq!(found["results"], json!([]));
    assert!(
        found["hint"]["message"]
            .as_str()
            .unwrap()
            .contains(&format!("--under {question}")),
        "{found}"
    );
    assert_eq!(
        hint_argv_tail(&found, 5),
        ["search", "clock", "log", "--under", question.as_str()]
    );
    let out = fixture.text(&["clock", "log"]);
    assert!(
        out.contains("\nNo record has every word.")
            && out.contains(&format!("search clock log --under {question}")),
        "{out}"
    );
}

#[test]
fn with_several_questions_the_hint_lists_them_and_picks_none() {
    let (mut fixture, _cast) = cast();
    fixture.record(json!([{"op":"question.create","payload":
        {"importance":"normal","wording":"Which disk filled up?"}}]));
    let found = fixture.search(&["clock", "log"]);
    let message = found["hint"]["message"].as_str().unwrap();
    assert!(message.contains("--under QUESTION-ID"), "{message}");
    assert_eq!(hint_argv_tail(&found, 2), ["question", "list"]);
}

#[test]
fn a_scoped_or_cross_case_empty_search_gets_no_under_hint() {
    let (fixture, _cast) = cast();
    let question = fixture.question.clone();
    let scoped = fixture.search(&["zebra", "giraffe", "--under", &question]);
    assert!(scoped.get("hint").is_none(), "{scoped}");
    let everywhere = fixture.search(&["zebra", "giraffe", "--all-cases"]);
    assert!(everywhere.get("hint").is_none(), "{everywhere}");
}

#[test]
fn a_pasted_question_of_many_words_is_accepted_and_ranks_by_any_word() {
    // Before bn-3l05 a query of more than 16 distinct words was refused.
    let (fixture, cast) = cast();
    let question = fixture.question.clone();
    let pasted = "when the nightly job ran which of the records says that the clock \
                  drifted or slipped by several seconds compared with the log";
    let found = fixture.search(&[pasted, "--under", &question]);
    assert_eq!(found["ranking"], "any_word", "{found}");
    let ranked = ids(&found);
    assert!(
        ranked.contains(&cast.both) && ranked.contains(&cast.twice),
        "{ranked:?}"
    );
    assert!(!ranked.contains(&cast.outside), "{ranked:?}");
    // Case-wide, no record has every word: an empty result with the hint, not an error.
    let wide = fixture.search(&[pasted]);
    assert_eq!(wide["results"], json!([]), "{wide}");
    assert!(wide["hint"]["message"].as_str().is_some(), "{wide}");
}
