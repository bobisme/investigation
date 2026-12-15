//! bn-1ane (ADR 0032): one batch finishes a case, and `case close` lists
//! every step left at once.
//!
//! A batch line that revises or reviews what an earlier line of the same
//! batch writes needs that write committed, so the batch runs as ordered
//! transactions (parts), each whole or not at all. The pool case's
//! finishing batch closes it in one call; `--atomic` refuses it and writes
//! nothing; a dry run checks part 1 only; a resend replays the parts by
//! their command IDs; a refused part stops the batch with the committed
//! parts listed (exit 8) and a fixed resend continues. A refused `case
//! close` lists every step before the close, each with its commands, and a
//! batch that takes them. Each run logs its command, exit code and output;
//! `cargo test --test finish_batch -- --nocapture` shows them.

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

/// The finishing batch of the pool case after its evidence batch: the
/// conclusion, the disposal of the rival (its evidence defaulted), the
/// review request, a same-session self-review, the validation, the
/// retrospective and the close that answers the question.
const FINISH: &str = "\
c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 \\
    --support @o3 --scope 'This log' --caveat 'One job in one log' --confirms @h1 --rules-out @h2
hypothesis dispose @h2 --lifecycle rejected_within_scope --reason 'conn-7 came back'
conclusion request-review @c1
v1: review submit @c1 --verdict supports --method 'Re-read the cited log lines' \\
    --isolation same_session_self_review
conclusion validate @c1 --review @v1
r1: retrospective record --method 'Log tracing' --worked 'Read the log in order' \\
    --none-misled 'Every step held' --residual 'One log of one job' --costs 'Ten minutes' \\
    --no-lesson-reason 'One log teaches nothing portable'
case close --outcome answered --answer 'The callback wait held conn-7' --reason 'The log settles it' \\
    --retrospective-ref @r1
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

/// `args` on the workspace as the actor, text output.
fn inv(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String) {
    let args = [&["--workspace", "casework", "--actor", ACTOR], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, stdin);
    (code, format!("{stdout}{stderr}"))
}

