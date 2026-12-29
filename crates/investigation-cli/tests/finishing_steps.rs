//! bn-2p6n (ADR 0031): `next` leads a case from a recorded conclusion to its
//! close. Each finishing step is a gap (slice-gaps.v3) with a runnable
//! command that names the case's real IDs; `next` names exactly one step at a
//! time, in the order of the work, and nothing once the case is closed. The
//! batch receipt's closing `Next:` line names the first step, and `next
//! --format json` carries every step as `finishing`, the order the draft
//! banner of ADR 0028 reads. Each run logs its command and output; `cargo
//! test --test finishing_steps -- --nocapture` shows the walk.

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

fn text(cwd: &Path, args: &[&str]) -> String {
    let args = [&["--workspace", "casework", "--actor", ACTOR], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    stdout
}

fn json_of(cwd: &Path, args: &[&str]) -> Value {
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
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn batch(cwd: &Path, lines: &str) -> (Value, String) {
    let args = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "--format",
        "json",
        "batch",
        "-",
    ];
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    assert_eq!(code, 0, "{lines}\n{stdout}\n{stderr}");
    (serde_json::from_str(&stdout).unwrap(), stderr)
}

fn start(cwd: &Path) -> String {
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
    json_of(cwd, &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned()
}

fn ids(receipt: &Value) -> BTreeMap<String, String> {
    receipt["items"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(label, id)| (label.clone(), id.as_str().unwrap().to_owned()))
        .collect()
}

fn strings(value: &Value) -> Vec<String> {
    value
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap().to_owned())
        .collect()
}

/// One `next`: its first recommendation's rule, the commands it gives, and
/// the finishing steps (rule, ready) in order.
struct Next {
    json: Value,
    text: String,
}

impl Next {
    fn read(cwd: &Path) -> Self {
        Self {
            json: json_of(cwd, &["next"]),
            text: text(cwd, &["next"]),
        }
    }

    fn first_rule(&self) -> Option<&str> {
        self.json["recommendations"][0]["rule_id"].as_str()
    }

    /// The first recommendation's commands, as argv without the workspace.
    fn commands(&self) -> Vec<Vec<String>> {
        let recommendation = &self.json["recommendations"][0];
        let step = recommendation["finishing_step"].as_u64().unwrap() as usize;
        let finishing = &self.json["finishing"]["steps"][step - 1];
        assert_eq!(finishing["rule_id"], recommendation["rule_id"]);
        finishing["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(|command| strings(&command["args"]))
            .collect()
    }

    fn steps(&self) -> Vec<(String, bool)> {
        self.json["finishing"]["steps"]
            .as_array()
            .map(|steps| {
                steps
                    .iter()
                    .map(|step| {
                        (
                            step["rule_id"].as_str().unwrap().to_owned(),
                            step["ready"].as_bool().unwrap(),
                        )
                    })
                    .collect()
            })
            .unwrap_or_default()
    }
}

/// Run an advised command, filling its placeholders.
fn follow(cwd: &Path, argv: &[String], fill: &[(&str, &str)]) -> Value {
    let words: Vec<String> = argv
        .iter()
        .map(|word| {
            fill.iter()
                .find(|(placeholder, _)| placeholder == word)
                .map_or_else(|| word.clone(), |(_, value)| (*value).to_owned())
        })
        .collect();
    for word in &words {
        assert!(
            ![
                "TEXT",
                "WHY",
                "VERDICT",
                "ISOLATION",
                "REV_ID",
                "RETRO_ID",
                "NAME"
            ]
            .contains(&word.as_str()),
            "unfilled {word} in {words:?}"
        );
    }
    let words: Vec<&str> = words.iter().map(String::as_str).collect();
    json_of(cwd, &words)
}

fn v(words: &[&str]) -> Vec<String> {
    words.iter().map(|word| (*word).to_owned()).collect()
}

const RIVALS: &str = "conclusion.rivals_unaddressed";
const CONTRADICTED: &str = "hypothesis.contradicted_still_live";
const CANDIDATE: &str = "conclusion.candidate_not_in_review";
const REVIEW_READY: &str = "conclusion.review_ready_not_validated";
const WOULD_CHANGE: &str = "conclusion.nothing_would_change_it";
const QUESTION: &str = "question.answer_recorded_but_open";
const RETROSPECTIVE: &str = "case.ready_to_close_without_retrospective";
const CLOSE: &str = "case.answered_not_closed";

fn pool(cwd: &Path, relations: &str) -> (BTreeMap<String, String>, Value) {
    let source = start(cwd);
    let (receipt, _) = batch(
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
    );
    let mut ids = ids(&receipt);
    let before = Next::read(cwd);
    assert_eq!(
        before.json.get("finishing"),
        None,
        "no answer, no finishing"
    );
    assert!(
        before.steps().is_empty()
            && !before.json["recommendations"]
                .as_array()
                .unwrap()
                .iter()
                .any(|item| item["finishing_step"].is_u64())
    );
    let (receipt, _) = batch(
        cwd,
        &format!(
            "c1: conclusion add 'The callback wait held the connection' \\
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' {relations}\n"
        ),
    );
    ids.extend(self::ids(&receipt));
    (ids, receipt)
}

/// The pool case walked from its conclusion to its close, doing exactly what
/// `next` names each time. Its conclusion confirms h1 and leaves h2 open.
#[test]
fn next_walks_the_pool_case_from_its_conclusion_to_its_close() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, receipt) = pool(cwd, "--confirms @h1");
    let id = |label: &str| ids[label].clone();
    let (c1, h1, h2, o3, a2) = (id("c1"), id("h1"), id("h2"), id("o3"), id("a2"));

    // The receipt names the first step.
    let step = &receipt["next_finishing_step"];
    assert_eq!(step["rule_id"], RIVALS);
    assert_eq!(step["position"], 1);
    assert_eq!(
        strings(&step["commands"][0]["args"]),
        v(&[
            "conclusion",
            "amend",
            &c1,
            "--confirms",
            &h1,
            "--rules-out",
            &h2,
            "--reason",
            "TEXT"
        ])
    );
    let full = strings(&step["commands"][0]["argv"]);
    assert_eq!(full[0], "investigation");
    assert!(full.ends_with(&strings(&step["commands"][0]["args"])));

    // 1. Name the rival it sets aside.
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(RIVALS));
    assert_eq!(
        next.steps(),
        [
            (RIVALS.into(), true),
            (CANDIDATE.into(), false),
            (QUESTION.into(), false),
            (RETROSPECTIVE.into(), false),
            (CLOSE.into(), false)
        ]
    );
    assert!(
        next.text
            .contains("Finishing: 5 steps between this case and a final answer:")
    );
    follow(
        cwd,
        &next.commands()[0],
        &[("TEXT", "The release line rules out the leak")],
    );

    // 2. Rule the contradicted rival out.
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(CONTRADICTED));
    assert_eq!(
        next.commands(),
        [v(&[
            "hypothesis",
            "dispose",
            &h2,
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "TEXT",
            "--evidence",
            &a2,
            "--evidence",
            &o3
        ])]
    );
    follow(cwd, &next.commands()[0], &[("TEXT", "conn-7 came back")]);

    // 3. Review the answer: request, review, validate.
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(CANDIDATE));
    let commands = next.commands();
    assert_eq!(commands.len(), 3);
    follow(cwd, &commands[0], &[]);
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(REVIEW_READY));
    let review = follow(
        cwd,
        &next.commands()[0],
        &[
            ("VERDICT", "supports"),
            ("TEXT", "Re-read the log"),
            ("ISOLATION", "same_session_self_review"),
        ],
    );
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(REVIEW_READY));
    assert_eq!(
        next.commands(),
        [v(&["conclusion", "validate", &c1, "--review", &review])],
        "the review's real ID"
    );
    follow(cwd, &next.commands()[0], &[]);

    // 4. Resolve the question with the answer.
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(QUESTION));
    follow(
        cwd,
        &next.commands()[0],
        &[("TEXT", "The callback wait held conn-7")],
    );

    // 5. Record the retrospective.
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(RETROSPECTIVE));
    assert_eq!(next.commands()[0], v(&["retrospective", "draft"]));
    follow(
        cwd,
        &next.commands()[1],
        &[
            ("NAME", "Log tracing"),
            ("TEXT", "Read the log line by line"),
            ("WHY", "Nothing misled; one log"),
        ],
    );

    // 6. Close.
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(CLOSE));
    assert_eq!(next.steps(), [(CLOSE.into(), true)]);
    follow(cwd, &next.commands()[0], &[("TEXT", "Answered")]);

    // Closed: nothing.
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), None);
    assert_eq!(next.json.get("finishing"), None);
    assert!(!next.text.contains("Finishing:"));
}

