//! bn-1td4: a write that leaves a decision or conclusion waiting for another
//! actor says so in its last line before `Next:`, and `review queue` lists
//! every such item across the workspace. The flint lead reads only its
//! workers' hand-back reports, so the line starts with `Decision for your
//! lead:` or `Review for your lead:` and gives the one command to run.
//! `cargo test --test review_queue -- --nocapture` shows each command.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const WORKER: &str = "agent:worker";
const LEAD: &str = "agent:lead";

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

/// Text of a command by `actor` in the workspace, with `--case` when given.
fn text(cwd: &Path, actor: &str, case: Option<&str>, words: &[&str]) -> String {
    text_in(cwd, actor, case, words, None)
}

fn text_in(
    cwd: &Path,
    actor: &str,
    case: Option<&str>,
    words: &[&str],
    stdin: Option<&str>,
) -> String {
    let mut all = vec!["--workspace", "casework", "--actor", actor];
    if let Some(case) = case {
        all.extend(["--case", case]);
    }
    all.extend(words);
    let (code, stdout, stderr) = run(cwd, &all, stdin);
    assert_eq!(code, 0, "{all:?}\n{stdout}\n{stderr}");
    stdout
}

fn json(cwd: &Path, actor: &str, case: Option<&str>, words: &[&str], stdin: Option<&str>) -> Value {
    let mut all = vec![
        "--workspace",
        "casework",
        "--actor",
        actor,
        "--format",
        "json",
    ];
    if let Some(case) = case {
        all.extend(["--case", case]);
    }
    all.extend(words);
    let (code, stdout, stderr) = run(cwd, &all, stdin);
    assert_eq!(code, 0, "{all:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

/// The lines of a receipt before its `Next:` line, last first.
fn before_next(receipt: &str) -> Vec<&str> {
    let lines: Vec<&str> = receipt.lines().collect();
    let next = lines
        .iter()
        .rposition(|line| line.starts_with("Next: "))
        .unwrap_or_else(|| panic!("no Next line: {receipt}"));
    lines[..next].iter().rev().copied().collect()
}

/// A new case with the note attached; its ID and source.
fn start(cwd: &Path, question: &str) -> (String, String) {
    std::fs::write(cwd.join("note.txt"), NOTE).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            question,
            "--attach",
            "./note.txt",
            "--actor",
            WORKER,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let cases = json(cwd, WORKER, None, &["case", "list"], None);
    let case = cases["cases"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["title"] == question)
        .unwrap_or_else(|| panic!("{cases:#}"))["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let source = json(cwd, WORKER, Some(&case), &["source", "list"], None)["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    (case, source)
}

/// The batch lines that set a choice up, ending with the proposal when
/// `propose` is set.
fn decision_lines(source: &str, propose: bool) -> String {
    let proposal = if propose {
        "d: decision propose @p2 --consequence 'Archive in Lattice 2' --reopen-trigger 'B fails a read test' --alternative @p1 --alternative @p3 --hard-condition @k1='Read once from the note'\n"
    } else {
        ""
    };
    format!(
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
option dispose @p3 --lifecycle ruled_out --criterion @k1 --reason 'Needs the vendor reader'
option dispose @p1 --lifecycle eligible --reason 'Meets the hard criterion but is larger'
{proposal}"
    )
}

/// A conclusion with its support, as batch lines; its label is `c1`.
fn conclusion_lines(source: &str) -> String {
    format!(
        "\
o1: observation add 'B is readable without vendor software and fits' --source {source} --lines 2
h1: hypothesis add 'Lattice 2 meets the need' --falsifier 'A reader that cannot open it'
a1: assessment add @h1 --relation supports --evidence @o1 --reason 'The note says so'
c1: conclusion add 'Lattice 2 meets the need' --support @o1 --scope 'This note' --caveat 'One note' --confirms @h1 --would-change 'A reader that cannot open it'
"
    )
}

/// Set a choice up as `actor`; returns the option and criterion IDs
/// `decision propose` takes.
fn set_up_choice(
    cwd: &Path,
    actor: &str,
    case: &str,
    source: &str,
) -> (String, String, String, String) {
    let receipt = json(
        cwd,
        actor,
        Some(case),
        &["batch", "-"],
        Some(&decision_lines(source, false)),
    );
    let item = |name: &str| receipt["items"][name].as_str().unwrap().to_owned();
    (item("p1"), item("p2"), item("p3"), item("k1"))
}

fn propose(cwd: &Path, actor: &str, case: &str, source: &str) -> (String, String) {
    let (a, b, c, k) = set_up_choice(cwd, actor, case, source);
    let receipt = text(
        cwd,
        actor,
        Some(case),
        &[
            "decision",
            "propose",
            &b,
            "--consequence",
            "Archive in Lattice 2",
            "--reopen-trigger",
            "B fails a read test",
            "--alternative",
            &a,
            "--alternative",
            &c,
            "--hard-condition",
            &format!("{k}=Read once from the note"),
        ],
    );
    let id = receipt
        .lines()
        .find_map(|line| {
            line.split_whitespace()
                .next()
                .filter(|w| w.starts_with("dec-"))
        })
        .unwrap_or_else(|| panic!("{receipt}"))
        .to_owned();
    (id, receipt)
}

#[test]
fn a_propose_receipt_names_the_decision_for_the_lead() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, source) = start(cwd, "Which archive format should we use?");
    let (decision, receipt) = propose(cwd, WORKER, &case, &source);
    let lines = before_next(&receipt);
    let last = lines[0];
    assert!(
        last.starts_with(&format!("Decision for your lead: {decision} in {case} (\"")),
        "{receipt}"
    );
    assert!(
        last.contains(&format!("is proposed by {WORKER}")),
        "{receipt}"
    );
    assert!(
        last.ends_with(&format!("decision accept {decision}")) && last.contains("--case"),
        "{receipt}"
    );
    assert!(last.contains("--workspace"), "{receipt}");

    // The JSON receipt says the same.
    let (a, b, c, k) = set_up_choice(cwd, WORKER, &case, &source);
    let json_receipt = json(
        cwd,
        WORKER,
        Some(&case),
        &[
            "decision",
            "propose",
            &b,
            "--consequence",
            "Archive in Lattice 2 again",
            "--reopen-trigger",
            "B fails a read test",
            "--alternative",
            &a,
            "--alternative",
            &c,
            "--hard-condition",
            &format!("{k}=Read once from the note"),
        ],
        None,
    );
    let waiting = &json_receipt["awaiting_another_actor"][0];
    assert_eq!(waiting["kind"], "decision", "{json_receipt:#}");
    assert_eq!(waiting["case_id"], case.as_str());
    assert_eq!(waiting["proposed_by"][0], WORKER);
    assert!(
        waiting["command"]
            .as_str()
            .unwrap()
            .contains("decision accept dec-"),
        "{json_receipt:#}"
    );
}

/// The batch lines that write a conclusion and ask for its review.
fn requested_conclusion(source: &str) -> String {
    format!(
        "{}conclusion request-review @c1\n",
        conclusion_lines(source)
    )
}

#[test]
fn a_batch_receipt_names_each_item_it_leaves_waiting() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, source) = start(cwd, "Which archive format should we use?");
    let receipt = text_in(
        cwd,
        WORKER,
        Some(&case),
        &["batch", "-"],
        Some(&format!(
            "{}{}",
            decision_lines(&source, true),
            requested_conclusion(&source)
                .replace("o1:", "o9:")
                .replace("@o1", "@o9"),
        )),
    );
    let lines = before_next(&receipt);
    let waiting: Vec<&&str> = lines
        .iter()
        .filter(|line| {
            line.starts_with("Decision for your lead:") || line.starts_with("Review for your lead:")
        })
        .collect();
    assert_eq!(waiting.len(), 2, "{receipt}");
    // Both are the last lines before Next:, and each gives its command.
    assert!(
        lines[0].starts_with("Decision for your lead:")
            || lines[0].starts_with("Review for your lead:"),
        "{receipt}"
    );
    assert!(
        lines[1].starts_with("Decision for your lead:")
            || lines[1].starts_with("Review for your lead:"),
        "{receipt}"
    );
    let review = waiting
        .iter()
        .find(|line| line.starts_with("Review"))
        .unwrap();
    assert!(
        review.contains("review submit conclusion-") || review.contains("review submit concl-"),
        "{receipt}"
    );
    assert!(
        review.ends_with("--verdict supports --method TEXT --isolation fresh_context_unblinded"),
        "{receipt}"
    );
    let decision = waiting
        .iter()
        .find(|line| line.starts_with("Decision"))
        .unwrap();
    assert!(decision.contains("decision accept dec-"), "{receipt}");
}

