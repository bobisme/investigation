//! bn-1m4q (ADR 0033): after a review round, `next` and `show` say which
//! reviews are current.
//!
//! The notes-drop dogfood sequence on the pool case: the reviewer objects and
//! raises an objection in that review; the lead corrects an observation and
//! amends the answer; the reviewer collects four sources, each in its own
//! transaction, and supports the amended answer, answering the objection and
//! examining the sources. The first review is superseded by the second, so it
//! raises no stale-read gap, and the sources the second review read end the
//! collection stall. Each run logs its command, exit code and output;
//! `cargo test --test review_supersession -- --nocapture` shows them.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const LEAD: &str = "agent:lead";
const REVIEWER: &str = "agent:reviewer";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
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
    if let Some(text) = stdin {
        for line in text.lines() {
            println!("  < {line}");
        }
    }
    println!("  exit {code}");
    for line in stdout.lines().chain(stderr.lines()) {
        println!("    {line}");
    }
    (code, stdout, stderr)
}

/// `args` as `actor`, text output.
fn inv(cwd: &Path, actor: &str, args: &[&str]) -> (i32, String) {
    let args = [&["--workspace", "casework", "--actor", actor], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    (code, format!("{stdout}{stderr}"))
}

/// `args` as `actor`, JSON output.
fn json(cwd: &Path, actor: &str, args: &[&str]) -> (i32, Value) {
    let args = [
        &[
            "--workspace",
            "casework",
            "--actor",
            actor,
            "--format",
            "json",
        ],
        args,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    let value =
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}\n{stderr}"));
    (code, value)
}

fn batch(cwd: &Path, actor: &str, lines: &str) -> Value {
    let args = [
        "--workspace",
        "casework",
        "--actor",
        actor,
        "--format",
        "json",
        "batch",
        "-",
    ];
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

fn created(value: &Value) -> String {
    value["created"][0]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("{value:#}"))
        .to_owned()
}

fn item(receipt: &Value, label: &str) -> String {
    receipt["items"][label]
        .as_str()
        .unwrap_or_else(|| panic!("{label}: {receipt:#}"))
        .to_owned()
}

/// Every event of the workspace's cases.
fn events(cwd: &Path) -> usize {
    let cases = cwd.join("casework/state/cases");
    std::fs::read_dir(cases)
        .unwrap()
        .map(|case| {
            std::fs::read_dir(case.unwrap().path().join("events"))
                .unwrap()
                .count()
        })
        .sum()
}

fn rules(next: &Value) -> Vec<String> {
    next["recommendations"]
        .as_array()
        .unwrap()
        .iter()
        .map(|item| item["rule_id"].as_str().unwrap().to_owned())
        .collect()
}

/// The pool case's IDs after its answer is requested for review.
struct Pool {
    source: String,
    conclusion: String,
    observations: [String; 3],
    hypotheses: [String; 2],
}

fn pool(cwd: &Path) -> Pool {
    std::fs::write(cwd.join("pool.log"), POOL_LOG).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "What held the connection?",
            "--attach",
            "./pool.log",
            "--actor",
            LEAD,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let (_, sources) = json(cwd, LEAD, &["source", "list"]);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    let receipt = batch(
        cwd,
        LEAD,
        &format!(
            "\
o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source {source} --lines 1-2
o2: observation add 'The pool then ran out of connections' --source {source} --lines 3
o3: observation add 'Job 41 released conn-7 only when the callback arrived' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' --falsifier 'A free connection during the wait'
h2: hypothesis add 'A leak elsewhere exhausted the pool'
a1: assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 \\
    --reason 'The timeout falls inside the held checkout'
a2: assessment add @h2 --relation contradicts --evidence @o3 --reason 'conn-7 came back'
c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 --support @o3 \\
    --scope 'This log' --caveat 'One job in one log' --confirms @h1 --rules-out @h2 \\
    --would-change 'A free connection during the wait'
hypothesis dispose @h2 --lifecycle rejected_within_scope --reason 'conn-7 came back'
conclusion request-review @c1
"
        ),
    );
    Pool {
        source,
        conclusion: item(&receipt, "c1"),
        observations: [
            item(&receipt, "o1"),
            item(&receipt, "o2"),
            item(&receipt, "o3"),
        ],
        hypotheses: [item(&receipt, "h1"), item(&receipt, "h2")],
    }
}

/// The dogfood sequence up to the reviewer's supporting review: returns the
/// objecting review, the objection and the reviewer's four sources.
fn review_round(cwd: &Path, pool: &Pool) -> (String, String, Vec<String>) {
    let c1 = pool.conclusion.as_str();
    let (code, first) = json(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            c1,
            "--verdict",
            "objects",
            "--method",
            "Read the log",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(code, 0, "{first:#}");
    let first = created(&first);
    let (code, objection) = json(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            c1,
            "The log shows one job only",
            "--scope",
            "The pool size",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
            "--review",
            &first,
        ],
    );
    assert_eq!(code, 0, "{objection:#}");
    let objection = created(&objection);
    // The lead corrects an observation and amends the answer to cite it, so
    // the first review read a revision that has changed since.
    let [o1, o2, o3] = &pool.observations;
    for args in [
        vec![
            "observation",
            "correct",
            o2.as_str(),
            "The pool of one connection then ran out",
            "--reason",
            "The config sets one connection",
        ],
        vec![
            "conclusion",
            "amend",
            c1,
            "--support",
            o1,
            "--support",
            o2,
            "--support",
            o3,
            "--caveat",
            "One job in one log",
            "--caveat",
            "The pool holds one connection",
            "--reason",
            "The objection",
        ],
        vec!["conclusion", "request-review", c1],
    ] {
        let (code, out) = inv(cwd, LEAD, &args);
        assert_eq!(code, 0, "{out}");
    }
    // The reviewer collects four sources, each in its own transaction.
    let mut sources = Vec::new();
    for (name, text) in [
        ("config.txt", "pool size 1\n"),
        ("jobs.txt", "job 41 only\n"),
        ("leak.txt", "no leak\n"),
        ("gc.txt", "gc quiet\n"),
    ] {
        std::fs::write(cwd.join(name), text).unwrap();
        let (code, added) = json(cwd, REVIEWER, &["source", "add", &format!("./{name}")]);
        assert_eq!(code, 0, "{added:#}");
        sources.push(created(&added));
    }
    (first, objection, sources)
}

fn support(cwd: &Path, pool: &Pool, objection: &str, sources: &[String]) -> String {
    let mut args = vec![
        "review",
        "submit",
        pool.conclusion.as_str(),
        "--verdict",
        "supports",
        "--method",
        "Re-read with the config",
        "--isolation",
        "fresh_context_unblinded",
        "--answers",
        objection,
    ];
    for source in sources {
        args.extend(["--examined", source.as_str()]);
    }
    let (code, review) = json(cwd, REVIEWER, &args);
    assert_eq!(code, 0, "{review:#}");
    created(&review)
}

/// Items 1 and 2: the later review answers the objection raised in the
/// first, so the first is superseded and raises no stale-read gap; the
/// sources the later review read end the collection stall.
#[test]
fn the_dogfood_sequence_leaves_no_stale_review_and_no_stall() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let pool = pool(cwd);
    let (first, objection, sources) = review_round(cwd, &pool);

    // Before the second review: the first review read a changed revision,
    // and four sources were collected with nothing after them.
    let (_, next) = json(cwd, LEAD, &["next"]);
    let before = rules(&next);
    assert!(
        before.contains(&"review.stale_read_set".to_owned())
            && before.contains(&"case.collection_without_consequence".to_owned()),
        "{next:#}"
    );
    assert_eq!(next["rule_version"], "slice-next.v3");
    let (_, gaps) = json(cwd, LEAD, &["gaps", "list"]);
    assert_eq!(gaps["rule_version"], "slice-gaps.v10", "{gaps:#}");

    let second = support(cwd, &pool, &objection, &sources);

    let (_, next) = json(cwd, LEAD, &["next"]);
    let after = rules(&next);
    assert!(
        !after.contains(&"review.stale_read_set".to_owned())
            && !after.contains(&"case.collection_without_consequence".to_owned()),
        "{next:#}"
    );
    let (_, audit) = json(cwd, LEAD, &["gaps", "list"]);
    assert!(
        !audit.to_string().contains("review.stale_read_set"),
        "no stale gap at any rank: {audit:#}"
    );

    // The first review stays in the case, reads superseded, and keeps its
    // verdict and revision.
    let (_, shown) = json(cwd, LEAD, &["show", &first]);
    let standing = &shown["review_independence"]["standing"];
    assert_eq!(standing["state"], "superseded", "{shown:#}");
    assert_eq!(standing["by"]["id"], second.as_str());
    assert_eq!(standing["how"], "answered_objection");
    let (_, out) = inv(cwd, LEAD, &["show", &first]);
    assert!(
        out.contains(&format!(
            "Standing: superseded by {second} (it answers an objection raised in this review); \
             it stays in the case with its verdict"
        )),
        "{out}"
    );
    let (_, full) = json(cwd, LEAD, &["show", &first, "--depth", "full"]);
    assert_eq!(full["record"]["header"]["revision"], 1, "{full:#}");
    assert_eq!(full["record"]["body"]["status"], "submitted");
    assert_eq!(full["record"]["body"]["verdict"], "objects");
}

