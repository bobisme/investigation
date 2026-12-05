//! bn-bj1g: `gaps audit` checks a recorded answer's structure (builtin-blindspot.v2):
//! its review, its rivals, what would change it, located evidence and its
//! question's resolution. Each check has a seeded case where it reports and a
//! matched case where it does not (plan §20.5). The pool case before review
//! lists the missing review, the unaddressed rival and the missing change
//! condition, and none of them after its finishing batch.
//! `cargo test --test audit_answer -- --nocapture` logs every command.

use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

/// The checks of bn-bj1g, and the existing self-review check it made advisory.
const ANSWER_CHECKS: &[&str] = &[
    "conclusion.not_reviewed",
    "conclusion.nothing_would_change_it",
    "conclusion.rivals_unaddressed",
    "conclusion.support_statement_only",
    "promoted.nothing_would_change_it",
    "promoted.rivals_unaddressed",
    "question.answer_recorded_but_open",
    "question.answered_without_evidence",
];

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

/// `args` on the workspace as `actor`, JSON output.
fn json_as(cwd: &Path, actor: &str, args: &[&str], stdin: Option<&str>) -> (i32, Value) {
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
    let (code, stdout, stderr) = run(cwd, &args, stdin);
    let value =
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}\n{stderr}"));
    (code, value)
}

fn json(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, Value) {
    json_as(cwd, ACTOR, args, stdin)
}

/// A batch that must commit; its items by label.
fn batch(cwd: &Path, text: &str) -> BTreeMap<String, String> {
    let (code, receipt) = json(cwd, &["batch", "-"], Some(text));
    assert_eq!(code, 0, "{receipt:#}");
    receipt["items"]
        .as_object()
        .map(|items| {
            items
                .iter()
                .map(|(name, id)| (name.clone(), id.as_str().unwrap().to_owned()))
                .collect()
        })
        .unwrap_or_default()
}

/// The pool case with its evidence, rival and assessments: the batch's items.
fn pool(cwd: &Path) -> BTreeMap<String, String> {
    std::fs::write(cwd.join("pool.log"), POOL_LOG).unwrap();
    let (code, stdout, stderr) = run(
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
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let (_, sources) = json(cwd, &["source", "list"], None);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    batch(
        cwd,
        &format!(
            "\
o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source {source} --lines 1-2
o2: observation add 'The pool then ran out of connections' --source {source} --lines 3
o3: observation add 'Job 41 released conn-7 only when the callback arrived' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' \\
    --falsifier 'A free connection during the wait'
h2: hypothesis add 'A leak elsewhere exhausted the pool'
a1: assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 \\
    --reason 'The timeout falls inside the held checkout'
a2: assessment add @h2 --relation contradicts --evidence @o3 \\
    --reason 'conn-7 came back when the callback arrived, so nothing leaked'
"
        ),
    )
}

/// The audit of the case: findings as (check ID, subject IDs, facts).
fn audit(cwd: &Path) -> Vec<(String, Vec<String>, Vec<String>, String)> {
    let (code, response) = json(cwd, &["gaps", "audit"], None);
    assert_eq!(code, 0, "{response:#}");
    assert_eq!(response["check_version"], "builtin-blindspot.v2");
    for check in ANSWER_CHECKS {
        assert!(
            response["checks_run"]
                .as_array()
                .unwrap()
                .iter()
                .any(|run| run["check_id"] == *check),
            "{check} did not run"
        );
    }
    assert!(
        response["limits"]
            .as_str()
            .unwrap()
            .contains("not proof of completeness")
    );
    response["checks"]
        .as_array()
        .unwrap()
        .iter()
        .map(|finding| {
            (
                finding["check_id"].as_str().unwrap().to_owned(),
                finding["subject_refs"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|reference| reference["id"].as_str().unwrap().to_owned())
                    .collect(),
                finding["facts"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|fact| fact["fact"].as_str().unwrap().to_owned())
                    .collect(),
                finding["severity"].as_str().unwrap().to_owned(),
            )
        })
        .collect()
}

fn sorted(ids: &[String]) -> Vec<String> {
    let mut ids = ids.to_vec();
    ids.sort();
    ids
}

fn checks_of(findings: &[(String, Vec<String>, Vec<String>, String)]) -> Vec<&str> {
    findings.iter().map(|finding| finding.0.as_str()).collect()
}

fn finding<'f>(
    findings: &'f [(String, Vec<String>, Vec<String>, String)],
    check: &str,
) -> &'f (String, Vec<String>, Vec<String>, String) {
    findings
        .iter()
        .find(|finding| finding.0 == check)
        .unwrap_or_else(|| panic!("no {check} in {findings:#?}"))
}