/// bn-3ski, found in bn-7mpc: a supporting review arrived while the answer
/// still left a rival unaddressed, the closer amended the answer, the
/// review went stale and validation was refused. Once a current review
/// supports the answer, `next` leads with validating on it and no longer
/// asks for an amend; an amend still goes through, but its receipt and its
/// dry run say that it makes the review stale and that validate comes
/// first. Validating first lets the case close.
#[test]
fn a_supporting_review_leads_with_validate_and_an_amend_says_it_stales_it() {
    let review_case = |cwd: &Path| {
        let (ids, _) = pool(cwd, "--confirms @h1");
        let c1 = ids["c1"].clone();
        // The rival is still open: next asks to amend the answer.
        assert_eq!(Next::read(cwd).first_rule(), Some(RIVALS));
        text(cwd, &["conclusion", "request-review", &c1]);
        let review = json_of(
            cwd,
            &[
                "review",
                "submit",
                &c1,
                "--verdict",
                "supports",
                "--method",
                "Re-read the log",
                "--isolation",
                "same_session_self_review",
            ],
        )["created"][0]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        (ids, review)
    };

    // Support, then amend: the amend is not refused, and it warns.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, review) = review_case(cwd);
    let c1 = ids["c1"].clone();
    let next = Next::read(cwd);
    let finishing: Vec<String> = next.steps().into_iter().map(|(rule, _)| rule).collect();
    assert!(
        !finishing.contains(&RIVALS.to_owned()) && !finishing.contains(&WOULD_CHANGE.to_owned()),
        "no amend is advised over a supporting review: {finishing:?}"
    );
    let validate = next.json["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["rule_id"] == REVIEW_READY)
        .unwrap_or_else(|| panic!("{:#}", next.json["finishing"]));
    assert_eq!(validate["ready"], true, "{validate:#}");
    assert_eq!(
        strings(&validate["commands"][0]["args"]),
        v(&["conclusion", "validate", &c1, "--review", &review])
    );
    assert!(
        validate["summary"]
            .as_str()
            .unwrap()
            .contains("before any amend, which would make the review stale"),
        "{validate:#}"
    );
    // The first finishing step `next` names is the validation.
    let first_finishing = next.json["recommendations"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["finishing_step"].is_u64())
        .unwrap();
    assert_eq!(first_finishing["rule_id"], REVIEW_READY);
    let warning = format!(
        "{review} supports revision 2 of {c1}; this amend makes it stale, so {c1} cannot be validated on it. Validate first (investigation conclusion validate {c1} --review {review}), or ask for a new review of the amended answer."
    );
    let amend = [
        "conclusion",
        "amend",
        c1.as_str(),
        "--rules-out",
        ids["h2"].as_str(),
        "--confirms",
        ids["h1"].as_str(),
        "--reason",
        "Name the rival",
    ];
    let dry = json_of(cwd, &[&amend[..], &["--dry-run"]].concat());
    assert!(
        strings(&dry["warnings"]).contains(&warning),
        "{:#}",
        dry["warnings"]
    );
    let receipt = json_of(cwd, &amend);
    assert!(
        strings(&receipt["warnings"]).contains(&warning),
        "{:#}",
        receipt["warnings"]
    );
    // The amended answer has no current supporting review: no warning on a
    // second amend.
    let again = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &c1,
            "--would-change",
            "A free connection during the wait",
            "--reason",
            "Say what would change it",
        ],
    );
    assert!(
        !strings(&again["warnings"])
            .iter()
            .any(|line| line.contains("makes it stale")),
        "{again:#}"
    );

    // Support, then validate: the case closes, following `next`.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, review) = review_case(cwd);
    let c1 = ids["c1"].clone();
    text(cwd, &["conclusion", "validate", &c1, "--review", &review]);
    let mut rules = Vec::new();
    for _ in 0..8 {
        let next = Next::read(cwd);
        let Some(item) = next.json["recommendations"]
            .as_array()
            .unwrap()
            .iter()
            .find(|item| item["finishing_step"].is_u64())
        else {
            break;
        };
        let rule = item["rule_id"].as_str().unwrap().to_owned();
        let step = item["finishing_step"].as_u64().unwrap() as usize;
        let commands = &next.json["finishing"]["steps"][step - 1]["commands"];
        let argv: Vec<Vec<String>> = commands
            .as_array()
            .unwrap()
            .iter()
            .map(|command| strings(&command["args"]))
            .collect();
        let fill = [
            ("TEXT", "The callback wait held conn-7"),
            ("NAME", "Log tracing"),
            ("WHY", "Nothing misled; one log"),
        ];
        let mut last = Value::Null;
        for words in &argv {
            if words[..2] == ["retrospective", "draft"] {
                continue;
            }
            last = follow(cwd, words, &fill);
        }
        if rule == RETROSPECTIVE {
            assert!(last["created"].is_array(), "{last:#}");
        }
        rules.push(rule);
    }
    assert_eq!(rules.last().map(String::as_str), Some(CLOSE), "{rules:?}");
    // Closed: nothing is left to finish.
    assert_eq!(Next::read(cwd).json.get("finishing"), None);
}