/// Item 1, explicit: `--supersedes` names the same reviewer's earlier review
/// of the same subject; anything else is refused with the reason and writes
/// nothing.
#[test]
fn an_explicit_supersede_is_checked_and_shown() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let pool = pool(cwd);
    let (first, objection, sources) = review_round(cwd, &pool);
    let second = support(cwd, &pool, &objection, &sources);
    let c1 = pool.conclusion.as_str();
    let submit = |actor: &str, supersedes: &str| {
        json(
            cwd,
            actor,
            &[
                "review",
                "submit",
                c1,
                "--verdict",
                "supports",
                "--method",
                "Third pass",
                "--isolation",
                "fresh_context_unblinded",
                "--supersedes",
                supersedes,
            ],
        )
    };

    let before = events(cwd);
    let (code, refused) = submit(LEAD, &second);
    assert_eq!(code, 5, "{refused:#}");
    assert_eq!(
        refused["error"]["path"],
        "/operations/0/payload/supersedes/0"
    );
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(&format!(
            "{second} was recorded by agent:reviewer, not agent:lead: a review supersedes only \
             the same reviewer's earlier review"
        )),
        "{message}"
    );
    let (code, refused) = submit(REVIEWER, &first);
    assert_eq!(code, 5, "{refused:#}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains(&format!("{first} is already superseded by {second}")),
        "{refused:#}"
    );
    // A review of another subject.
    let other = batch(
        cwd,
        LEAD,
        &format!(
            "c2: conclusion add 'conn-7 came back' --support {} --scope 'This log' --caveat 'One log'\n\
             conclusion request-review @c2\n",
            pool.observations[2]
        ),
    );
    let c2 = item(&other, "c2");
    let (code, review) = json(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &c2,
            "--verdict",
            "supports",
            "--method",
            "Read line 4",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(code, 0, "{review:#}");
    let on_c2 = created(&review);
    let written = events(cwd);
    let (code, refused) = submit(REVIEWER, &on_c2);
    assert_eq!(code, 5, "{refused:#}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains(&format!("{on_c2} reviews {c2}, not {c1}")),
        "{refused:#}"
    );
    assert_eq!(events(cwd), written, "a refused supersede writes nothing");
    assert_eq!(before + 3, written, "only the c2 batch and its review");

    let (code, third) = submit(REVIEWER, &second);
    assert_eq!(code, 0, "{third:#}");
    let third = created(&third);
    let (_, shown) = json(cwd, LEAD, &["show", c1]);
    let reviews = &shown["review_independence"]["summary"]["reviews"];
    let standings: Vec<(String, String, Option<String>)> = reviews
        .as_array()
        .unwrap()
        .iter()
        .map(|review| {
            (
                review["review_ref"]["id"].as_str().unwrap().to_owned(),
                review["standing"]["state"].as_str().unwrap().to_owned(),
                review["standing"]["by"]["id"].as_str().map(str::to_owned),
            )
        })
        .collect();
    assert_eq!(
        standings,
        [
            (first.clone(), "superseded".into(), Some(second.clone())),
            (second.clone(), "superseded".into(), Some(third.clone())),
            (third.clone(), "current".into(), None),
        ],
        "{shown:#}"
    );
}