/// `args` on the workspace as the actor, JSON output.
fn json(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, Value) {
    let args = [
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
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

/// The pool case with its evidence: the case ID and the batch's items.
fn pool(cwd: &Path) -> (String, BTreeMap<String, String>) {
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
    let case = sources["case_id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| case_id(cwd));
    let (code, receipt) = json(
        cwd,
        &["batch", "-"],
        Some(&format!(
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
        )),
    );
    assert_eq!(code, 0, "{receipt:#}");
    (case, items(&receipt))
}

fn case_id(cwd: &Path) -> String {
    let (_, cases) = json(cwd, &["case", "list"], None);
    cases["cases"][0]["id"].as_str().unwrap().to_owned()
}

fn items(receipt: &Value) -> BTreeMap<String, String> {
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

/// The case's state, as `show` reads it: active, closed.
fn lifecycle(cwd: &Path, case: &str) -> String {
    let (code, shown) = json(cwd, &["show", case], None);
    assert_eq!(code, 0, "{shown:#}");
    shown["effective_status"]["state"]
        .as_str()
        .unwrap_or_default()
        .to_owned()
}

/// A review's context declarations, as `show` reads them.
fn declarations(cwd: &Path, review: &str) -> Value {
    let (code, shown) = json(cwd, &["show", review], None);
    assert_eq!(code, 0, "{shown:#}");
    shown["review_independence"]["declarations"].clone()
}

/// Commands `from..to` (0-based) of the finishing batch, each with its
/// continuation lines.
fn commands(from: usize, to: usize) -> String {
    let mut commands: Vec<String> = Vec::new();
    for line in FINISH.lines() {
        if line.starts_with(' ') {
            let last = commands.last_mut().unwrap();
            last.push_str(line);
            last.push('\n');
        } else {
            commands.push(format!("{line}\n"));
        }
    }
    commands[from..to].concat()
}

/// Every warning of a split batch's parts and of its receipt.
fn warnings(receipt: &Value) -> Vec<String> {
    receipt["parts"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|part| part["warnings"].as_array().cloned().unwrap_or_default())
        .chain(receipt["warnings"].as_array().cloned().unwrap_or_default())
        .filter_map(|warning| warning.as_str().map(str::to_owned))
        .collect()
}

/// The target batch closes the pool case in one call, as four ordered
/// transactions; a resend with the same command ID replays them and writes
/// nothing.
#[test]
fn one_batch_finishes_the_pool_case_and_its_resend_replays() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, evidence) = pool(cwd);
    let before = events(cwd);
    let (code, receipt) = json(cwd, &["batch", "-", "--command-id", "finish"], Some(FINISH));
    assert_eq!(code, 0, "{receipt:#}");
    let parts = receipt["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 4, "{receipt:#}");
    let spans: Vec<&str> = parts
        .iter()
        .map(|part| part["lines"].as_str().unwrap())
        .collect();
    assert_eq!(spans, ["lines 1–2", "line 3", "lines 4–5", "lines 6–7"]);
    let keys: Vec<&str> = parts
        .iter()
        .map(|part| part["command_id"].as_str().unwrap())
        .collect();
    assert_eq!(
        keys,
        ["finish", "finish.part-2", "finish.part-3", "finish.part-4"]
    );
    assert!(parts[0]["split_because"].is_null());
    for part in &parts[1..] {
        assert!(
            part["split_because"].as_str().unwrap().starts_with("line "),
            "{part:#}"
        );
        assert_eq!(part["replayed"], false);
    }
    assert_eq!(events(cwd), before + 4);
    assert_eq!(lifecycle(cwd, &case), "closed");
    let found = items(&receipt);
    for label in ["c1", "v1", "r1"] {
        assert!(found.contains_key(label), "{label}: {receipt:#}");
    }

    // The disposal cited the contradicting assessment and its evidence, and
    // said so; the self-review declared its context, so the only review warning
    // is its low independence.
    let warnings = warnings(&receipt);
    assert!(
        warnings.iter().any(|warning| warning.contains(&format!(
            "--evidence was omitted, so the disposal cites the assessments that contradict {}",
            evidence["h2"]
        )) && warning.contains(&evidence["o3"])),
        "{warnings:#?}"
    );
    assert!(
        warnings
            .iter()
            .any(|warning| warning.contains("same_session_self_review")),
        "{warnings:#?}"
    );
    assert!(
        !warnings
            .iter()
            .any(|warning| warning.contains("does not declare context")),
        "{warnings:#?}"
    );
    let context = declarations(cwd, &found["v1"]);
    assert_eq!(context["work_kind"]["value"], "self_review", "{context:#}");
    assert_eq!(context["read_other_reviews"]["value"], false, "{context:#}");
    assert_eq!(
        context["prior_involvement"]["state"], "known",
        "{context:#}"
    );
    // The answer resolved the question in the close's transaction.
    let (_, questions) = json(cwd, &["question", "list"], None);
    assert!(questions.to_string().contains("answered"), "{questions:#}");

    // The same batch again replays every part and writes nothing.
    let (code, resent) = json(cwd, &["batch", "-", "--command-id", "finish"], Some(FINISH));
    assert_eq!(code, 0, "{resent:#}");
    let parts = resent["parts"].as_array().unwrap();
    assert_eq!(parts.len(), 4);
    assert!(
        parts.iter().all(|part| part["replayed"] == true),
        "{resent:#}"
    );
    assert_eq!(events(cwd), before + 4);

    // The text receipt lists the parts in order.
    let (code, text) = inv(cwd, &["batch", "-", "--command-id", "finish"], Some(FINISH));
    assert_eq!(code, 0, "{text}");
    assert!(
        text.contains("Written as 4 transactions, in order:"),
        "{text}"
    );
    assert!(text.contains("part 4, lines 6–7"), "{text}");
}

/// `--atomic` (and `--print-envelope`) take one transaction: a batch that
/// needs parts is refused before anything is written, naming the line.
#[test]
fn an_atomic_batch_that_needs_parts_is_refused_whole() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool(cwd);
    let before = events(cwd);
    for flag in ["--atomic", "--print-envelope"] {
        let (code, refused) = json(cwd, &["batch", "-", flag], Some(FINISH));
        assert_ne!(code, 0, "{refused:#}");
        let message = refused["error"]["message"].as_str().unwrap();
        assert!(
            message.contains("This batch needs 4 transactions")
                && message.contains("line 3 (conclusion request-review @c1) names @c1")
                && message.contains(&format!(
                    "{flag} takes one transaction, so nothing was written"
                )),
            "{message}"
        );
        assert_eq!(refused["error"]["path"], "line 3");
        assert_eq!(events(cwd), before, "{flag}");
    }
}

/// A dry run checks part 1, lists the later lines as not checked, and its
/// next finishing step is the planned state's.
#[test]
fn a_dry_run_checks_part_one_and_reads_its_plan() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool(cwd);
    let before = events(cwd);
    let (code, planned) = json(cwd, &["batch", "-", "--dry-run"], Some(FINISH));
    assert_eq!(code, 0, "{planned:#}");
    assert_eq!(planned["parts"]["count"], 4);
    assert_eq!(planned["parts"]["checked"], 1);
    let unchecked: Vec<u64> = planned["unchecked_lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["line"].as_u64().unwrap())
        .collect();
    assert_eq!(unchecked, [3, 4, 5, 6, 7]);
    assert_eq!(events(cwd), before);

    // The receipt's next finishing step is the planned state's: the
    // planned conclusion, a candidate, is up for review (the journal has no
    // answer, so it read no step at all).
    let concl = items(&planned)["c1"].clone();
    let step = &planned["next_finishing_step"];
    assert_eq!(
        step["rule_id"], "conclusion.candidate_not_in_review",
        "{planned:#}"
    );
    assert!(
        step["summary"].as_str().unwrap().contains(&concl),
        "{planned:#}"
    );
}

/// A part refused after earlier parts committed: exit 8, the committed parts
/// and every line not written listed; the committed labels work; the fixed
/// batch resent with the same command ID replays the committed parts and
/// continues.
#[test]
fn a_refused_part_stops_the_batch_and_the_fixed_resend_continues() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, _) = pool(cwd);
    let before = events(cwd);
    let broken = FINISH.replace("--review @v1", "--review @v2");
    let (code, partial) = json(cwd, &["batch", "-", "--command-id", "fin"], Some(&broken));
    assert_eq!(code, 8, "{partial:#}");
    assert_eq!(partial["refused_part"], 3);
    assert_eq!(partial["parts"].as_array().unwrap().len(), 2);
    let not_written: Vec<u64> = partial["refused_lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line["line"].as_u64().unwrap())
        .collect();
    assert_eq!(not_written, [4, 5, 6, 7]);
    assert!(
        partial["refusal"].as_str().unwrap().contains("Line 5"),
        "{partial:#}"
    );
    assert_eq!(events(cwd), before + 2);
    assert_eq!(lifecycle(cwd, &case), "active");
    let (code, text) = inv(cwd, &["batch", "-", "--command-id", "fin"], Some(&broken));
    assert_eq!(code, 8, "{text}");
    assert!(
        text.contains("Written in parts: 2 of 4 committed"),
        "{text}"
    );
    assert!(text.contains("--command-id fin"), "{text}");
    assert_eq!(events(cwd), before + 2);

    // The fixed batch resent: the committed parts replay, and part 3 names
    // the committed conclusion by its label.
    let (code, fixed) = json(cwd, &["batch", "-", "--command-id", "fin"], Some(FINISH));
    assert_eq!(code, 0, "{fixed:#}");
    let replayed: Vec<bool> = fixed["parts"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part["replayed"].as_bool().unwrap())
        .collect();
    assert_eq!(replayed, [true, true, false, false]);
    assert_eq!(events(cwd), before + 4);
    assert_eq!(lifecycle(cwd, &case), "closed");
}

/// Replace each record ID with its kind and a number in order of first
/// appearance, and the workspace path, so a golden reads the same on every
/// run.
fn normalized(text: &str, cwd: &Path) -> String {
    let text = text.replace(&cwd.display().to_string(), "WS");
    let mut seen: BTreeMap<String, String> = BTreeMap::new();
    let mut counts: BTreeMap<String, usize> = BTreeMap::new();
    let mut out = String::new();
    let mut word = String::new();
    let flush = |word: &mut String,
                 out: &mut String,
                 seen: &mut BTreeMap<String, String>,
                 counts: &mut BTreeMap<String, usize>| {
        let kinds = [
            "case", "concl", "hyp", "obs", "q", "assess", "rev", "retro", "src", "tx",
        ];
        let id = word.split_once('-').filter(|(kind, rest)| {
            kinds.contains(kind)
                && (2..=5).contains(&rest.len())
                && rest
                    .chars()
                    .all(|c| c.is_ascii_lowercase() || c.is_ascii_digit())
        });
        if let Some((kind, _)) = id {
            let name = seen.entry(word.clone()).or_insert_with(|| {
                let count = counts.entry(kind.to_owned()).or_default();
                *count += 1;
                format!("{kind}-{count}")
            });
            out.push_str(name);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || c == '-' {
            word.push(c);
        } else {
            flush(&mut word, &mut out, &mut seen, &mut counts);
            out.push(c);
        }
    }
    flush(&mut word, &mut out, &mut seen, &mut counts);
    out
}

const CLOSE_REFUSAL: &str = "\
/operations/0/payload/unresolved_questions: An answered close leaves these Questions open. For each one: answer it with `investigation question resolve Q_ID --answer TEXT --evidence CONCL_ID` (question.resolve; --disposition inconclusive, deferred or superseded with --reason WHY ends it unanswered), or list it in unresolved_questions (case close --unresolved Q_ID). Then take the draft (`investigation review retrospective --draft`), record the account and close; question.resolve, retrospective.record and case.close may share one batch, in that order.
4 steps are left before the close, in order; the close itself needs steps 3, 4:
1. Hypothesis hyp-1 is still proposed although every current assessment of it (assess-1) contradicts it: rule it out on those assessments and their evidence.
   Run: investigation --workspace WS/casework --case case-1 hypothesis dispose hyp-1 --lifecycle rejected_within_scope --reason TEXT --evidence assess-1 --evidence obs-1
2. Conclusion concl-1 is a candidate, not reviewed: request a review, review it and validate it.
   Run: investigation --workspace WS/casework --case case-1 conclusion request-review concl-1
   Run: investigation --workspace WS/casework --case case-1 review submit concl-1 --verdict VERDICT --method TEXT --isolation ISOLATION
   Run: investigation --workspace WS/casework --case case-1 conclusion validate concl-1 --review REV_ID
   Review routes: No reviewer other than its author, agent:investigator, has reviewed concl-1. Two routes are honest: hand it to another reviewer, or review it yourself and record a self-review, which the report discloses.
     Another reviewer:
       Run: investigation --workspace WS/casework --case case-1 brief > review.md
       Run: investigation --workspace WS/casework --case case-1 --actor REVIEWER review submit concl-1 --verdict VERDICT --method TEXT --isolation fresh_context_unblinded
       A review by another actor, with the isolation that reviewer declares. The report then says: \"Reviewed once: in a separate session that saw the answer.\"
     Self-review:
       Run: investigation --workspace WS/casework --case case-1 review submit concl-1 --verdict VERDICT --method TEXT --isolation same_session_self_review
       A self-review: isolation same_session_self_review and kind self_review, shown with its low-independence warning wherever the review is read. The report then says: \"Reviewed only by its author, in the same session (low independence); no one else has checked it.\"
     Either route takes the place of the step's review submit command; then validate or accept on the review it creates.
3. Question q-1 is still open: once concl-1 is validated or accepted, resolve it with that answer.
   Run: investigation --workspace WS/casework --case case-1 question resolve q-1 --answer TEXT --evidence concl-1
4. Case case-1 has material work once its answer is validated or accepted, and no current retrospective: then take the draft and record the account.
   Run: investigation --workspace WS/casework --case case-1 retrospective draft
   Run: investigation --workspace WS/casework --case case-1 retrospective record --method NAME --worked TEXT --none-misled WHY --residual TEXT --costs TEXT --no-lesson-reason WHY
Or take every step and the close in one batch: write these lines to FILE, put your own words in place of each word in capitals, and run investigation --workspace WS/casework --case case-1 batch FILE
  hypothesis dispose hyp-1 --lifecycle rejected_within_scope --reason TEXT --evidence assess-1 --evidence obs-1
  conclusion request-review concl-1
  v1: review submit concl-1 --verdict VERDICT --method TEXT --isolation ISOLATION
  conclusion validate concl-1 --review @v1
  question resolve q-1 --answer TEXT --evidence concl-1
  r1: retrospective record --method NAME --worked TEXT --none-misled WHY --residual TEXT --costs TEXT --no-lesson-reason WHY
  case close --outcome answered --reason 'The log settles it' --retrospective-ref @r1
";

/// A close on a case with steps left is refused once, listing every step
/// before the close with its commands and the batch that takes them, and
/// writes nothing. That batch, filled in, closes the case.
#[test]
fn a_refused_close_lists_every_step_left_once() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, _) = pool(cwd);
    // The conclusion alone: the disposal is a step left here.
    let (code, receipt) = json(cwd, &["batch", "-"], Some(&commands(0, 1)));
    assert_eq!(code, 0, "{receipt:#}");
    let before = events(cwd);
    let close = [
        "case",
        "close",
        "--outcome",
        "answered",
        "--reason",
        "The log settles it",
        "--retrospective-waived",
        "Small",
    ];
    let (code, text) = inv(cwd, &close, None);
    assert_eq!(code, 5, "{text}");
    let refusal: String = text
        .lines()
        .filter(|line| !line.starts_with("command_id:"))
        .map(|line| format!("{line}\n"))
        .collect();
    assert_eq!(normalized(&refusal, cwd), CLOSE_REFUSAL);
    assert_eq!(events(cwd), before);

    // The JSON carries each step with its commands, the batch, and the first
    // step's command as the repair.
    let (code, refused) = json(cwd, &close, None);
    assert_eq!(code, 5, "{refused:#}");
    let expected = &refused["error"]["expected"];
    let steps = expected["finishing_steps"].as_array().unwrap();
    assert_eq!(steps.len(), 4);
    let needs: Vec<bool> = steps
        .iter()
        .map(|step| step["close_needs"].as_bool().unwrap())
        .collect();
    assert_eq!(needs, [false, false, true, true]);
    assert_eq!(
        refused["error"]["repair"]["argv"], steps[0]["commands"][0],
        "{refused:#}"
    );
    assert_eq!(expected["finishing_batch"].as_array().unwrap().len(), 7);
    assert_eq!(events(cwd), before);

    // The printed batch, filled in, closes the case.
    let lines: Vec<String> = expected["finishing_batch"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| {
            line.as_str()
                .unwrap()
                .replace("--reason TEXT", "--reason 'conn-7 came back'")
                .replace(
                    "--verdict VERDICT --method TEXT --isolation ISOLATION",
                    "--verdict supports --method 'Re-read the log' --isolation same_session_self_review",
                )
                .replace("--answer TEXT", "--answer 'The callback wait'")
                .replace(
                    "--method NAME --worked TEXT --none-misled WHY --residual TEXT --costs TEXT --no-lesson-reason WHY",
                    "--method Tracing --worked 'Read it' --none-misled 'Nothing did' --residual 'One log' --costs Minutes --no-lesson-reason 'One log'",
                )
        })
        .collect();
    let (code, closed) = json(cwd, &["batch", "-"], Some(&lines.join("\n")));
    assert_eq!(code, 0, "{closed:#}");
    assert_eq!(lifecycle(cwd, &case), "closed");
}

/// A material case's refused waiver says which record made it material and
/// does not offer the waiver again; nothing is written.
#[test]
fn a_refused_waiver_names_what_made_the_case_material() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool(cwd);
    let (code, receipt) = json(cwd, &["batch", "-"], Some(&commands(0, 5)));
    assert_eq!(code, 0, "{receipt:#}");
    let concl = items(&receipt)["c1"].clone();
    let (code, _) = inv(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait",
            "--evidence",
            &concl,
        ],
        None,
    );
    assert_eq!(code, 0);
    let before = events(cwd);
    let (code, refused) = json(
        cwd,
        &[
            "case",
            "close",
            "--outcome",
            "answered",
            "--reason",
            "Done",
            "--retrospective-waived",
            "A small case",
        ],
        None,
    );
    assert_eq!(code, 5, "{refused:#}");
    let message = refused["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(
            "retrospective_waived is refused: a material case cannot waive its Retrospective."
        ) && message.contains(&format!(
            "It is material because Conclusion {concl} reached validated"
        )),
        "{message}"
    );
    assert!(
        !message.contains("--retrospective-waived 'WHY'"),
        "{message}"
    );
    let steps = refused["error"]["expected"]["finishing_steps"]
        .as_array()
        .unwrap();
    assert_eq!(steps.len(), 1);
    assert_eq!(steps[0]["step"], "retrospective_missing");
    assert_eq!(events(cwd), before);
}