/// A conclusion with no explanation to confirm: the change condition is
/// asked first, but it does not hold back the review, and validating the
/// answer settles it.
#[test]
fn an_answer_without_rivals_is_reviewed_resolved_and_closed() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let lines = |source: &str| {
        format!(
            "q1: question add 'What held the connection?'\n\
             o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source {source} --lines 1-2\n\
             c1: conclusion add 'The callback wait held the connection' --support @o1 --scope 'This log' --caveat 'One log'\n"
        )
    };
    let source = start(cwd);
    let (receipt, _) = batch(cwd, &lines(&source));
    let c1 = ids(&receipt)["c1"].clone();
    assert_eq!(receipt["next_finishing_step"]["rule_id"], WOULD_CHANGE);

    // The text receipt's closing line names the same step, with its command.
    let other = tempfile::tempdir().unwrap();
    let source = start(other.path());
    let (code, stdout, stderr) = run(
        other.path(),
        &["--workspace", "casework", "--actor", ACTOR, "batch", "-"],
        Some(&lines(&source)),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let output = format!("{stdout}{stderr}");
    let next_line = output
        .lines()
        .rev()
        .find(|line| line.starts_with("Next: "))
        .unwrap();
    assert!(
        next_line.starts_with("Next: Conclusion concl-")
            && next_line.contains(" records nothing that would change it: say what observation would. Run: investigation --workspace ")
            && next_line.contains(" conclusion amend concl-")
            && next_line.ends_with(" --would-change TEXT --reason TEXT"),
        "{next_line}"
    );

    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(WOULD_CHANGE));
    assert_eq!(
        next.steps(),
        [
            (WOULD_CHANGE.into(), true),
            (CANDIDATE.into(), true),
            (QUESTION.into(), false),
            (RETROSPECTIVE.into(), false),
            (CLOSE.into(), false)
        ]
    );
    let review = &next.json["recommendations"][1];
    assert_eq!(review["rule_id"], CANDIDATE);

    json_of(cwd, &["conclusion", "request-review", &c1]);
    let created = json_of(
        cwd,
        &[
            "review",
            "submit",
            &c1,
            "--verdict",
            "supports",
            "--method",
            "Re-read",
            "--isolation",
            "same_session_self_review",
        ],
    );
    let rev = created["created"][0]["id"].as_str().unwrap();
    json_of(cwd, &["conclusion", "validate", &c1, "--review", rev]);

    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(QUESTION));
    assert!(
        !next.steps().iter().any(|(rule, _)| rule == WOULD_CHANGE),
        "validated: not asked to amend"
    );
    follow(cwd, &next.commands()[0], &[("TEXT", "The callback wait")]);
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(RETROSPECTIVE));
    follow(
        cwd,
        &next.commands()[1],
        &[
            ("NAME", "Log tracing"),
            ("TEXT", "Read the log"),
            ("WHY", "One log"),
        ],
    );
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(CLOSE));
    follow(cwd, &next.commands()[0], &[("TEXT", "Answered")]);
    assert_eq!(Next::read(cwd).first_rule(), None);
}

