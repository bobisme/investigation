//! bn-1s0p: a proposed Decision is reviewed with the answer, in one pass.
//!
//! In close6, four architecture runs stayed open because reviewers reviewed
//! the conclusion and nobody reviewed the proposed Decision. A Decision adds
//! a choice (its option, criteria and comparisons) that a review of the
//! conclusion does not check, so it is still accepted only on a review of its
//! own; the reviewer is now told. `next`'s independent route names every
//! answer awaiting a review by someone other than its author, with one
//! `review submit` each; `brief` lists them (`awaiting_review`); and a review
//! of one names the others in its receipt. The review grounds ask whether a
//! hedge or a kept-open rival contradicts a recorded intervention result.
//!
//! The same close6 run (1204 r0008) refused the closer's decision review with
//! "read-set revision conflict on q-1xq (expected 1, actual 2)": an option
//! named the question at revision 1, and resolving the question made
//! revision 2. An option relies on what the question asks, not on its
//! answer (ADR 0030, rules version 9); the review closure now reads it so.
//! `cargo test --test decision_review_together -- --nocapture` logs every
//! command.

use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";
const REVIEWER: &str = "agent:reviewer";

const NOTE: &str = "\
Option A, plain CSV, is readable without vendor software.
Option B, Lattice 2, is readable without vendor software and fits in 3 TB.
Option C, the vendor format, needs the vendor reader to open.
";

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
    let code = output.status.code().unwrap_or(-1);
    let stdout = String::from_utf8(output.stdout).unwrap();
    let stderr = String::from_utf8(output.stderr).unwrap();
    println!("$ investigation {}", args.join(" "));
    println!("  exit {code}");
    for line in stdout.lines().chain(stderr.lines()) {
        println!("    {line}");
    }
    (code, stdout, stderr)
}

/// A command as `actor`: exit code and stdout and stderr together.
fn inv(cwd: &Path, actor: &str, words: &[&str]) -> (i32, String) {
    let all = [&["--workspace", "casework", "--actor", actor], words].concat();
    let (code, stdout, stderr) = run(cwd, &all, None);
    (code, format!("{stdout}{stderr}"))
}