/// `case close --answer` resolves the only open question in the close's
/// transaction; without a validated answer it is refused with its repair,
/// and nothing is written.
#[test]
fn close_answer_resolves_the_only_open_question() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, _) = pool(cwd);
    let (code, _) = json(cwd, &["batch", "-"], Some(&commands(0, 2)));
    assert_eq!(code, 0);
    let before = events(cwd);
    let close = |extra: &[&str]| {
        let mut args = vec![
            "case",
            "close",
            "--outcome",
            "answered",
            "--answer",
            "The callback wait held conn-7",
            "--reason",
            "Settled",
        ];
        args.extend(extra);
        json(cwd, &args, None)
    };
    let (code, refused) = close(&["--retrospective-waived", "Small"]);
    assert_eq!(code, 2, "{refused:#}");
    assert_eq!(refused["error"]["path"], "--answer");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("none is validated or accepted yet"),
        "{refused:#}"
    );
    assert_eq!(events(cwd), before);

    // Reviewed and validated, with its account: one close answers and
    // closes.
    let (code, receipt) = json(cwd, &["batch", "-"], Some(&commands(2, 6)));
    assert_eq!(code, 0, "{receipt:#}");
    let (code, closed) = close(&["--retrospective-ref", "@r1"]);
    assert_eq!(code, 0, "{closed:#}");
    let updated: Vec<&str> = closed["updated"]
        .as_array()
        .unwrap()
        .iter()
        .map(|change| change["id"].as_str().unwrap())
        .collect();
    assert!(updated.iter().any(|id| id.starts_with("q-")), "{closed:#}");
    assert_eq!(lifecycle(cwd, &case), "closed");
}