#[test]
fn the_queue_lists_every_case_and_drops_an_accepted_decision() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (first, first_source) = start(cwd, "Which archive format should we use?");
    let (second, second_source) = start(cwd, "Does Lattice 2 meet the need?");
    let (decision, _) = propose(cwd, WORKER, &first, &first_source);
    // The second case: a conclusion the worker asks to have reviewed, and a
    // decision the lead proposed.
    text_in(
        cwd,
        WORKER,
        Some(&second),
        &["batch", "-"],
        Some(&requested_conclusion(&second_source)),
    );
    let (lead_decision, _) = propose(cwd, LEAD, &second, &second_source);

    // The lead sees the worker's two items to act on, and its own apart.
    let queue = json(cwd, LEAD, None, &["review", "queue"], None);
    let awaiting = queue["awaiting_acceptance"].as_array().unwrap();
    let ids: Vec<&str> = awaiting
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert_eq!(awaiting.len(), 2, "{queue:#}");
    assert!(ids.contains(&decision.as_str()), "{queue:#}");
    let conclusion = awaiting
        .iter()
        .find(|item| item["kind"] == "conclusion")
        .unwrap();
    assert_eq!(conclusion["case_id"], second.as_str());
    assert_eq!(conclusion["proposed_by"][0], WORKER);
    assert!(
        conclusion["command"]
            .as_str()
            .unwrap()
            .contains("review submit")
    );
    let waiting = queue["waiting_on_another_actor"].as_array().unwrap();
    assert_eq!(waiting.len(), 1, "{queue:#}");
    assert_eq!(waiting[0]["id"], lead_decision.as_str());

    let listing = text(cwd, LEAD, None, &["review", "queue"]);
    assert!(
        listing.contains(&first) && listing.contains(&second),
        "{listing}"
    );
    assert!(
        listing.contains("Waiting on another actor (1)"),
        "{listing}"
    );
    assert!(
        listing.contains(&format!("decision accept {decision}")),
        "{listing}"
    );
    assert!(listing.contains(WORKER), "{listing}");

    // The worker proposed two of the three, so for it those two wait.
    let worker = json(cwd, WORKER, None, &["review", "queue"], None);
    assert_eq!(
        worker["awaiting_acceptance"].as_array().unwrap().len(),
        1,
        "{worker:#}"
    );
    assert_eq!(
        worker["waiting_on_another_actor"].as_array().unwrap().len(),
        2,
        "{worker:#}"
    );

    // The lead accepts the worker's decision; it leaves the queue.
    text(cwd, LEAD, Some(&first), &["decision", "accept", &decision]);
    let after = json(cwd, LEAD, None, &["review", "queue"], None);
    let remaining: Vec<&str> = after["awaiting_acceptance"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["id"].as_str().unwrap())
        .collect();
    assert!(!remaining.contains(&decision.as_str()), "{after:#}");
    assert_eq!(remaining.len(), 1, "{after:#}");
}