fn json(cwd: &Path, actor: &str, words: &[&str], stdin: Option<&str>) -> Value {
    let all = [
        &[
            "--workspace",
            "casework",
            "--actor",
            actor,
            "--format",
            "json",
        ],
        words,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &all, stdin);
    assert_eq!(code, 0, "{all:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

/// The archive choice: three options against one hard criterion, a
/// candidate conclusion that confirms B, and a proposed Decision that
/// selects B, all by the investigator. Returns the batch labels' IDs, with
/// `q` the question and `d` the decision.
fn choice(cwd: &Path) -> BTreeMap<String, String> {
    std::fs::write(cwd.join("note.txt"), NOTE).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "Which archive format should we use?",
            "--attach",
            "./note.txt",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let source = json(cwd, ACTOR, &["source", "list"], None)["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let receipt = json(
        cwd,
        ACTOR,
        &["batch", "-"],
        Some(&format!(
            "\
o1: observation add 'A is readable without vendor software' --source {source} --lines 1
o2: observation add 'B is readable without vendor software and fits' --source {source} --lines 2
o3: observation add 'C needs the vendor reader' --source {source} --lines 3
k1: option criterion 'No vendor software' --kind hard --threshold 'Readable without vendor software'
p1: option add 'Option A, plain CSV'
p2: option add 'Option B, Lattice 2'
p3: option add 'Option C, vendor format'
option compare @p1 --criterion @k1 --outcome meets --reason 'Plain text' --evidence @o1
option compare @p2 --criterion @k1 --outcome meets --reason 'Open spec' --evidence @o2
option compare @p3 --criterion @k1 --outcome fails --reason 'Vendor reader' --evidence @o3
h1: hypothesis add 'Lattice 2 is the best format' --falsifier 'B fails a read test'
assessment add @h1 --relation supports --evidence @o2 --reason 'Readable and fits'
c1: conclusion add 'Lattice 2 meets every hard criterion and fits' --support @o2 --support @o3 --scope 'This note' --caveat 'One note' --confirms @h1 --would-change 'B fails a read test'
option dispose @p3 --lifecycle ruled_out --criterion @k1 --reason 'Needs the vendor reader'
option dispose @p1 --lifecycle eligible --reason 'Meets the hard criterion but is larger'
d: decision propose @p2 --consequence 'Archive in Lattice 2' --reopen-trigger 'B fails a read test' --alternative @p1 --alternative @p3
"
        )),
    );
    let mut ids: BTreeMap<String, String> = receipt["items"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(name, id)| (name.clone(), id.as_str().unwrap().to_owned()))
        .collect();
    let questions = json(cwd, ACTOR, &["question", "list"], None);
    ids.insert(
        "q".into(),
        questions["records"][0]["id"].as_str().unwrap().to_owned(),
    );
    ids
}

fn refs(value: &Value) -> Vec<String> {
    value
        .as_array()
        .into_iter()
        .flatten()
        .map(|reference| reference["id"].as_str().unwrap().to_owned())
        .collect()
}

/// The review routes of the finishing step about `answer`.
fn routes_for(next: &Value, answer: &str) -> Value {
    next["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["subject_refs"][0]["id"] == answer && step["review_routes"].is_object())
        .map(|step| step["review_routes"].clone())
        .unwrap_or_else(|| panic!("no routed step for {answer}: {next:#}"))
}

/// The `review submit` subjects of a route's commands, in order.
fn reviewed_by_route(route: &Value) -> Vec<String> {
    route["commands"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|command| {
            let args: Vec<&str> = command["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|word| word.as_str().unwrap())
                .collect();
            let at = args
                .windows(2)
                .position(|pair| pair == ["review", "submit"])?;
            Some(args[at + 2].to_owned())
        })
        .collect()
}

#[test]
fn one_handoff_reviews_the_answer_and_the_proposed_decision() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let ids = choice(cwd);
    let (conclusion, decision) = (ids["c1"].as_str(), ids["d"].as_str());

    // next: each answer's independent route reviews both, its own first.
    let next = json(cwd, ACTOR, &["next"], None);
    let of_conclusion = routes_for(&next, conclusion);
    assert_eq!(refs(&of_conclusion["also_review"]), [decision]);
    assert_eq!(
        reviewed_by_route(&of_conclusion["independent"]),
        [conclusion, decision]
    );
    let summary = of_conclusion["summary"].as_str().unwrap();
    assert!(
        summary.contains(&format!(
            "{decision} also awaits a review by someone other than its author; hand them to the same reviewer in one pass"
        )),
        "{summary}"
    );
    let purpose = of_conclusion["independent"]["commands"][2]["purpose"]
        .as_str()
        .unwrap();
    assert!(
        purpose.contains("a Decision adds a choice (its option, criteria and comparisons)"),
        "{purpose}"
    );
    let of_decision = routes_for(&next, decision);
    assert_eq!(refs(&of_decision["also_review"]), [conclusion]);
    assert_eq!(
        reviewed_by_route(&of_decision["independent"]),
        [decision, conclusion]
    );
    // The self-review route is unchanged: one answer, the author's own.
    assert_eq!(
        reviewed_by_route(&of_conclusion["self_review"]),
        [conclusion]
    );
    let (code, text) = inv(cwd, ACTOR, &["next"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains(&format!(
            "--actor REVIEWER review submit {decision} --verdict VERDICT --method TEXT --isolation fresh_context_unblinded"
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "In the same pass, the other reviewer reviews {decision} too"
        )),
        "{text}"
    );

    // brief: what the reviewer is to review, and the review grounds.
    let brief = json(cwd, REVIEWER, &["brief"], None);
    assert_eq!(
        refs(&brief["awaiting_review"]["answer_refs"]),
        [conclusion, decision]
    );
    assert!(
        brief["review_grounds"]
            .as_str()
            .is_some_and(|grounds| grounds.contains("recorded intervention result")),
        "{brief:#}"
    );
    let (code, text) = inv(cwd, REVIEWER, &["brief"]);
    assert_eq!(code, 0, "{text}");
    assert!(
        text.lines()
            .any(|line| line.starts_with("awaiting_review  ")
                && line.contains(conclusion)
                && line.contains(decision)
                && line.contains("a Decision adds a choice")),
        "{text}"
    );

    // The review dry run asks the intervention question.
    let (code, text) = inv(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            conclusion,
            "--verdict",
            "supports",
            "--method",
            "Re-read the note",
            "--isolation",
            "fresh_context_unblinded",
            "--dry-run",
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains(
            "does a hedge or a rival kept open contradict a recorded intervention result"
        ),
        "{text}"
    );

    // A review of the conclusion names the decision in its receipt, with the
    // reviewer's own command.
    let (code, text) = inv(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            conclusion,
            "--verdict",
            "supports",
            "--method",
            "Re-read the note",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains(&format!(
            "{decision} also awaits a review by someone other than its author. A Decision adds a choice"
        )),
        "{text}"
    );
    assert!(
        text.contains(&format!(
            "--actor {REVIEWER} review submit {decision} --verdict VERDICT"
        )),
        "{text}"
    );

    // Once the reviewer has reviewed the decision too, nothing is left to name.
    let (code, text) = inv(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            decision,
            "--verdict",
            "supports",
            "--method",
            "Checked the choice against the comparisons",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("also awaits"), "{text}");
    let brief = json(cwd, REVIEWER, &["brief"], None);
    assert!(brief.get("awaiting_review").is_none(), "{brief:#}");
}

#[test]
fn a_lone_conclusion_names_no_other_answer() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(cwd.join("note.txt"), NOTE).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "Is C readable?",
            "--attach",
            "./note.txt",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let source = json(cwd, ACTOR, &["source", "list"], None)["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let receipt = json(
        cwd,
        ACTOR,
        &["batch", "-"],
        Some(&format!(
            "\
o3: observation add 'C needs the vendor reader' --source {source} --lines 3
c1: conclusion add 'C needs the vendor reader' --support @o3 --scope 'This note' --caveat 'One note' --would-change 'A reader without the vendor'
"
        )),
    );
    let conclusion = receipt["items"]["c1"].as_str().unwrap();
    let next = json(cwd, ACTOR, &["next"], None);
    let routes = routes_for(&next, conclusion);
    assert!(routes.get("also_review").is_none(), "{routes:#}");
    assert_eq!(reviewed_by_route(&routes["independent"]), [conclusion]);
    let brief = json(cwd, REVIEWER, &["brief"], None);
    assert!(brief.get("awaiting_review").is_none(), "{brief:#}");
}

/// close6 1204 r0008: the options name the question at revision 1, and the
/// question is resolved (revision 2) before the decision is reviewed.
#[test]
fn resolving_the_question_does_not_refuse_the_decision_review() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let ids = choice(cwd);
    let (conclusion, decision, question) =
        (ids["c1"].as_str(), ids["d"].as_str(), ids["q"].as_str());
    let (code, text) = inv(cwd, ACTOR, &["conclusion", "request-review", conclusion]);
    assert_eq!(code, 0, "{text}");
    let review = json(
        cwd,
        ACTOR,
        &[
            "review",
            "submit",
            conclusion,
            "--verdict",
            "supports",
            "--method",
            "Re-read the note",
            "--isolation",
            "same_session_self_review",
        ],
        None,
    )["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let (code, text) = inv(
        cwd,
        ACTOR,
        &["conclusion", "validate", conclusion, "--review", &review],
    );
    assert_eq!(code, 0, "{text}");
    let (code, text) = inv(
        cwd,
        ACTOR,
        &[
            "question",
            "resolve",
            question,
            "--answer",
            "Lattice 2",
            "--evidence",
            conclusion,
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert!(text.contains(&format!("{question}  revision 2")), "{text}");

    // The options still name the question at revision 1.
    let option = json(cwd, ACTOR, &["show", &ids["p2"], "--depth", "full"], None);
    assert_eq!(
        option["record"]["body"]["question_ref"]["revision"], 1,
        "{option:#}"
    );
    let (code, text) = inv(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            decision,
            "--verdict",
            "supports",
            "--method",
            "Checked the choice against the comparisons",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(code, 0, "{text}");
    assert!(!text.contains("read-set revision conflict"), "{text}");
    let packet = json(cwd, REVIEWER, &["review", "packet", decision], None);
    let read_set = refs(&packet["review_basis"]["read_set"]);
    assert!(read_set.iter().any(|id| id == question), "{packet:#}");
}