/// Disposal without --evidence and no contradicting assessment keeps its
/// refusal; review declaration flags take only their values.
#[test]
fn defaults_apply_only_where_the_record_says_them() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool(cwd);
    let before = events(cwd);
    let (code, refused) = json(
        cwd,
        &[
            "hypothesis",
            "dispose",
            "@h1",
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "No",
        ],
        None,
    );
    assert_ne!(code, 0, "{refused:#}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Cite a valid observation"),
        "{refused:#}"
    );
    assert_eq!(events(cwd), before);

    let (code, receipt) = json(cwd, &["batch", "-"], Some(&commands(0, 3)));
    assert_eq!(code, 0, "{receipt:#}");
    let before = events(cwd);
    let (code, refused) = json(
        cwd,
        &[
            "review",
            "submit",
            "@c1",
            "--verdict",
            "supports",
            "--method",
            "Read",
            "--isolation",
            "fresh_context_unblinded",
            "--read-other-reviews",
            "maybe",
        ],
        None,
    );
    assert_eq!(code, 2, "{refused:#}");
    assert_eq!(refused["error"]["path"], "--read-other-reviews");
    assert_eq!(events(cwd), before);
    let (code, reviewed) = json(
        cwd,
        &[
            "review",
            "submit",
            "@c1",
            "--verdict",
            "supports",
            "--method",
            "Read",
            "--isolation",
            "fresh_context_unblinded",
            "--work-kind",
            "independent_interpretation",
            "--prior-involvement",
            "none",
            "--read-other-reviews",
            "no",
        ],
        None,
    );
    assert_eq!(code, 0, "{reviewed:#}");
    assert!(
        !reviewed["warnings"]
            .to_string()
            .contains("does not declare context"),
        "{reviewed:#}"
    );
    let review = reviewed["created"][0]["id"].as_str().unwrap();
    let context = declarations(cwd, review);
    assert_eq!(context["work_kind"]["value"], "independent_interpretation");
    assert_eq!(context["prior_involvement"]["value"], serde_json::json!([]));
    assert_eq!(context["read_other_reviews"]["value"], false);
}