/// Item 3: `show CONCL` lists each review on one line with its verdict and
/// standing (golden, IDs normalized).
#[test]
fn show_lists_each_review_with_its_standing() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let pool = pool(cwd);
    let (first, objection, sources) = review_round(cwd, &pool);
    // Before the supporting review the objecting review is stale.
    let (_, out) = inv(cwd, LEAD, &["show", &pool.conclusion]);
    let o2 = &pool.observations[1];
    assert!(
        out.contains(&format!(
            "\n  {first}  validation objects  by agent:reviewer  stale: {o2} changed since revision 1"
        )),
        "{out}"
    );
    let second = support(cwd, &pool, &objection, &sources);
    let (_, out) = inv(cwd, LEAD, &["show", &pool.conclusion]);
    let start = out.find("Reviews: ").expect("a review block");
    let block: String = out[start..]
        .lines()
        .take_while(|line| line.starts_with("Reviews: ") || line.starts_with("  "))
        .collect::<Vec<_>>()
        .join("\n")
        .replace(&first, "REV1")
        .replace(&second, "REV2");
    assert_eq!(
        block,
        "\
Reviews: 2 in 1 dependence group(s) by self-reported model family
  REV1  validation objects  by agent:reviewer  superseded by REV2 (it answers an objection raised in this review)
  REV2  validation supports  by agent:reviewer  current"
    );
}

