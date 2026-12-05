//! bn-hs4l (ADR 0028 item 8): a report states its own readiness. A case that
//! is not closed opens with "**Draft.** N steps stand between this and a
//! final answer:", one numbered line per kind of step `next` lists for the
//! same snapshot, and "Next step:"; a closed case reads "**Final.**", with
//! whatever outcome. A step about a record the audience may not see is
//! neither counted nor listed. `export` prints the status on stdout, and
//! `--require-final` refuses a draft and writes nothing. Each run logs its
//! command and output; `cargo test --test draft_banner -- --nocapture` shows
//! them.

use std::{
    collections::BTreeMap,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:investigator";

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

fn args<'a>(workspace: &'a str, args: &[&'a str]) -> Vec<&'a str> {
    [&["--workspace", workspace, "--actor", ACTOR], args].concat()
}

fn text(cwd: &Path, workspace: &str, words: &[&str]) -> String {
    let words = args(workspace, words);
    let (code, stdout, stderr) = run(cwd, &words, None);
    assert_eq!(code, 0, "{words:?}\n{stdout}\n{stderr}");
    stdout
}

fn json_of(cwd: &Path, workspace: &str, words: &[&str]) -> Value {
    let mut words = args(workspace, words);
    words.extend(["--format", "json"]);
    let (code, stdout, stderr) = run(cwd, &words, None);
    assert_eq!(code, 0, "{words:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn batch(cwd: &Path, lines: &str) -> Value {
    let words = args("casework", &["--format", "json", "batch", "-"]);
    let (code, stdout, stderr) = run(cwd, &words, Some(lines));
    assert_eq!(code, 0, "{lines}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap()
}

fn ids(receipt: &Value) -> BTreeMap<String, String> {
    receipt["items"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(label, id)| (label.clone(), id.as_str().unwrap().to_owned()))
        .collect()
}

/// The pool case of bn-3n92 with a conclusion that confirms h1 and leaves
/// h2 to be named: the IDs by label, and the case ID.
fn pool(cwd: &Path) -> (BTreeMap<String, String>, String) {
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
    let source = json_of(cwd, "casework", &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let receipt = batch(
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
c1: conclusion add 'The callback wait held the connection' \\
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' \\
    --confirms @h1
"
        ),
    );
    let case = json_of(cwd, "casework", &["brief"])["case"]["id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| receipt["case_id"].as_str().unwrap().to_owned());
    (ids(&receipt), case)
}

/// The kinds of `next`'s finishing steps, each once, in order.
fn next_kinds(cwd: &Path, workspace: &str) -> Vec<String> {
    let next = json_of(cwd, workspace, &["next"]);
    let mut kinds: Vec<String> = next["finishing"]["steps"]
        .as_array()
        .map(|steps| {
            steps
                .iter()
                .map(|step| step["step"].as_str().unwrap().to_owned())
                .collect()
        })
        .unwrap_or_default();
    kinds.dedup();
    kinds
}

/// Words the banner line of each kind of step contains.
fn words_of(kind: &str) -> &'static [&'static str] {
    match kind {
        "reasoning_missing" => &["no recorded reasoning"],
        "alternative_open" => &["still open: "],
        "change_condition_missing" => &["nothing that would change"],
        "answer_needs_review" => &["need review", "needs review", "disputed"],
        "hard_criterion_unknown" => &["hard criteri", "unknown"],
        "answer_not_reviewed" => &["not been reviewed", "not accepted", "proposal is accepted"],
        "question_open" => &["question", "still open."],
        "retrospective_missing" => &["No retrospective is recorded."],
        "case_not_closed" => &["The case is not closed."],
        other => panic!("unknown step kind {other}"),
    }
}

/// The numbered lines of a report's draft banner.
fn banner(report: &str) -> Vec<String> {
    report
        .lines()
        .skip_while(|line| !line.starts_with("**Draft"))
        .skip(1)
        .take_while(|line| !line.is_empty())
        .map(str::to_owned)
        .collect()
}

/// The banner of `report` lists exactly the kinds of step `next` lists, one
/// line each, in the same order.
fn assert_banner_is_next(report: &str, kinds: &[String]) {
    let lines = banner(report);
    assert_eq!(lines.len(), kinds.len(), "{kinds:?}\n{}", lines.join("\n"));
    let head = report
        .lines()
        .find(|line| line.starts_with("**Draft"))
        .unwrap();
    let count = kinds.len();
    // "**Draft.**", or "**Draft: no accepted choice.**" in a decision record.
    let (_, head) = head.split_once(".** ").unwrap();
    assert!(
        head.starts_with(&format!(
            "{count} step{} {} between this and a final ",
            if count == 1 { "" } else { "s" },
            if count == 1 { "stands" } else { "stand" }
        )),
        "{head}"
    );
    for (index, (line, kind)) in lines.iter().zip(kinds).enumerate() {
        assert!(line.starts_with(&format!("{}. ", index + 1)), "{line}");
        assert!(
            words_of(kind).iter().any(|words| line.contains(words)),
            "{kind}: {line}"
        );
    }
}

fn export(cwd: &Path, workspace: &str, kind: &str, audience: &str, out: &str) -> (String, String) {
    let stdout = text(
        cwd,
        workspace,
        &[
            "export",
            "--kind",
            kind,
            "--audience",
            audience,
            "--out",
            out,
        ],
    );
    let report = std::fs::read_to_string(cwd.join(out).join(format!("{kind}.md"))).unwrap();
    (report, stdout)
}

/// The body before the appendix, with the case ID as `CASE` and the
/// closing day as `DAY`.
fn body(report: &str, case: &str) -> String {
    let body = report
        .split("\n## Appendix: records and verification\n")
        .next()
        .unwrap()
        .replace(case, "CASE");
    let mut shown = String::new();
    for line in body.lines() {
        match line.split_once(" on 20") {
            Some((head, _)) if line.starts_with("**Final.** ") => {
                shown.push_str(head);
                shown.push_str(" on DAY.");
            }
            _ => shown.push_str(line),
        }
        shown.push('\n');
    }
    masked_ids(&shown)
}

/// `text` with each record ID that the body gives beside a label, as in
/// "Observation 1 (`obs-3er`)", as `ID`: IDs differ from run to run
/// (bn-10oy).
fn masked_ids(text: &str) -> String {
    let mut out = String::new();
    let mut rest = text;
    while let Some(at) = rest.find("(`") {
        out.push_str(&rest[..at + 2]);
        rest = &rest[at + 2..];
        let end = rest.find('`').unwrap_or(0);
        let word = &rest[..end];
        let is_id = word.split_once('-').is_some_and(|(prefix, id)| {
            !prefix.is_empty()
                && prefix.chars().all(|c| c.is_ascii_lowercase())
                && !id.is_empty()
                && id.chars().all(|c| c.is_ascii_alphanumeric())
        });
        if is_id {
            out.push_str("ID");
            rest = &rest[end..];
        }
    }
    out.push_str(rest);
    out
}

/// `text` equals the golden `name` under `fixtures/report-goldens/pool/`.
/// `INVESTIGATION_BLESS_REPORT_GOLDENS=1` rewrites it.
fn assert_golden(name: &str, text: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/report-goldens/pool")
        .join(name);
    if std::env::var_os("INVESTIGATION_BLESS_REPORT_GOLDENS").is_some() {
        std::fs::write(&path, text).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    assert_eq!(
        expected,
        text,
        "{} differs; INVESTIGATION_BLESS_REPORT_GOLDENS=1 rewrites it",
        path.display()
    );
}

/// DONE WHEN of bn-hs4l: the pool case's draft report lists exactly the
/// steps `next` lists at each stage (conclusion only, reviewed, question
/// resolved), and the closed one reads Final. Each stage's report body is a
/// golden.
#[test]
fn the_pool_case_report_lists_the_steps_next_lists_at_each_stage() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    let id = |label: &str| ids[label].clone();
    let stage = |name: &str, out: &str| {
        let kinds = next_kinds(cwd, "casework");
        let (report, stdout) = export(cwd, "casework", "case-report", "internal", out);
        if kinds.is_empty() {
            assert!(report.contains("\n**Final.** "), "{report}");
            assert!(stdout.contains("\nFinal. "), "{stdout}");
        } else {
            assert_banner_is_next(&report, &kinds);
            let head = report
                .lines()
                .find(|line| line.starts_with("**Draft"))
                .unwrap();
            assert!(
                stdout.contains(&format!(
                    "\n{}",
                    head.replace("**", "").trim_end_matches(':')
                )),
                "{stdout}"
            );
        }
        assert_golden(name, &body(&report, &case));
        // `report` prints the same bytes on stdout, and only them; its
        // stderr names the kind and repeats the status (bn-3hne).
        let words = args("casework", &["report"]);
        let (code, printed, stderr) = run(cwd, &words, None);
        assert_eq!(code, 0, "{stderr}");
        assert_eq!(printed, report);
        assert!(
            stderr.starts_with("Kind: case-report, because no decision is accepted"),
            "{stderr}"
        );
        let first = stdout
            .lines()
            .find(|line| line.starts_with("Final. ") || line.starts_with("Draft"))
            .unwrap();
        assert!(
            stderr.contains(&format!("\n{}", first.split("; Next step").next().unwrap())),
            "{stderr}"
        );
        kinds
    };

    // 1. The conclusion alone.
    let kinds = stage("stage-1-conclusion.case-report-body.md", "report-1");
    assert_eq!(
        kinds,
        [
            "alternative_open",
            "answer_not_reviewed",
            "question_open",
            "retrospective_missing",
            "case_not_closed"
        ]
    );

    // 2. Rival named and ruled out, the answer reviewed and validated.
    text(
        cwd,
        "casework",
        &[
            "conclusion",
            "amend",
            &id("c1"),
            "--confirms",
            &id("h1"),
            "--rules-out",
            &id("h2"),
            "--reason",
            "The release line rules out the leak",
        ],
    );
    text(
        cwd,
        "casework",
        &[
            "hypothesis",
            "dispose",
            &id("h2"),
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "conn-7 came back",
            "--evidence",
            &id("o3"),
        ],
    );
    text(
        cwd,
        "casework",
        &["conclusion", "request-review", &id("c1")],
    );
    let review = json_of(
        cwd,
        "casework",
        &[
            "review",
            "submit",
            &id("c1"),
            "--verdict",
            "supports",
            "--method",
            "Re-read the log",
            "--isolation",
            "same_session_self_review",
        ],
    );
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    text(
        cwd,
        "casework",
        &["conclusion", "validate", &id("c1"), "--review", &review],
    );
    let kinds = stage("stage-2-reviewed.case-report-body.md", "report-2");
    assert_eq!(
        kinds,
        ["question_open", "retrospective_missing", "case_not_closed"]
    );

    // 3. The question resolved with the answer.
    text(
        cwd,
        "casework",
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            &id("c1"),
        ],
    );
    let kinds = stage("stage-3-resolved.case-report-body.md", "report-3");
    assert_eq!(kinds, ["retrospective_missing", "case_not_closed"]);

    // 4. Closed: Final, and --require-final writes it.
    let retrospective = json_of(
        cwd,
        "casework",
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
    text(
        cwd,
        "casework",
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
    let kinds = stage("stage-4-closed.case-report-body.md", "report-4");
    assert!(kinds.is_empty());
    text(
        cwd,
        "casework",
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            "final",
            "--require-final",
        ],
    );
    assert!(cwd.join("final/case-report.md").is_file());
}

/// `--require-final` on a draft: exit 5, the steps listed, nothing written,
/// for every report kind; `report --require-final` refuses with the same
/// code and text (bn-3hne).
#[test]
fn require_final_refuses_a_draft_and_writes_nothing() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    for kind in ["case-report", "analysis-report", "decision-record"] {
        let out = format!("refused-{kind}");
        let words = args(
            "casework",
            &[
                "export",
                "--kind",
                kind,
                "--audience",
                "internal",
                "--out",
                &out,
                "--require-final",
            ],
        );
        let (code, stdout, stderr) = run(cwd, &words, None);
        assert_eq!(code, 5, "{stdout}\n{stderr}");
        assert!(stdout.is_empty(), "{stdout}");
        assert!(!cwd.join(&out).exists(), "nothing is written");
        let short = kind.split('-').next().unwrap();
        let words = args(
            "casework",
            &[
                "report",
                "--kind",
                short,
                "--require-final",
                "--out",
                "refused.md",
            ],
        );
        let (report_code, report_stdout, report_stderr) = run(cwd, &words, None);
        assert_eq!(report_code, 5, "{report_stderr}");
        assert!(report_stdout.is_empty(), "{report_stdout}");
        // The same code and text, with only the noun that would be a draft.
        assert_eq!(
            report_stderr,
            stderr.replacen("so the export would be", "so the report would be", 1)
        );
        assert!(report_stderr.contains("so the report would be a draft"));
        assert!(!cwd.join("refused.md").exists(), "nothing is written");
        if kind == "case-report" {
            let workspace = cwd.join("casework");
            let shown = stderr
                .replace(&workspace.to_string_lossy().into_owned(), "WORKSPACE")
                .replace(&case, "CASE")
                .replace(&ids["c1"], "CONCL");
            // The answer only its author acted on: both review routes, and
            // what the report then says (bn-13gs).
            assert!(
                shown.contains("--isolation same_session_self_review"),
                "{shown}"
            );
            assert!(shown.contains(" brief > review.md"), "{shown}");
            assert_golden("require-final-refusal.txt", &shown);
        }
        assert!(
            stderr.starts_with(
                "--require-final: The case is not final, so the export would be a draft, and \
                 --require-final asks for a final one. Nothing was written.\nDraft"
            ) && stderr.contains(" 5 steps stand between this and a final "),
            "{stderr}"
        );
    }
}

/// A case closed as inconclusive or abandoned reads Final with that
/// outcome, not Draft.
#[test]
fn an_inconclusive_or_abandoned_close_reads_final() {
    for outcome in ["inconclusive", "abandoned"] {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path();
        let _ = pool(cwd);
        let retrospective = json_of(
            cwd,
            "casework",
            &[
                "retrospective",
                "record",
                "--method",
                "Log tracing",
                "--worked",
                "Little",
                "--none-misled",
                "Nothing misled",
                "--costs",
                "Ten minutes",
                "--no-lesson-reason",
                "A test case",
            ],
        );
        let retrospective = retrospective["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        text(
            cwd,
            "casework",
            &[
                "case",
                "close",
                "--outcome",
                outcome,
                "--reason",
                "Stopped here",
                "--reopen-condition",
                "A second log of the same job",
                "--retrospective-ref",
                &retrospective,
            ],
        );
        for kind in ["case-report", "analysis-report", "decision-record"] {
            let (report, _) = export(cwd, "casework", kind, "internal", &format!("{kind}-out"));
            let phrase = if outcome == "inconclusive" {
                "**Final.** Closed as inconclusive on "
            } else {
                "**Final.** Closed as abandoned on "
            };
            assert!(report.contains(phrase), "{outcome} {kind}:\n{report}");
            assert!(!report.contains("**Draft."), "{report}");
        }
    }
}

/// A step about a record the audience may not see is neither counted nor
/// listed: with the open rival restricted, the internal report drops its
/// line and counts one step fewer; the restricted report keeps it.
#[test]
fn a_step_about_a_withheld_record_is_neither_counted_nor_listed() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    let rival = "A leak elsewhere exhausted the pool";
    let (before, _) = export(cwd, "casework", "case-report", "internal", "before");
    assert!(before.contains(&format!("One alternative is still open: {rival}")));
    let command = json!({
        "schema_version": "inv.command.v1",
        "command_id": "raise-h2",
        "case_id": case,
        "actor": ACTOR,
        "preconditions": [],
        "operations": [{"op": "classification.raise", "payload": {
            "subject_ref": {"id": ids["h2"], "revision": 1},
            "level": "restricted",
            "reason": "Names a customer's service."}}]
    })
    .to_string();
    let words = args("casework", &["record", "--input", "-", "--format", "json"]);
    let (code, stdout, stderr) = run(cwd, &words, Some(&command));
    assert_eq!(code, 0, "{stdout}\n{stderr}");

    let (internal, _) = export(cwd, "casework", "case-report", "internal", "internal");
    assert!(!internal.contains(rival), "{internal}");
    assert!(
        internal.contains("**Draft.** 4 steps stand between this and a final answer:"),
        "{internal}"
    );
    let (restricted, _) = export(cwd, "casework", "case-report", "restricted", "restricted");
    assert!(
        restricted.contains(&format!("One alternative is still open: {rival}")),
        "{restricted}"
    );
    assert!(
        restricted.contains("**Draft.** 5 steps stand between this and a final answer:"),
        "{restricted}"
    );
}

/// Every demo's reports list the kinds of step `next` lists; the choice
/// demo's proposals, with a hard criterion unknown for every option, list
/// that criterion (bn-hs4l, item 5).
#[test]
fn every_demo_report_lists_the_steps_next_lists() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    for scenario in ["debug", "performance", "research", "choice"] {
        let (code, stdout, stderr) = run(cwd, &["demo", "--scenario", scenario, scenario], None);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        let kinds = next_kinds(cwd, scenario);
        assert!(!kinds.is_empty(), "{scenario}");
        for kind in ["case-report", "analysis-report", "decision-record"] {
            let (report, _) = export(
                cwd,
                scenario,
                kind,
                "internal",
                &format!("{scenario}-{kind}"),
            );
            assert_banner_is_next(&report, &kinds);
            assert!(
                report.contains("\nNext step: ") && report.contains(" next` prints the command."),
                "{report}"
            );
        }
        if scenario == "choice" {
            assert!(kinds.contains(&"hard_criterion_unknown".to_owned()));
            let (report, _) = export(cwd, scenario, "decision-record", "internal", "choice-again");
            assert!(
                report.contains(
                    "A hard criterion is unknown for every option: No acknowledged job is lost. \
                     An unknown result is not a pass."
                ),
                "{report}"
            );
            assert!(
                report.contains(
                    "**Draft: no accepted choice.** 6 steps stand between this and a final \
                     decision:\n1. Both proposals need review: the limit on recovery time after \
                     acknowledged enqueue changed from at most 300 seconds to at most 60 seconds \
                     after they were written.\n"
                ),
                "{report}"
            );
            assert!(
                report.contains("\n3. Neither proposal is accepted.\n"),
                "{report}"
            );
            // The step gives one command per option; once one option is
            // known to meet the criterion, it is no longer unknown for every
            // option and the step goes.
            let next = json_of(cwd, scenario, &["next"]);
            let step = next["finishing"]["steps"]
                .as_array()
                .unwrap()
                .iter()
                .find(|step| step["step"] == "hard_criterion_unknown")
                .unwrap()
                .clone();
            assert_eq!(
                step["rule_id"], "decision.hard_criterion_cell_unknown",
                "{step}"
            );
            let commands = step["commands"].as_array().unwrap();
            assert_eq!(commands.len(), 3, "{step}");
            let first: Vec<&str> = commands[0]["args"]
                .as_array()
                .unwrap()
                .iter()
                .map(|word| word.as_str().unwrap())
                .collect();
            assert_eq!(&first[..2], ["comparison", "revise"]);
            assert_eq!(
                commands[0]["fill"],
                json!(["WHY", "OUTCOME", "TEXT"]),
                "{step}"
            );
            let observations = json_of(cwd, scenario, &["observation", "list"]);
            let observation = observations["records"][0]["id"]
                .as_str()
                .unwrap()
                .to_owned();
            text(
                cwd,
                scenario,
                &[
                    "comparison",
                    "revise",
                    first[2],
                    "--evidence",
                    &observation,
                    "--reason",
                    "A crash test showed no lost job",
                    "--outcome",
                    "meets",
                    "--rationale",
                    "Every acknowledged job survived the crash test",
                ],
            );
            assert!(!next_kinds(cwd, scenario).contains(&"hard_criterion_unknown".to_owned()));
        }
    }
}

/// The lead of `report draft`'s finishing steps on an unfinished case.
const UNFINISHED: &str = "The case is not finished. Finish it first, then draft again; hand over a Draft only for the steps that need someone else, and say which.";

/// `report check` on `report`, written to `file`: asserts a pass and
/// returns its stdout.
fn check_passes(cwd: &Path, file: &str, report: &str) -> String {
    std::fs::write(cwd.join(file), report).unwrap();
    text(cwd, "casework", &["report", "check", file])
}

/// bn-1z3i: on an unfinished case, `report draft` names the finishing steps
/// `next` gives, numbered, with their commands and review routes (the
/// disclosed self-review among them), in a material block under the status
/// line and on stderr; its JSON carries next's `finishing` object. `report
/// check` refuses the Draft while a step the investigator can take is left
/// without a reason (bn-3nbw), then passes it and adds one line with the
/// count. On the
/// closed case neither says anything of the kind.
#[test]
fn report_draft_and_check_name_the_finishing_steps_until_the_case_is_closed() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, case) = pool(cwd);
    let id = |label: &str| ids[label].clone();

    // Before: the conclusion alone.
    let next = json_of(cwd, "casework", &["next"]);
    let steps = next["finishing"]["steps"].as_array().unwrap().clone();
    assert!(!steps.is_empty());
    let words = args("casework", &["report", "draft"]);
    let (code, draft, stderr) = run(cwd, &words, None);
    assert_eq!(code, 0, "{stderr}");
    assert!(stderr.starts_with(UNFINISHED), "{stderr}");
    assert!(
        stderr.contains(&format!("{} finishing steps remain", steps.len())),
        "{stderr}"
    );
    // The block sits right under the status line and holds the same text.
    let status = draft.find("\n**Draft.** ").unwrap();
    let after = &draft[status..];
    let block = after.find("~~~material\n").unwrap();
    assert!(after[block..].starts_with(&format!("~~~material\n{UNFINISHED}\n")));
    assert!(!after[..block].contains("## "), "{after}");
    assert!(draft.contains(stderr.trim_end()), "{draft}\n{stderr}");
    // Every step, every command and both review routes, as next gives them.
    for step in &steps {
        assert!(
            draft.contains(&format!("{}. ", step["position"].as_u64().unwrap()))
                && draft.contains(step["summary"].as_str().unwrap()),
            "{step}"
        );
        for command in step["commands"].as_array().unwrap() {
            let argv: Vec<&str> = command["argv"]
                .as_array()
                .unwrap()
                .iter()
                .map(|word| word.as_str().unwrap())
                .collect();
            let tail = argv[argv.len() - 2..].join(" ");
            assert!(draft.contains(&tail), "{tail}\n{draft}");
        }
        if let Some(routes) = step.get("review_routes") {
            assert!(draft.contains("Self-review:"), "{draft}");
            let says = routes["self_review"]["report_says"].as_str().unwrap();
            assert!(draft.contains(says), "{says}\n{draft}");
        }
    }
    assert!(
        steps.iter().any(|step| step.get("review_routes").is_some()),
        "{steps:?}"
    );
    let json = json_of(cwd, "casework", &["report", "draft"]);
    assert_eq!(json["finishing"], next["finishing"]);
    assert_eq!(json["status"], "draft");

    // A Draft still passes, with one line that counts the steps.
    let report = format!(
        "# What held the connection?\n\n\
         **Draft.** Case `{case}`, open. Answer `{c1}`, candidate.\n\n\
         ## Summary\n\nThe callback wait held the connection (`{c1}`). One job in one log.\n\n\
         ## What else we considered\n\n- `{h2}`, a leak elsewhere, is open.\n",
        c1 = id("c1"),
        h2 = id("h2"),
    );
    // bn-3nbw: the steps the investigator can take now refuse the Draft
    // until each is taken or given a reason.
    std::fs::write(cwd.join("draft-1.md"), &report).unwrap();
    let refused_words = args(
        "casework",
        &["report", "check", "draft-1.md", "--format", "json"],
    );
    let (code, stdout, stderr) = run(cwd, &refused_words, None);
    assert_eq!(code, 5, "{stdout}\n{stderr}");
    let refusal: Value = serde_json::from_str(&stdout).unwrap();
    let takeable = refusal["error"]["actual"]["finishing"]["takeable"]
        .as_array()
        .unwrap()
        .clone();
    assert!(!takeable.is_empty(), "{refusal}");
    let mut reasons = Vec::new();
    for step in &takeable {
        reasons.push("--draft-reason".to_owned());
        reasons.push(format!(
            "{}=Left for the test of the step count",
            step["key"].as_str().unwrap()
        ));
    }
    let mut check_words = vec!["report", "check", "draft-1.md"];
    check_words.extend(reasons.iter().map(String::as_str));
    let passed = text(cwd, "casework", &check_words);
    let checked = json_of(cwd, "casework", &check_words);
    assert_eq!(checked["finishing"]["remaining"], json!(steps.len()));
    let next_argv: Vec<&str> = checked["finishing"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert_eq!(
        next_argv[next_argv.len() - 3..],
        ["--case", case.as_str(), "next"]
    );
    let line = format!(
        "Draft: {} finishing steps remain ({}); each step you can take now is left with a reason.",
        steps.len(),
        next_argv.join(" ")
    );
    // Every takeable step has its reason, so the reminder is answered
    // (bn-1xjf).
    assert_eq!(checked["finishing"]["line"], json!(line));
    assert!(
        passed.contains(&format!("\n            {line}\n")),
        "{passed}"
    );

    // Finish the case: rival ruled out, self-review, validate, resolve,
    // retrospective, close.
    text(
        cwd,
        "casework",
        &[
            "conclusion",
            "amend",
            &id("c1"),
            "--confirms",
            &id("h1"),
            "--rules-out",
            &id("h2"),
            "--reason",
            "The release line rules out the leak",
        ],
    );
    text(
        cwd,
        "casework",
        &[
            "hypothesis",
            "dispose",
            &id("h2"),
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "conn-7 came back",
            "--evidence",
            &id("o3"),
        ],
    );
    text(
        cwd,
        "casework",
        &["conclusion", "request-review", &id("c1")],
    );
    let review = json_of(
        cwd,
        "casework",
        &[
            "review",
            "submit",
            &id("c1"),
            "--verdict",
            "supports",
            "--method",
            "Re-read the log",
            "--isolation",
            "same_session_self_review",
        ],
    );
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    text(
        cwd,
        "casework",
        &["conclusion", "validate", &id("c1"), "--review", &review],
    );
    text(
        cwd,
        "casework",
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            &id("c1"),
        ],
    );
    let retrospective = json_of(
        cwd,
        "casework",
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
    text(
        cwd,
        "casework",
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

    // After: no finishing steps, no block, nothing on stderr about them.
    let next = json_of(cwd, "casework", &["next"]);
    assert!(next.get("finishing").is_none_or(Value::is_null), "{next}");
    let (code, draft, stderr) = run(cwd, &words, None);
    assert_eq!(code, 0, "{stderr}");
    assert!(draft.contains("\n**Final.** "), "{draft}");
    assert!(!draft.contains(UNFINISHED), "{draft}");
    assert!(!stderr.contains(UNFINISHED), "{stderr}");
    assert!(
        json_of(cwd, "casework", &["report", "draft"])
            .get("finishing")
            .is_none()
    );
    // A Draft of the closed case passes with no such line.
    let report = format!(
        "# What held the connection?\n\n\
         **Draft.** Case `{case}`, closed. Answer `{c1}`, validated by a self-review in the same session (`{review}`).\n\n\
         ## Summary\n\nThe callback wait held the connection (`{c1}`). One job in one log.\n\n\
         ## What else we considered\n\n- `{h2}`, a leak elsewhere, is ruled out.\n",
        c1 = id("c1"),
        h2 = id("h2"),
    );
    let passed = check_passes(cwd, "draft-2.md", &report);
    assert!(!passed.contains("finishing step"), "{passed}");
    let checked = json_of(cwd, "casework", &["report", "check", "draft-2.md"]);
    assert!(checked.get("finishing").is_none(), "{checked}");

    closed_export_headline_follows_the_report_and_the_draft(cwd, &case, &id("c1"));
}

/// The export headline of a closed case (bn-i2dd).
fn headline(cwd: &Path, out: &str) -> (String, String) {
    let (report, stdout) = export(cwd, "casework", "case-report", "internal", out);
    let line = stdout.lines().nth(2).unwrap_or_default().to_owned();
    let status = report.lines().nth(2).unwrap_or_default().to_owned();
    (line, status)
}

/// bn-i2dd: a closed case reads "Final." only as `report draft` reads it
/// and never contradicts a submitted Draft report. Closed and final, it is
/// unchanged; with a Draft report submitted, the headline says Draft and
/// names it; with an open objection to the answer, it says why it is not
/// final, as `report draft` does, and `--require-final` refuses it.
fn closed_export_headline_follows_the_report_and_the_draft(cwd: &Path, case: &str, c1: &str) {
    let (line, status) = headline(cwd, "closed-final");
    assert!(line.starts_with("Final. Closed as answered on "), "{line}");
    assert!(
        status.starts_with("**Final.** Closed as answered on "),
        "{status}"
    );

    let submitted = json_of(cwd, "casework", &["report", "submit", "draft-2.md"]);
    let report = submitted["report"]["id"].as_str().unwrap().to_owned();
    let (line, status) = headline(cwd, "closed-draft-report");
    assert!(line.starts_with("Draft. Closed as answered on "), "{line}");
    assert!(
        line.contains(&format!(
            ". The submitted report `{report}` is a Draft; nothing else stands between this \
             and a final answer. Next step: `investigation --case {case} report draft` gives \
             the status line of a Final report."
        )),
        "{line}"
    );
    assert!(
        status.starts_with("**Draft.** Closed as answered on "),
        "{status}"
    );

    let objection = json_of(
        cwd,
        "casework",
        &[
            "objection",
            "raise",
            c1,
            "One log of one job does not show the wait holds every time",
            "--scope",
            "The whole conclusion",
            "--severity",
            "material",
            "--would-settle",
            "A second log of the same job",
        ],
    );
    let objection = objection["created"][0]["id"].as_str().unwrap().to_owned();
    let (line, status) = headline(cwd, "closed-objection");
    assert!(
        line.contains(&format!(
            ", but not final: the answer has an open objection (`{objection}`). The submitted \
             report `{report}` is a Draft. Next step: `investigation --case {case} next`"
        )),
        "{line}"
    );
    assert!(!line.contains("Final."), "{line}");
    assert!(
        status.starts_with("**Draft.** Closed as answered on "),
        "{status}"
    );
    let draft = text(cwd, "casework", &["report", "draft"]);
    assert!(
        draft.contains(&format!(
            "Not final: `{c1}` has an open objection (`{objection}`)."
        )),
        "{draft}"
    );
    let words = args(
        "casework",
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--require-final",
            "--out",
            "refused-closed",
        ],
    );
    let (code, stdout, stderr) = run(cwd, &words, None);
    assert_eq!(code, 5, "{stdout}\n{stderr}");
    assert!(stderr.contains("The case is not final"), "{stderr}");
    assert!(!cwd.join("refused-closed").exists(), "nothing is written");
}