/// bn-11k5: a batch that records the retrospective and closes in one
/// transaction replays when resent after the close. The account binds the
/// head it read; the resend rebuilds it at that snapshot, so it sends the
/// same request and gets the first receipt instead of a key-reuse refusal.
/// A single `retrospective record` resent after a later commit replays too.
#[test]
fn a_one_transaction_close_with_its_retrospective_replays_after_the_close() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, _) = pool(cwd);
    let (code, receipt) = json(cwd, &["batch", "-"], Some(&commands(0, 5)));
    assert_eq!(code, 0, "{receipt:#}");
    let close = commands(5, 7);
    let (code, first) = json(cwd, &["batch", "-", "--command-id", "close"], Some(&close));
    assert_eq!(code, 0, "{first:#}");
    assert!(first["parts"].is_null(), "one transaction: {first:#}");
    assert_eq!(lifecycle(cwd, &case), "closed");
    let after = events(cwd);
    let (code, again) = json(cwd, &["batch", "-", "--command-id", "close"], Some(&close));
    assert_eq!(code, 0, "{again:#}");
    assert_eq!(again["result"], "already_committed", "{again:#}");
    assert_eq!(again["transaction_id"], first["transaction_id"]);
    assert_eq!(events(cwd), after);

    // A single account, then a later commit, then the same account again.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, evidence) = pool(cwd);
    let (code, receipt) = json(cwd, &["batch", "-"], Some(&commands(0, 5)));
    assert_eq!(code, 0, "{receipt:#}");
    let account = [
        "retrospective",
        "record",
        "--command-id",
        "account",
        "--method",
        "Log tracing",
        "--worked",
        "Read the log in order",
        "--none-misled",
        "Every step held",
        "--residual",
        "One log of one job",
        "--costs",
        "Ten minutes",
        "--no-lesson-reason",
        "One log teaches nothing portable",
    ];
    let (code, first) = json(cwd, &account, None);
    assert_eq!(code, 0, "{first:#}");
    let (code, noted) = json(
        cwd,
        &["note", "add", "Read twice", "--on", &evidence["o1"]],
        None,
    );
    assert_eq!(code, 0, "{noted:#}");
    let after = events(cwd);
    let (code, again) = json(cwd, &account, None);
    assert_eq!(code, 0, "{again:#}");
    assert_eq!(again["result"], "already_committed", "{again:#}");
    assert_eq!(again["transaction_id"], first["transaction_id"]);
    assert_eq!(events(cwd), after);
}

