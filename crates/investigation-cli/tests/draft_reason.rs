//! bn-3nbw (ADR 0035 addendum): a Draft report may leave only the finishing
//! steps its submitter cannot take now. `report check` refuses, and `report
//! submit` records nothing, while `next` gives a step the acting actor can
//! take, unless `--draft-reason STEP=TEXT` says why for each; the reasons
//! are recorded with the report and shown in its status. A step only
//! another actor can take (another reviewer's review, their answer to an
//! objection) does not count, and the Final path is unchanged. The case is
//! close4's shape: an answer another reviewer supports, ready to validate,
//! then resolve, retrospective and close.

use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const AUTHOR: &str = "agent:investigator";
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
    println!("  exit {code}");
    for line in stdout.lines().chain(stderr.lines()) {
        println!("  {line}");
    }
    (code, stdout, stderr)
}

/// Run as `actor` in the casework workspace.
fn as_actor(cwd: &Path, actor: &str, words: &[&str]) -> (i32, String, String) {
    let words = [&["--workspace", "casework", "--actor", actor], words].concat();
    run(cwd, &words, None)
}

fn ok(cwd: &Path, actor: &str, words: &[&str]) -> String {
    let (code, stdout, stderr) = as_actor(cwd, actor, words);
    assert_eq!(code, 0, "{words:?}\n{stdout}\n{stderr}");
    stdout
}

fn json_ok(cwd: &Path, actor: &str, words: &[&str]) -> Value {
    let words = [words, &["--format", "json"]].concat();
    serde_json::from_str(&ok(cwd, actor, &words)).unwrap()
}

/// The pool case with an answer that confirms h1 and rules out h2, the
/// rival disposed and the answer up for review: IDs by label, and the case.
fn pool(cwd: &Path) -> (BTreeMap<String, String>, String) {
    pool_in(cwd, &[])
}