/// The gap IDs `next` and `gaps list` report.
fn frontier(cwd: &Path) -> Vec<String> {
    let (code, listed) = json(cwd, &["gaps", "list", "--limit", "200"], None);
    assert_eq!(code, 0, "{listed:#}");
    listed["gaps"]
        .as_array()
        .unwrap()
        .iter()
        .map(|gap| gap["gap_id"].as_str().unwrap().to_owned())
        .collect()
}

/// DONE WHEN of bn-bj1g: before review the pool case's audit lists the
/// missing review, the unaddressed rivals and the missing change condition;
/// after the finishing batch it lists none of them, and the same-session
/// self-review is shown as advisory.
#[test]
fn the_pool_case_audit_lists_what_the_answer_misses_and_none_after_finishing() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let items = pool(cwd);
    let (h1, h2) = (&items["h1"], &items["h2"]);
    let concl = batch(
        cwd,
        "c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 \\
    --support @o3 --scope 'This log' --caveat 'One job in one log'\n",
    )["c1"]
        .clone();

    let before = audit(cwd);
    let gaps = frontier(cwd);
    let unreviewed = finding(&before, "conclusion.not_reviewed");
    assert_eq!(unreviewed.1, std::slice::from_ref(&concl));
    assert_eq!(unreviewed.3, "material");
    assert!(
        unreviewed.2.contains(&"status:candidate".to_owned()),
        "{unreviewed:?}"
    );
    // The review step waits for the rivals (ADR 0031 item 2); the finding says so.
    assert!(
        unreviewed
            .2
            .contains(&"finishing_waits_for:alternative_open".to_owned()),
        "{unreviewed:?}"
    );
    let rivals = finding(&before, "conclusion.rivals_unaddressed");
    assert_eq!(
        sorted(&rivals.1),
        sorted(&[concl.clone(), h1.clone(), h2.clone()])
    );
    let change = finding(&before, "conclusion.nothing_would_change_it");
    assert_eq!(change.1, std::slice::from_ref(&concl));
    // The gap-rule checks keep the frontier's gap IDs, so `next` agrees.
    let (_, response) = json(cwd, &["gaps", "audit"], None);
    for finding in response["checks"].as_array().unwrap() {
        if matches!(
            finding["check_id"].as_str(),
            Some("conclusion.rivals_unaddressed" | "conclusion.nothing_would_change_it")
        ) {
            let gap_id = finding["gap_id"].as_str().unwrap().to_owned();
            assert!(gaps.contains(&gap_id), "{gap_id} not in {gaps:?}");
        }
    }
    let statement = response["statement"].as_str().unwrap();
    assert!(
        statement.contains("structural gaps identified under checks"),
        "{statement}"
    );

    // The finishing batch: name the relations, dispose of the rival, review
    // in the same session and validate.
    batch(
        cwd,
        &format!(
            "\
conclusion amend {concl} --confirms {h1} --rules-out {h2} --reason 'Name what it settles'
hypothesis dispose {h2} --lifecycle rejected_within_scope --reason 'conn-7 came back'
"
        ),
    );
    batch(
        cwd,
        &format!(
            "\
conclusion request-review {concl}
v1: review submit {concl} --verdict supports --method 'Re-read the cited log lines' \\
    --isolation same_session_self_review
conclusion validate {concl} --review @v1
"
        ),
    );
    let validated = audit(cwd);
    let names = checks_of(&validated);
    for gone in [
        "conclusion.not_reviewed",
        "conclusion.rivals_unaddressed",
        "conclusion.nothing_would_change_it",
        "promoted.rivals_unaddressed",
        "promoted.nothing_would_change_it",
    ] {
        assert!(!names.contains(&gone), "{gone} in {validated:#?}");
    }
    // The question is still open although a validated answer addresses it.
    let open = finding(&validated, "question.answer_recorded_but_open");
    assert_eq!(open.3, "advisory");
    let selfish = finding(&validated, "review.promoted_self_review_only");
    assert_eq!(selfish.3, "advisory", "informational: allowed, but shown");

    batch(
        cwd,
        "\
r1: retrospective record --method 'Log tracing' --worked 'Read the log in order' \\
    --none-misled 'Every step held' --residual 'One log of one job' --costs 'Ten minutes' \\
    --no-lesson-reason 'One log teaches nothing portable'
case close --outcome answered --answer 'The callback wait held conn-7' --reason 'The log settles it' \\
    --retrospective-ref @r1
",
    );
    let closed = audit(cwd);
    let names = checks_of(&closed);
    for check in ANSWER_CHECKS {
        assert!(!names.contains(check), "{check} in {closed:#?}");
    }
    assert_eq!(names, ["review.promoted_self_review_only"], "{closed:#?}");
}