/// The dogfood shape: one explanation confirmed, three rivals ruled out on
/// contradicting evidence but still proposed. Each is disposed in turn, in
/// creation order, before the review is offered.
#[test]
fn several_ruled_out_rivals_are_disposed_one_at_a_time_before_review() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let source = start(cwd);
    let (receipt, _) = batch(
        cwd,
        &format!(
            "\
o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source {source} --lines 1-2
o2: observation add 'Job 41 released conn-7 only when the callback arrived' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' --falsifier 'A free connection during the wait'
h2: hypothesis add 'A leak elsewhere exhausted the pool'
h3: hypothesis add 'The pool was sized at zero'
h4: hypothesis add 'The database refused connections'
a1: assessment add @h1 --relation supports --evidence @o1 --reason 'The wait spans the timeout'
a2: assessment add @h2 --relation contradicts --evidence @o2 --reason 'conn-7 came back'
a3: assessment add @h3 --relation contradicts --evidence @o1 --reason 'conn-7 was checked out'
a4: assessment add @h4 --relation contradicts --evidence @o1 --reason 'The checkout succeeded'
c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 \\
    --scope 'This log' --caveat 'One log' --confirms @h1 --rules-out @h2 --rules-out @h3 --rules-out @h4
"
        ),
    );
    let ids = ids(&receipt);
    assert_eq!(receipt["next_finishing_step"]["rule_id"], CONTRADICTED);
    for rival in ["h2", "h3", "h4"] {
        let next = Next::read(cwd);
        assert_eq!(next.first_rule(), Some(CONTRADICTED), "{rival}");
        let disposing: Vec<_> = next.json["recommendations"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|item| item["rule_id"] == CONTRADICTED)
            .map(|item| item["subject_refs"][0]["id"].as_str().unwrap().to_owned())
            .collect();
        assert_eq!(disposing[0], ids[rival], "creation order");
        assert!(
            next.steps()
                .iter()
                .any(|(rule, ready)| rule == CANDIDATE && !ready),
            "the review waits"
        );
        follow(
            cwd,
            &next.commands()[0],
            &[("TEXT", "Ruled out by the log")],
        );
    }
    let next = Next::read(cwd);
    assert_eq!(next.first_rule(), Some(CANDIDATE));
}