/// [`pool`], each write with the global words `extra` too (a declared
/// session).
fn pool_in(cwd: &Path, extra: &[&str]) -> (BTreeMap<String, String>, String) {
    std::fs::write(cwd.join("pool.log"), POOL_LOG).unwrap();
    let start = [
        &[
            "start",
            "What held the connection?",
            "--attach",
            "./pool.log",
            "--actor",
            AUTHOR,
        ],
        extra,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &start, None);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let source = json_ok(cwd, AUTHOR, &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let lines = format!(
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
c1: conclusion add 'The callback wait held the connection' \\
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' \\
    --confirms @h1 --rules-out @h2 --would-change 'A free connection during the wait'
"
    );
    let words = [
        &[
            "--workspace",
            "casework",
            "--actor",
            AUTHOR,
            "--format",
            "json",
            "batch",
            "-",
        ],
        extra,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &words, Some(&lines));
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let receipt: Value = serde_json::from_str(&stdout).unwrap();
    let ids: BTreeMap<String, String> = receipt["items"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(label, id)| (label.clone(), id.as_str().unwrap().to_owned()))
        .collect();
    ok(
        cwd,
        AUTHOR,
        &[
            &[
                "hypothesis",
                "dispose",
                &ids["h2"],
                "--lifecycle",
                "rejected_within_scope",
                "--reason",
                "conn-7 came back",
                "--evidence",
                &ids["o3"],
            ],
            extra,
        ]
        .concat(),
    );
    ok(
        cwd,
        AUTHOR,
        &[&["conclusion", "request-review", &ids["c1"]], extra].concat(),
    );
    let case = json_ok(cwd, AUTHOR, &["brief"])["case"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    (ids, case)
}

/// A Draft report of the pool case, written to `file`.
fn draft(cwd: &Path, file: &str, case: &str, ids: &BTreeMap<String, String>, extra: &str) {
    let report = format!(
        "# What held the connection?\n\n\
         **Draft.** Case `{case}`, open. Answer `{c1}`.{extra}\n\n\
         ## Summary\n\nThe callback wait held the connection (`{c1}`). One job in one log.\n\n\
         ## What else we considered\n\n- `{h2}`, a leak elsewhere, is ruled out.\n",
        c1 = ids["c1"],
        h2 = ids["h2"],
    );
    std::fs::write(cwd.join(file), report).unwrap();
}

fn reports(cwd: &Path) -> usize {
    json_ok(cwd, AUTHOR, &["report", "list"])["reports"]
        .as_array()
        .map_or(0, Vec::len)
}

#[test]
fn a_draft_is_refused_while_the_submitter_can_take_a_step_and_passes_with_a_reason() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    let c1 = &ids["c1"];
    let review = json_ok(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            c1,
            "--verdict",
            "supports",
            "--method",
            "Re-read the log",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    draft(cwd, "draft.md", &case, &ids, "");

    // The check refuses with the step, its exact command and the reason form.
    let (code, stdout, stderr) = as_actor(cwd, AUTHOR, &["report", "check", "draft.md"]);
    assert_eq!(code, 5, "{stdout}\n{stderr}");
    assert!(
        stderr.contains("\"Draft.\" but you can take finishing step 1 (answer_not_reviewed) now:"),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!(
            "/casework --case {case} conclusion validate {c1} --review {review}\n"
        )),
        "{stderr}"
    );
    assert!(
        stderr.contains("--draft-reason answer_not_reviewed=WHY"),
        "{stderr}"
    );
    // JSON names the step with its key, gap and commands.
    let (code, stdout, _) = as_actor(
        cwd,
        AUTHOR,
        &["report", "check", "draft.md", "--format", "json"],
    );
    assert_eq!(code, 5);
    let refusal: Value = serde_json::from_str(&stdout).unwrap();
    let takeable = &refusal["error"]["actual"]["finishing"]["takeable"];
    assert_eq!(takeable.as_array().unwrap().len(), 1, "{refusal}");
    assert_eq!(takeable[0]["key"], "answer_not_reviewed");
    let gap = format!("gap:conclusion.review_ready_not_validated:{c1}");
    assert_eq!(takeable[0]["gap_id"], gap.as_str());

    // With other repairs on the list, the reason key is visible before
    // the line diagnostics and the commands for taking the step.
    draft(
        cwd,
        "mixed.md",
        &case,
        &ids,
        " Missing quote: `pool.log` line 2.",
    );
    let (code, _, stderr) = as_actor(cwd, AUTHOR, &["report", "check", "mixed.md"]);
    assert_eq!(code, 5, "{stderr}");
    assert!(
        stderr
            .lines()
            .nth(1)
            .unwrap()
            .ends_with("--draft-reason: answer_not_reviewed"),
        "{stderr}"
    );
    assert!(stderr.contains("cited with no quote"), "{stderr}");

    // Submit refuses the same way and records nothing.
    let (code, _, stderr) = as_actor(cwd, AUTHOR, &["report", "submit", "draft.md"]);
    assert_eq!(code, 5, "{stderr}");
    assert!(stderr.contains("nothing recorded"), "{stderr}");
    assert_eq!(reports(cwd), 0);

    // A reason for a step that is not left is refused.
    let (code, _, stderr) = as_actor(
        cwd,
        AUTHOR,
        &[
            "report",
            "check",
            "draft.md",
            "--draft-reason",
            "answer_not_reviewed=The owner validates",
            "--draft-reason",
            "question_open=Later",
        ],
    );
    assert_eq!(code, 5, "{stderr}");
    assert!(
        stderr.contains("--draft-reason question_open names no finishing step you can take now."),
        "{stderr}"
    );
    // A reason without its text is invalid input.
    let (code, _, _) = as_actor(
        cwd,
        AUTHOR,
        &[
            "report",
            "check",
            "draft.md",
            "--draft-reason",
            "answer_not_reviewed=",
        ],
    );
    assert_eq!(code, 2);

    // With a reason, by kind or by gap ID, the check passes and shows it.
    let passed = ok(
        cwd,
        AUTHOR,
        &[
            "report",
            "check",
            "draft.md",
            "--draft-reason",
            &format!("{gap}=The owner validates after reading the review"),
        ],
    );
    assert!(
        passed.contains(&format!(
            "status    Draft: {case} is active; left with a reason: answer_not_reviewed (\"The owner validates after reading the review\")"
        )),
        "{passed}"
    );
    // Every step the author could take has its reason (bn-1xjf): the line
    // no longer says a Draft is right only for steps they cannot take.
    assert!(
        passed.contains("each step you can take now is left with a reason."),
        "{passed}"
    );
    assert!(
        !passed.contains("a Draft is right only for steps you cannot take."),
        "{passed}"
    );
    assert!(
        passed.contains(&format!(
            "--draft-reason '{gap}=The owner validates after reading the review'"
        )),
        "{passed}"
    );
    // Follow the suggested command verbatim, with no actor from the environment.
    let checked = json_ok(
        cwd,
        AUTHOR,
        &[
            "--session",
            "investigator:1",
            "report",
            "check",
            "draft.md",
            "--draft-reason",
            "answer_not_reviewed=The owner validates after reading the review",
        ],
    );
    let next = checked["next"][0]["argv"].as_array().unwrap();
    let mut words: Vec<_> = next.iter().map(|v| v.as_str().unwrap()).collect();
    assert_eq!(words.remove(0), "investigation");
    assert!(words.windows(2).any(|w| w == ["--actor", AUTHOR]));
    assert!(
        words
            .windows(2)
            .any(|w| w == ["--session", "investigator:1"])
    );
    words.extend(["--format", "json"]);
    let (code, stdout, stderr) = run(cwd, &words, None);
    assert_eq!(code, 0, "{stdout} {stderr}");
    let submitted: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(submitted["stance"], "draft");
    assert_eq!(submitted["verification"]["status"], "verified");
    assert_eq!(submitted["finishing"], checked["finishing"]);
    let reasons = &submitted["draft_reasons"];
    assert_eq!(reasons[0]["step"], "answer_not_reviewed");
    assert_eq!(reasons[0]["gap_id"], gap.as_str());
    assert_eq!(
        reasons[0]["reason"],
        "The owner validates after reading the review"
    );
    let report = submitted["report"]["id"].as_str().unwrap().to_owned();
    let shown = ok(cwd, AUTHOR, &["show", &report, "--depth", "full"]);
    assert!(shown.contains("1 step left with a reason"), "{shown}");
    assert!(
        shown.contains("body.draft_reasons.0.reason [authored_data]: \"The owner validates after reading the review\""),
        "{shown}"
    );
}

#[test]
fn a_draft_that_waits_only_on_another_reviewer_passes_as_before() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    let c1 = &ids["c1"];
    let objection = json_ok(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            c1,
            "One log cannot show the pool had no other holder",
            "--scope",
            "The pool",
            "--severity",
            "material",
            "--would-settle",
            "The pool log for the same minute",
        ],
    );
    let objection = objection["created"][0]["id"].as_str().unwrap().to_owned();
    ok(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            c1,
            "--verdict",
            "objects",
            "--method",
            "Re-read the log",
            "--isolation",
            "fresh_context_unblinded",
            "--obtainable",
            &format!("{objection}=yes"),
        ],
    );
    draft(
        cwd,
        "draft.md",
        &case,
        &ids,
        &format!(" `{objection}` is open."),
    );
    let passed = ok(cwd, AUTHOR, &["report", "check", "draft.md"]);
    assert!(
        passed.contains("a Draft is right only for steps you cannot take."),
        "{passed}"
    );
    let checked = json_ok(cwd, AUTHOR, &["report", "check", "draft.md"]);
    assert!(checked["finishing"].get("takeable").is_none(), "{checked}");
    let submitted = json_ok(cwd, AUTHOR, &["report", "submit", "draft.md"]);
    assert_eq!(submitted["draft_reasons"], serde_json::json!([]));
    assert_eq!(submitted["finishing"], checked["finishing"]);
    // Nothing to excuse: a reason is refused.
    let (code, _, stderr) = as_actor(
        cwd,
        AUTHOR,
        &[
            "report",
            "check",
            "draft.md",
            "--draft-reason",
            "answer_needs_review=Waiting",
        ],
    );
    assert_eq!(code, 5, "{stderr}");
    assert!(
        stderr.contains("Leave it out: no step you can take now is left."),
        "{stderr}"
    );
}