/// Item 4: a bounded evidence list names the command that lists it all.
#[test]
fn a_bounded_evidence_list_names_the_read_that_lists_it_all() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let pool = pool(cwd);
    let mut lines: Vec<String> = (0..18)
        .map(|index| {
            format!(
                "e{index}: observation add 'Reading {index}' --source {} --lines {}",
                pool.source,
                index % 4 + 1
            )
        })
        .collect();
    let support: Vec<String> = (0..18)
        .map(|index| format!("--support @e{index}"))
        .collect();
    lines.push(format!(
        "m: conclusion add 'Many readings' {} --scope 'This log' --caveat 'One log'",
        support.join(" ")
    ));
    let receipt = batch(cwd, LEAD, &(lines.join("\n") + "\n"));
    let many = item(&receipt, "m");

    // The list holds the 18 cited observations and the current basis.
    let (_, all) = json(cwd, LEAD, &["show", &many, "--depth", "full", "--all"]);
    let total = all["evidence_refs"].as_array().unwrap().len();
    assert!(total >= 18, "{all:#}");
    assert_eq!(all["omitted_evidence_refs"], 0);
    let omitted = total - 16;
    let (_, out) = inv(cwd, LEAD, &["show", &many, "--depth", "full"]);
    let line = out
        .lines()
        .find(|line| line.starts_with("evidence  "))
        .expect("an evidence line");
    assert_eq!(line.matches('@').count(), 16, "{line}");
    assert!(
        line.contains(&format!(
            "  omitted {omitted}; all: investigation --workspace {} --case ",
            cwd.join("casework").display()
        )) && line.ends_with(&format!("show {many} --depth full --all")),
        "{line}"
    );
    let (_, bounded) = json(cwd, LEAD, &["show", &many, "--depth", "full"]);
    assert_eq!(bounded["omitted_evidence_refs"], omitted);
    assert_eq!(
        bounded["omitted_evidence_argv"].as_array().unwrap().last(),
        Some(&Value::from("--all"))
    );
}