/// A conclusion validated without naming its rivals or what would change it:
/// the finishing steps stop asking for an amend, and the audit still shows
/// both. A conclusion that names them is not reported.
#[test]
fn a_validated_answer_that_names_nothing_is_still_shown() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let items = pool(cwd);
    let (h1, h2) = (&items["h1"], &items["h2"]);
    let concl = batch(
        cwd,
        "\
c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 \\
    --support @o3 --scope 'This log' --caveat 'One job in one log'
conclusion request-review @c1
",
    )["c1"]
        .clone();
    // Reviewed by someone else, in their own session: not a self-review.
    let (code, review) = json_as(
        cwd,
        "agent:reviewer",
        &[
            "review",
            "submit",
            &concl,
            "--verdict",
            "supports",
            "--method",
            "Re-read the log",
            "--isolation",
            "fresh_context_unblinded",
        ],
        None,
    );
    assert_eq!(code, 0, "{review:#}");
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    let (code, validated) = json(
        cwd,
        &["conclusion", "validate", &concl, "--review", &review],
        None,
    );
    assert_eq!(code, 0, "{validated:#}");

    let findings = audit(cwd);
    let names = checks_of(&findings);
    assert!(
        !names.contains(&"conclusion.rivals_unaddressed"),
        "{findings:#?}"
    );
    assert!(
        !names.contains(&"conclusion.nothing_would_change_it"),
        "{findings:#?}"
    );
    assert!(
        !names.contains(&"review.promoted_self_review_only"),
        "{findings:#?}"
    );
    let rivals = finding(&findings, "promoted.rivals_unaddressed");
    assert_eq!(
        sorted(&rivals.1),
        sorted(&[concl.clone(), h1.clone(), h2.clone()])
    );
    assert_eq!(rivals.3, "material");
    let change = finding(&findings, "promoted.nothing_would_change_it");
    assert_eq!(change.1, std::slice::from_ref(&concl));

    // Matched: a validated answer that names both.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let items = pool(cwd);
    let (h1, h2) = (&items["h1"], &items["h2"]);
    batch(
        cwd,
        &format!(
            "\
c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 \\
    --support @o3 --scope 'This log' --caveat 'One job in one log' --confirms {h1} --rules-out {h2}
conclusion request-review @c1
v1: review submit @c1 --verdict supports --method 'Re-read' --isolation same_session_self_review
conclusion validate @c1 --review @v1
"
        ),
    );
    let names_clean = audit(cwd);
    let names = checks_of(&names_clean);
    assert!(
        !names.contains(&"promoted.rivals_unaddressed"),
        "{names_clean:#?}"
    );
    assert!(
        !names.contains(&"promoted.nothing_would_change_it"),
        "{names_clean:#?}"
    );
}