#[test]
fn case_finish_guides_review_then_prints_an_editable_atomic_batch() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (case, _) = pool(cwd);
    let finish = || {
        let (code, result) = json(cwd, &["--read-only", "case", "finish"], None);
        assert_eq!(code, 0, "{result:#}");
        result
    };

    let before = events(cwd);
    let exploring = finish();
    assert_eq!(exploring["status"], "no_answer");
    assert!(exploring.get("batch_template").is_none());
    assert_eq!(events(cwd), before);

    let (code, _) = json(cwd, &["batch", "-"], Some(&commands(0, 2)));
    assert_eq!(code, 0);
    let before = events(cwd);
    let blocked = finish();
    assert_eq!(blocked["status"], "blocked");
    assert!(blocked.get("batch_template").is_none());
    assert!(
        blocked["finishing"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .any(|step| step["step"] == "answer_not_reviewed"
                && step["review_routes"]["independent"].is_object()),
        "{blocked:#}"
    );
    let (code, text) = inv(cwd, &["case", "finish"], None);
    assert_eq!(code, 0);
    assert!(text.contains("Review routes") && text.contains("investigation"));
    assert_eq!(events(cwd), before);

    std::fs::write(cwd.join("casework/local/reading-guide.enabled"), "").unwrap();
    let review = commands(2, 5);
    let (code, receipt) = json(cwd, &["batch", "-"], Some(&review));
    assert_eq!(code, 0, "{receipt:#}");
    assert!(receipt.get("reading_guide").is_none());
    let (code, pause) = inv(
        cwd,
        &[
            "case",
            "pause",
            "--reason",
            "Wait for the scheduled handoff",
        ],
        None,
    );
    assert_eq!(code, 0);
    assert!(
        pause.contains(&format!("web reading guide for {case}")),
        "{pause}"
    );
    let paused = finish();
    assert_eq!(paused["status"], "paused");
    assert!(paused.get("batch_template").is_none());
    let (code, _) = inv(
        cwd,
        &["case", "reopen", "--reason", "The handoff window started"],
        None,
    );
    assert_eq!(code, 0);

    let expected_snapshot = events(cwd);
    let ready = finish();
    assert_eq!(ready["status"], "template", "{ready:#}");
    assert_eq!(ready["case_id"], case);
    assert_eq!(events(cwd), expected_snapshot);
    let template = &ready["batch_template"];
    let run_batch = |key: &str| {
        let argv = template[key]
            .as_array()
            .unwrap()
            .iter()
            .skip(1)
            .map(|word| word.as_str().unwrap())
            .chain(["--json"])
            .collect::<Vec<_>>();
        let (code, stdout, stderr) = run(cwd, &argv, None);
        let receipt: Value = serde_json::from_str(&stdout)
            .unwrap_or_else(|error| panic!("{error}: {stdout}\n{stderr}"));
        (code, receipt)
    };
    let file = cwd.join(template["file"].as_str().unwrap());
    let lines = template["lines"]
        .as_array()
        .unwrap()
        .iter()
        .map(|line| line.as_str().unwrap())
        .collect::<Vec<_>>()
        .join("\n");
    assert!(
        lines.contains("--retrospective-ref @finish-retro"),
        "{lines}"
    );
    assert!(
        lines.contains("question resolve") && lines.contains("--answer ''"),
        "{lines}"
    );
    assert!(
        !lines.contains("review submit") && !lines.contains("conclusion validate"),
        "{lines}"
    );
    std::fs::write(&file, &lines).unwrap();
    let (code, refusal) = run_batch("apply_argv");
    assert_ne!(code, 0, "{refusal:#}");
    assert_eq!(events(cwd), expected_snapshot);

    let mut filled = lines;
    for (flag, argument) in [
        ("answer", "The callback held conn-7 until it returned"),
        ("method", "Log tracing"),
        (
            "worked",
            "Correlating checkout and release by connection ID",
        ),
        (
            "none-misled",
            "Both observed branches remained consistent with the log",
        ),
        ("residual", "Only one timed-out job appears in this log"),
        ("costs", "Ten minutes spent reading the log"),
        (
            "no-lesson-reason",
            "The tracing method was already documented",
        ),
        ("outcome", "answered"),
        (
            "reason",
            "The reviewed timeline explains the delay in this job",
        ),
    ] {
        let blank = format!("--{flag} ''");
        assert!(filled.contains(&blank), "missing {blank} in {filled}");
        filled = filled.replace(&blank, &format!("--{flag} '{argument}'"));
    }
    std::fs::write(&file, &filled).unwrap();
    let (code, dry_run) = run_batch("dry_run_argv");
    assert_eq!(code, 0, "{dry_run:#}");
    assert_eq!(events(cwd), expected_snapshot);
    assert!(dry_run.get("reading_guide").is_none());
    let (code, receipt) = run_batch("apply_argv");
    assert_eq!(code, 0, "{receipt:#}");
    assert_eq!(receipt["reading_guide"]["case_id"], case);
    let (code, replay) = run_batch("apply_argv");
    assert_eq!(code, 0, "{replay:#}");
    assert!(replay.get("reading_guide").is_none());
    assert_eq!(events(cwd), expected_snapshot + 1);
    assert_eq!(lifecycle(cwd, &case), "closed");

    let closed = finish();
    assert_eq!(closed["status"], "closed");
    assert!(closed.get("batch_template").is_none());
    assert_eq!(closed["report_step"]["steps"][0]["step"], "draft");
    assert_eq!(events(cwd), expected_snapshot + 1);
}