#[test]
fn an_empty_queue_says_so_in_one_line() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    start(cwd, "Which archive format should we use?");
    let listing = text(cwd, LEAD, None, &["review", "queue"]);
    assert_eq!(
        listing.trim(),
        "Nothing awaits a review or an acceptance in any open case."
    );
    let queue = json(cwd, LEAD, None, &["review", "queue"], None);
    assert_eq!(queue["awaiting_acceptance"].as_array().unwrap().len(), 0);
    assert_eq!(
        queue["waiting_on_another_actor"].as_array().unwrap().len(),
        0
    );
}

/// bn-3jrs, ADR 0040: an item a bare actor proposed waits on another actor for
/// the same name with the `agent:` prefix, and awaits `human:` of that name.
#[test]
fn a_bare_actor_item_waits_on_its_agent_form_only() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, source) = start(cwd, "Which archive format should we use?");
    let (decision, _) = propose(cwd, "flint-dev", &case, &source);

    let own = json(cwd, "agent:flint-dev", None, &["review", "queue"], None);
    assert_eq!(
        own["awaiting_acceptance"].as_array().unwrap().len(),
        0,
        "{own:#}"
    );
    let waiting = own["waiting_on_another_actor"].as_array().unwrap();
    assert_eq!(waiting.len(), 1, "{own:#}");
    assert_eq!(waiting[0]["id"], decision.as_str());
    assert_eq!(waiting[0]["proposed_by"][0], "flint-dev");

    let other = json(cwd, "human:flint-dev", None, &["review", "queue"], None);
    assert_eq!(
        other["awaiting_acceptance"].as_array().unwrap().len(),
        1,
        "{other:#}"
    );
    assert_eq!(
        other["waiting_on_another_actor"].as_array().unwrap().len(),
        0,
        "{other:#}"
    );
}

/// bn-3jrs, ADR 0040: a conclusion review is not refused for the proposer
/// (the review path records and flags it), so the identity shows in the queue
/// grouping and in the review's low-independence reasons.
#[test]
fn a_bare_actor_conclusion_is_flagged_for_its_agent_form_review() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, source) = start(cwd, "Does Lattice 2 meet the need?");
    let receipt = json(
        cwd,
        "flint-dev",
        Some(&case),
        &["batch", "-"],
        Some(&requested_conclusion(&source)),
    );
    let conclusion = receipt["items"]["c1"].as_str().unwrap().to_owned();

    let queue = json(cwd, "agent:flint-dev", None, &["review", "queue"], None);
    let waiting = queue["waiting_on_another_actor"].as_array().unwrap();
    assert_eq!(waiting.len(), 1, "{queue:#}");
    assert_eq!(waiting[0]["id"], conclusion.as_str());

    let review = json(
        cwd,
        "agent:flint-dev",
        Some(&case),
        &[
            "review",
            "submit",
            &conclusion,
            "--verdict",
            "supports",
            "--method",
            "Read the note again",
            "--isolation",
            "fresh_context_unblinded",
        ],
        None,
    );
    let review_id = review
        .to_string()
        .split('"')
        .find(|word| word.starts_with("rev-"))
        .unwrap_or_else(|| panic!("{review:#}"))
        .to_owned();
    let shown = json(
        cwd,
        "agent:flint-dev",
        Some(&case),
        &["show", &review_id],
        None,
    );
    assert_eq!(
        shown["review_independence"]["low_independence"], true,
        "{shown:#}"
    );
    assert!(
        shown["review_independence"]["low_independence_reasons"]
            .to_string()
            .contains("reviewer_recorded_subject"),
        "{shown:#}"
    );
}