/// The JSON shape the draft banner reads.
#[test]
fn the_finishing_steps_json_is_ordered_and_complete() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, _) = pool(cwd, "--confirms @h1");
    let next = json_of(cwd, &["next"]);
    let finishing = &next["finishing"];
    assert_eq!(finishing["schema_version"], "inv.finishing.v1");
    assert_eq!(finishing["rule_version"], "slice-gaps.v10");
    assert_eq!(finishing["status"], "draft");
    assert_eq!(finishing["answer_refs"][0]["id"], ids["c1"]);
    let steps = finishing["steps"].as_array().unwrap();
    for (index, step) in steps.iter().enumerate() {
        assert_eq!(step["position"], index + 1);
        for key in [
            "step",
            "rule_id",
            "ready",
            "subject_refs",
            "summary",
            "commands",
        ] {
            assert!(step.get(key).is_some(), "{key} in {step}");
        }
        for command in step["commands"].as_array().unwrap() {
            for key in ["args", "argv", "fill", "purpose"] {
                assert!(command.get(key).is_some(), "{key} in {command}");
            }
        }
        if step["ready"] == true {
            assert!(step["gap_id"].as_str().unwrap().starts_with("gap:"));
        } else {
            assert!(
                step["waits_for"].is_string()
                    || step["open_inquiry_refs"]
                        .as_array()
                        .is_some_and(|refs| !refs.is_empty())
            );
        }
    }
    let kinds: Vec<_> = steps
        .iter()
        .map(|step| step["step"].as_str().unwrap())
        .collect();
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
    assert_eq!(next["rule_version"], "slice-next.v3");
}