#[test]
fn a_committed_close_points_to_an_editable_report_once() {
    for mode in ["single", "batch", "concise"] {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path();
        let (case, _) = pool(cwd);
        let single = mode == "single";
        let (code, setup) = inv(
            cwd,
            &["batch", "-"],
            Some(&commands(0, if single { 6 } else { 5 })),
        );
        assert_eq!(code, 0, "{setup}");
        assert!(!setup.contains("report draft --starter"));
        let mut args = if single {
            vec![
                "case",
                "close",
                "--answer",
                "The callback wait held conn-7",
                "--outcome",
                "answered",
                "--reason",
                "The log settles it",
                "--retrospective-ref",
                "@r1",
            ]
        } else {
            vec!["batch", "-"]
        };
        if mode == "concise" {
            args.push("--concise");
        }
        args.extend(["--command-id", "last-close"]);
        let lines = commands(5, 7);
        let input = (!single).then_some(lines.as_str());
        let (code, closed) = inv(cwd, &args, input);
        assert_eq!(code, 0, "{closed}");
        assert!(
            closed.contains(&format!("--case {case} report draft --starter")),
            "{closed}"
        );
        assert!(closed.contains("report submit FILE"), "{closed}");
        let (code, replay) = inv(cwd, &args, input);
        assert_eq!(code, 0, "{replay}");
        assert!(!replay.contains("report draft --starter"), "{replay}");
    }
}