#[test]
fn the_self_review_counts_for_the_author_alone() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    draft(cwd, "draft.md", &case, &ids, "");
    // The author can review it themselves: the refusal gives that route.
    let (code, _, stderr) = as_actor(cwd, AUTHOR, &["report", "check", "draft.md"]);
    assert_eq!(code, 5, "{stderr}");
    assert!(
        stderr.contains(&format!(
            "review submit {} --verdict VERDICT --method TEXT --isolation same_session_self_review",
            ids["c1"]
        )),
        "{stderr}"
    );
    // Anyone else would be another reviewer: their Draft passes.
    ok(cwd, "agent:closer", &["report", "check", "draft.md"]);
}

#[test]
fn the_final_path_is_unchanged() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    let c1 = &ids["c1"];
    let review = json_ok(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            c1,
            "--verdict",
            "supports",
            "--method",
            "Re-read the log",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    let final_report = format!(
        "# What held the connection?\n\n\
         **Final.** Case `{case}`, closed. Answer `{c1}`, validated on `{review}`.\n\n\
         ## Summary\n\nThe callback wait held the connection (`{c1}`). One job in one log.\n\n\
         ## What else we considered\n\n- `{h2}`, a leak elsewhere, is ruled out.\n",
        h2 = ids["h2"],
    );
    std::fs::write(cwd.join("final.md"), &final_report).unwrap();
    // Before the close: refused as before.
    let (code, _, stderr) = as_actor(cwd, AUTHOR, &["report", "check", "final.md"]);
    assert_eq!(code, 5, "{stderr}");
    assert!(
        stderr.contains(&format!(
            "\"Final.\" but {c1} is review_ready, not validated."
        )),
        "{stderr}"
    );
    assert!(!stderr.contains("you can take finishing step"), "{stderr}");

    ok(
        cwd,
        AUTHOR,
        &["conclusion", "validate", c1, "--review", &review],
    );
    ok(
        cwd,
        AUTHOR,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            c1,
        ],
    );
    let retrospective = json_ok(
        cwd,
        AUTHOR,
        &[
            "retrospective",
            "record",
            "--method",
            "Log tracing",
            "--worked",
            "Read the log line by line",
            "--none-misled",
            "Nothing misled; one log",
            "--costs",
            "Ten minutes",
            "--no-lesson-reason",
            "One log of one job",
        ],
    );
    let retrospective = retrospective["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    ok(
        cwd,
        AUTHOR,
        &[
            "case",
            "close",
            "--outcome",
            "answered",
            "--reason",
            "The callback wait held the connection",
            "--retrospective-ref",
            &retrospective,
        ],
    );
    let passed = ok(cwd, AUTHOR, &["report", "check", "final.md"]);
    assert!(passed.contains("status    Final: "), "{passed}");
    let submitted = json_ok(cwd, AUTHOR, &["report", "submit", "final.md"]);
    assert_eq!(submitted["stance"], "final");
    // A reason is for a Draft.
    let (code, _, stderr) = as_actor(
        cwd,
        AUTHOR,
        &[
            "report",
            "check",
            "final.md",
            "--draft-reason",
            "case_not_closed=No",
        ],
    );
    assert_eq!(code, 5, "{stderr}");
    assert!(
        stderr.contains("\"Final.\" with --draft-reason"),
        "{stderr}"
    );
}