/// Item 5: `--examined` takes the hypotheses and options a reviewer weighed,
/// a rejected rival included.
#[test]
fn examined_takes_hypotheses_and_options() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let pool = pool(cwd);
    let (code, option) = json(cwd, LEAD, &["option", "add", "Raise the pool size"]);
    assert_eq!(code, 0, "{option:#}");
    let option = created(&option);
    let [h1, h2] = &pool.hypotheses;
    let (code, review) = json(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &pool.conclusion,
            "--verdict",
            "supports",
            "--method",
            "Weighed both explanations",
            "--isolation",
            "fresh_context_blinded",
            "--examined",
            h1,
            "--examined",
            h2,
            "--examined",
            &option,
        ],
    );
    assert_eq!(code, 0, "{review:#}");
    let review = created(&review);
    let (_, shown) = json(cwd, LEAD, &["show", &review, "--depth", "full"]);
    let examined: Vec<&str> = shown["record"]["body"]["materials_examined"]
        .as_array()
        .unwrap()
        .iter()
        .map(|reference| reference["id"].as_str().unwrap())
        .collect();
    for id in [h1.as_str(), h2.as_str(), option.as_str()] {
        assert!(examined.contains(&id), "{shown:#}");
    }
    let (_, help) = inv(cwd, LEAD, &["review", "submit", "--help"]);
    assert!(
        help.contains("or a hypothesis or option weighed against the subject"),
        "{help}"
    );
}

/// The extra item: `next` and `gaps list` print the noun command of an
/// operation that has one, not `schema OPERATION`.
#[test]
fn next_prints_noun_commands_for_operations_that_have_them() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let pool = pool(cwd);
    // The correction makes the assessment that cited it need review; its
    // repair is assessment.supersede.
    let (code, out) = inv(
        cwd,
        LEAD,
        &[
            "observation",
            "correct",
            &pool.observations[1],
            "The pool of one connection then ran out",
            "--reason",
            "The config sets one connection",
        ],
    );
    assert_eq!(code, 0, "{out}");
    let (_, next) = json(cwd, LEAD, &["next", "--limit", "3"]);
    let fresh = next["recommendations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["schema_operation"] == "assessment.supersede")
        .unwrap_or_else(|| panic!("{next:#}"));
    let assessment = fresh["subject_refs"][0]["id"].as_str().unwrap();
    let command: Vec<&str> = fresh["commands"][0]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert!(
        command.ends_with(&[
            "assessment",
            "supersede",
            assessment,
            "--relation",
            "RELATION",
            "--evidence",
            "ID",
            "--reason",
            "TEXT"
        ]),
        "{command:?}"
    );
    let (_, text) = inv(cwd, LEAD, &["next", "--limit", "3"]);
    assert!(
        text.contains(&format!(
            "assessment supersede {assessment} --relation RELATION"
        )),
        "{text}"
    );
    assert!(!text.contains("schema assessment.supersede"), "{text}");
    let (_, gaps) = inv(cwd, LEAD, &["gaps", "list"]);
    assert!(
        gaps.contains(&format!(
            "   Run: investigation --workspace {} --case ",
            cwd.join("casework").display()
        )) && gaps.contains(&format!("assessment supersede {assessment} ")),
        "{gaps}"
    );
    assert!(!gaps.contains("schema assessment.supersede"), "{gaps}");
}