/// bn-1ut7 (dogfood case-28a): an amend keeps the pins it is not given, so a
/// supporting observation corrected since stays cited at its old revision.
/// The amend says so with the exact re-pin; the refused review names it; the
/// finishing step leads with it. After the re-pin, a review of the amended
/// claim validates once review is requested, and `next` says exactly that.
#[test]
fn a_corrected_support_is_re_pinned_before_review_and_validated_after_request_review() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, _) = pool(cwd, "--confirms @h1 --rules-out @h2");
    let id = |label: &str| ids[label].clone();
    let (c1, o1, o2, o3) = (id("c1"), id("o1"), id("o2"), id("o3"));

    // The second support is corrected; then a statement-only amend.
    text(
        cwd,
        &[
            "observation",
            "correct",
            &o2,
            "The pool then ran out of connections, 0 free",
            "--reason",
            "Quote the count",
        ],
    );
    let amended = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &c1,
            "--statement",
            "The callback wait held the only free connection",
            "--reason",
            "Sharper",
        ],
    );
    let repin = v(&[
        "conclusion",
        "amend",
        &c1,
        "--support",
        &o1,
        "--support",
        &o2,
        "--support",
        &o3,
        "--reason",
        &format!("Cite the current revision of {o2}"),
    ]);
    let warning = format!(
        "conclusion.stale_pin: {c1} still cites an older revision: {o2} is cited at revision 1 in its support, but revision 2 is current (material revision). A review of {c1} is refused until it cites the current one. Read what changed, then re-pin: investigation conclusion amend {c1} --support {o1} --support {o2} --support {o3} --reason 'Cite the current revision of {o2}'."
    );
    assert!(
        strings(&amended["warnings"]).contains(&warning),
        "{:#}",
        amended["warnings"]
    );

    // The review is refused, and the refusal names the re-pin.
    let submit = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "--format",
        "json",
        "review",
        "submit",
        &c1,
        "--verdict",
        "supports",
        "--method",
        "Re-read the log",
        "--isolation",
        "same_session_self_review",
    ];
    let (code, stdout, _) = run(cwd, &submit, None);
    assert_ne!(code, 0, "{stdout}");
    let refused: Value = serde_json::from_str(&stdout).unwrap();
    let error = &refused["error"];
    assert_eq!(error["code"], "REVISION_CONFLICT", "{error:#}");
    assert!(
        error["message"].as_str().unwrap().contains(&format!(
            "{c1} cites it at revision 1 in its support, and an amend keeps that pin until the list is given again. Re-pin it, then try again: investigation conclusion amend {c1} --support {o1}"
        )),
        "{error:#}"
    );
    let argv = strings(&error["repair"]["argv"]);
    assert!(argv.ends_with(&repin), "{argv:?}");

    // next leads the answer's step with the re-pin.
    let next = Next::read(cwd);
    let candidate = next.json["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["rule_id"] == CANDIDATE)
        .unwrap_or_else(|| panic!("{:#}", next.json["finishing"]));
    assert_eq!(strings(&candidate["commands"][0]["args"]), repin);
    assert!(
        candidate["summary"]
            .as_str()
            .unwrap()
            .contains(&format!("{o2} is cited at revision 1 in its support")),
        "{candidate:#}"
    );

    // Following it clears the pin: no warning, and the review is accepted.
    let repinned = follow(cwd, &repin, &[]);
    assert!(
        !strings(&repinned["warnings"])
            .iter()
            .any(|warning| warning.starts_with("conclusion.stale_pin")),
        "{:#}",
        repinned["warnings"]
    );
    let (code, stdout, _) = run(cwd, &submit, None);
    assert_eq!(code, 0, "{stdout}");
    let review = serde_json::from_str::<Value>(&stdout).unwrap()["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // Validate on a candidate names request-review.
    let validate = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "--format",
        "json",
        "conclusion",
        "validate",
        &c1,
        "--review",
        &review,
    ];
    let (code, stdout, _) = run(cwd, &validate, None);
    assert_ne!(code, 0, "{stdout}");
    let error = serde_json::from_str::<Value>(&stdout).unwrap()["error"].clone();
    assert!(
        error["message"].as_str().unwrap().contains(&format!(
            "Run investigation conclusion request-review {c1}, then validate again"
        )),
        "{error:#}"
    );
    assert!(
        strings(&error["repair"]["argv"]).ends_with(&v(&["conclusion", "request-review", &c1])),
        "{error:#}"
    );

    // next: request review, then validate on the review already recorded.
    let next = Next::read(cwd);
    let candidate = next.json["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["rule_id"] == CANDIDATE)
        .unwrap_or_else(|| panic!("{:#}", next.json["finishing"]));
    let commands: Vec<Vec<String>> = candidate["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|command| strings(&command["args"]))
        .collect();
    assert_eq!(
        commands,
        vec![
            v(&["conclusion", "request-review", &c1]),
            v(&["conclusion", "validate", &c1, "--review", &review]),
        ]
    );
    for command in &commands {
        follow(cwd, command, &[]);
    }
    let shown = json_of(cwd, &["show", &c1]);
    assert_eq!(
        shown["effective_status"]["recorded"], "validated",
        "{shown:#}"
    );
}

/// bn-32uz: `gaps list` offers a finishing step's gap the commands `next`
/// gives it. A reviewed conclusion whose support was corrected since needs
/// review and cites the older revision: `gaps list` leads with the re-pin, as
/// `next` does, not a review that would be refused. The stale review's gap
/// names the reviewed conclusion, not an unfilled SUBJECT_ID, and supersedes
/// the stale review.
#[test]
fn gaps_list_gives_the_finishing_route_and_fills_the_stale_review_subject() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (ids, _) = pool(cwd, "--confirms @h1 --rules-out @h2");
    let id = |label: &str| ids[label].clone();
    let (c1, o1, o2, o3) = (id("c1"), id("o1"), id("o2"), id("o3"));
    let reviewed = json_of(
        cwd,
        &[
            "review",
            "submit",
            &c1,
            "--verdict",
            "supports",
            "--method",
            "Re-read the log",
            "--isolation",
            "same_session_self_review",
        ],
    );
    let review = reviewed["created"][0]["id"].as_str().unwrap().to_owned();
    text(
        cwd,
        &[
            "observation",
            "correct",
            &o2,
            "The pool then ran out of connections, 0 free",
            "--reason",
            "Quote the count",
        ],
    );

    let listed = json_of(cwd, &["gaps", "list"]);
    let gap = |rule: &str, subject: &str| {
        listed["gaps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|gap| gap["rule_id"] == rule && gap["subject_refs"][0]["id"] == subject)
            .unwrap_or_else(|| panic!("no {rule} on {subject}: {listed:#}"))
            .clone()
    };
    let commands = |gap: &Value| -> Vec<Vec<String>> {
        gap["commands"]
            .as_array()
            .unwrap()
            .iter()
            .map(strings)
            .collect()
    };

    // The conclusion's needs_review: the commands next gives, re-pin first.
    let needs_review = gap("freshness.needs_review", &c1);
    let next = json_of(cwd, &["next"]);
    let step = next["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["gap_id"] == needs_review["gap_id"])
        .unwrap_or_else(|| panic!("{:#}", next["finishing"]));
    let from_next: Vec<Vec<String>> = step["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|command| strings(&command["argv"]))
        .collect();
    assert_eq!(commands(&needs_review), from_next);
    let repin = v(&[
        "conclusion",
        "amend",
        &c1,
        "--support",
        &o1,
        "--support",
        &o2,
        "--support",
        &o3,
        "--reason",
        &format!("Cite the current revision of {o2}"),
    ]);
    let first = &commands(&needs_review)[0];
    assert!(first.ends_with(&repin), "{first:?}");

    // The stale review: a fresh review of c1 that supersedes it.
    let stale = gap("review.stale_read_set", &review);
    let [fresh] = &commands(&stale)[..] else {
        panic!("{stale:#}");
    };
    assert!(!fresh.contains(&"SUBJECT_ID".to_owned()), "{fresh:?}");
    let at = fresh.iter().position(|word| word == "review").unwrap();
    assert_eq!(
        &fresh[at..at + 3],
        &v(&["review", "submit", &c1])[..],
        "{fresh:?}"
    );
    assert!(fresh.ends_with(&v(&["--supersedes", &review])), "{fresh:?}");

    // The text form prints the same routes.
    let listed = text(cwd, &["gaps", "list"]);
    assert!(
        listed.contains(&format!("conclusion amend {c1} --support {o1}")),
        "{listed}"
    );
    assert!(!listed.contains("SUBJECT_ID"), "{listed}");
    assert!(listed.contains(&format!("review submit {c1} ")), "{listed}");
}