/// close5's shape (bn-1xjf): another reviewer objects to the answer and
/// their objection stays open; the author amends the answer for it. A
/// supporting self-review would now settle that objection on the author's
/// word alone: `next` still offers the route, but a Draft need not take or
/// excuse it. Once the raiser withdraws the objection, the self-review is
/// the author's step again and the Draft is refused without a reason.
#[test]
fn a_self_review_that_would_settle_another_reviewers_objection_is_not_a_step_to_excuse() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    let c1 = &ids["c1"];
    let objection = json_ok(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            c1,
            "One log cannot show the pool had no other holder",
            "--scope",
            "The pool",
            "--severity",
            "material",
            "--would-settle",
            "The pool log for the same minute",
        ],
    );
    let objection = objection["created"][0]["id"].as_str().unwrap().to_owned();
    ok(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            c1,
            "--verdict",
            "objects",
            "--method",
            "Re-read the log",
            "--isolation",
            "fresh_context_unblinded",
            "--obtainable",
            &format!("{objection}=yes"),
        ],
    );
    ok(
        cwd,
        AUTHOR,
        &[
            "conclusion",
            "amend",
            c1,
            "--add-caveat",
            "Only this pool log was read",
            "--reason",
            "The objection names a limit the answer should carry",
        ],
    );
    // `next` offers the self-review, answering the objection, and says what
    // it would do.
    let next = json_ok(cwd, AUTHOR, &["next"]);
    let routes = next["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|step| step.get("review_routes"))
        .expect("review routes")
        .clone();
    assert!(routes["self_review"].is_object(), "{routes}");
    assert!(
        routes["summary"].as_str().unwrap().contains(&format!(
            "A supporting self-review would settle {objection}, raised by someone else, on your word alone"
        )),
        "{routes}"
    );
    draft(
        cwd,
        "draft.md",
        &case,
        &ids,
        &format!(" `{objection}` is open. Only this pool log was read."),
    );
    // No refusal: the Draft passes with no reason, and nothing to excuse.
    let passed = ok(cwd, AUTHOR, &["report", "check", "draft.md"]);
    assert!(
        passed.contains("a Draft is right only for steps you cannot take."),
        "{passed}"
    );
    let checked = json_ok(cwd, AUTHOR, &["report", "check", "draft.md"]);
    assert!(checked["finishing"].get("takeable").is_none(), "{checked}");
    let (code, _, stderr) = as_actor(
        cwd,
        AUTHOR,
        &[
            "report",
            "check",
            "draft.md",
            "--draft-reason",
            "answer_needs_review=Another reviewer must answer the objection",
        ],
    );
    assert_eq!(code, 5, "{stderr}");
    assert!(
        stderr.contains("Leave it out: no step you can take now is left."),
        "{stderr}"
    );
    // The raiser withdraws it: the self-review is the author's to take.
    ok(
        cwd,
        REVIEWER,
        &[
            "objection",
            "withdraw",
            &objection,
            "--reason",
            "The amended caveat states the limit",
        ],
    );
    let (code, _, stderr) = as_actor(cwd, AUTHOR, &["report", "check", "draft.md"]);
    assert_eq!(code, 5, "{stderr}");
    assert!(
        stderr.contains("\"Draft.\" but you can take finishing step 1"),
        "{stderr}"
    );
    assert!(
        stderr.contains(&format!(
            "review submit {c1} --verdict VERDICT --method TEXT --isolation same_session_self_review"
        )),
        "{stderr}"
    );
}