/// Statement-only support: an observation with no source passage and no
/// run. A located observation is not reported.
#[test]
fn statement_only_support_is_reported_and_located_support_is_not() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool(cwd);
    let located = batch(
        cwd,
        "c1: conclusion add 'The callback wait held the connection' --support @o1 --scope 'This log'\n",
    );
    assert!(
        !checks_of(&audit(cwd)).contains(&"conclusion.support_statement_only"),
        "{located:?}"
    );
    // An assertion: no source passage, no run (the noun command always
    // quotes a source, so the record envelope writes it).
    let statement = "The operator said the pool was full";
    let (_, cases) = json(cwd, &["case", "list"], None);
    let case = cases["cases"][0]["id"].as_str().unwrap().to_owned();
    let command = serde_json::json!({
        "schema_version": "inv.command.v1", "command_id": "assertion", "case_id": case,
        "actor": ACTOR, "preconditions": [],
        "operations": [{"op": "observation.add", "payload": {
            "value": {"kind": "text", "statement": statement},
            "basis": {"kind": "assertion", "assertion": statement, "context": null},
            "validity": "valid", "quality": [], "limitations": [],
            "evidence_kind": "observational", "variables_changed": []
        }}]
    });
    let (code, receipt) = json(cwd, &["record", "--input", "-"], Some(&command.to_string()));
    assert_eq!(code, 0, "{receipt:#}");
    let assertion = receipt["created"][0]["id"].as_str().unwrap().to_owned();
    let items = batch(
        cwd,
        &format!(
            "c2: conclusion add 'The pool was full' --support {assertion} --scope 'What the operator said'\n"
        ),
    );
    let findings = audit(cwd);
    let statement = finding(&findings, "conclusion.support_statement_only");
    assert_eq!(statement.1, [items["c2"].clone()]);
    assert_eq!(statement.2, ["observation_basis:assertion_without_run"]);
    assert_eq!(
        findings
            .iter()
            .filter(|finding| finding.0 == "conclusion.support_statement_only")
            .count(),
        1,
        "{findings:#?}"
    );
}

/// An answered question whose every cited record is retracted cites nothing
/// in use; one with a cited record in use is not reported.
#[test]
fn an_answer_that_cites_nothing_in_use_is_reported() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool(cwd);
    let items = batch(
        cwd,
        "c1: conclusion add 'The callback wait held the connection' --support @o1 --scope 'This log'\n",
    );
    let concl = &items["c1"];
    let (_, questions) = json(cwd, &["question", "list"], None);
    // The case's only question, wherever the listing puts its ID.
    let text = questions.to_string();
    let start = text.find("\"q-").unwrap() + 1;
    let question = text[start..start + text[start..].find('"').unwrap()].to_owned();
    batch(
        cwd,
        &format!(
            "question resolve {question} --answer 'The callback wait held conn-7' --evidence {concl}\n"
        ),
    );
    assert!(
        !checks_of(&audit(cwd)).contains(&"question.answered_without_evidence"),
        "an answer that cites a live conclusion"
    );
    batch(
        cwd,
        &format!("conclusion retract {concl} --reason 'Read the wrong job'\n"),
    );
    let findings = audit(cwd);
    let answered = finding(&findings, "question.answered_without_evidence");
    assert_eq!(answered.1, [question]);
    assert_eq!(answered.2, ["evidence_refs:all_out_of_use"]);
}