/// The offered self-review declares the isolation of the session the
/// command declares (bn-1xjf): a session that recorded no revision of the
/// answer is a fresh context, the session that recorded it, or no declared
/// session, the same session.
#[test]
fn the_offered_self_review_declares_the_session() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool_in(cwd, &["--session", "investigator:1"]);
    draft(cwd, "draft.md", &case, &ids, "");
    let refused = |extra: &[&str]| {
        let words = [&["report", "check", "draft.md"], extra].concat();
        let (code, _, stderr) = as_actor(cwd, AUTHOR, &words);
        assert_eq!(code, 5, "{stderr}");
        stderr
    };
    let prefix = format!(
        "review submit {} --verdict VERDICT --method TEXT",
        ids["c1"]
    );
    let fresh = refused(&["--session", "closer:1"]);
    assert!(
        fresh.contains(&format!(
            "{prefix} --isolation fresh_context_unblinded --work-kind self_review\n"
        )),
        "{fresh}"
    );
    for same in [&["--session", "investigator:1"][..], &[]] {
        let stderr = refused(same);
        assert!(
            stderr.contains(&format!("{prefix} --isolation same_session_self_review\n")),
            "{stderr}"
        );
    }
    // `next` gives the same route, and what the report then says.
    let next = json_ok(cwd, AUTHOR, &["--session", "closer:1", "next"]);
    let routes = next["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find_map(|step| step.get("review_routes"))
        .expect("review routes")
        .clone();
    let argv: Vec<&str> = routes["self_review"]["commands"][0]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        argv.windows(2)
            .any(|pair| pair == ["--isolation", "fresh_context_unblinded"]),
        "{routes}"
    );
    assert_eq!(
        routes["self_review"]["report_says"],
        "Reviewed only by its author: in a separate session that saw the answer."
    );
}
