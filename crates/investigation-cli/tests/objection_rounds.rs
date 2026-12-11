//! bn-2zzv (ADR 0030): an objection round costs one supporting review. In
//! the notes-drop dogfood a supporting review with `--answers OBJ` left the
//! objection open; nothing but a hand-written transaction closed it, and that
//! resolution staled the review, so a third review was needed to validate.
//! Every step here is a noun command or a batch line; no JSON transaction.
//! Each step logs its command, exit code and output; `cargo test --
//! --nocapture` shows them.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use investigation_render::{VerifiedSnapshot, ViewPolicy, render};
use investigation_store::{Store, Workspace};
use serde_json::Value;

const ACTOR: &str = "agent:investigator";
const REVIEWER: &str = "agent:reviewer";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

/// One logged run of the binary in `cwd`.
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
        println!("  stdin:\n{}", indent(text));
    }
    println!("  exit {code}");
    if !stdout.trim().is_empty() {
        println!("  stdout:\n{}", indent(&stdout));
    }
    if !stderr.trim().is_empty() {
        println!("  stderr:\n{}", indent(&stderr));
    }
    (code, stdout, stderr)
}

fn indent(text: &str) -> String {
    text.trim_end()
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `args` in the case workspace, as text; asserts success.
fn text(cwd: &Path, args: &[&str]) -> String {
    text_as(cwd, ACTOR, args)
}

fn text_as(cwd: &Path, actor: &str, args: &[&str]) -> String {
    let args = [&["--workspace", "casework", "--actor", actor], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// `args` in the case workspace, as JSON; asserts success.
fn json_of(cwd: &Path, args: &[&str]) -> Value {
    json_as(cwd, ACTOR, args)
}

fn json_as(cwd: &Path, actor: &str, args: &[&str]) -> Value {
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
    assert_eq!(code, 0, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn batch(cwd: &Path, lines: &str) -> String {
    let args = ["--workspace", "casework", "--actor", ACTOR, "batch", "-"];
    let (code, stdout, stderr) = run(cwd, &args, Some(lines));
    assert_eq!(code, 0, "{lines}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// The brief's first line and its overview.
fn state(cwd: &Path) -> (String, Value) {
    let brief = text(cwd, &["brief"]);
    let head = brief.lines().next().unwrap().to_owned();
    let overview = json_of(cwd, &["brief"])["freshness"]["overview"].clone();
    println!("  state: {head}\n  overview: {overview}");
    (head, overview)
}

fn assert_current(cwd: &Path, step: &str) {
    let (head, overview) = state(cwd);
    assert!(head.contains("/ current"), "after {step}: {head}");
    assert_eq!(overview["needs_review"], 0, "after {step}: {overview}");
    assert_eq!(overview["disputed"], 0, "after {step}: {overview}");
    assert_eq!(overview["affected"], serde_json::json!([]), "{overview}");
}

/// The pool case with its conclusion ready for review.
fn pool_case(cwd: &Path) {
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
    let source = json_of(cwd, &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    batch(
        cwd,
        &format!(
            "\
o1: observation add 'Job 41 checked out conn-7 and waited for a callback' --source {source} --lines 1-2
o2: observation add 'The pool timed out with 0 free connections' --source {source} --lines 3
o3: observation add 'The callback released conn-7 at 12:00:45' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' \\
    --falsifier 'conn-7 is released before the timeout'
h2: hypothesis add 'A leak elsewhere exhausted the pool' --rival @h1
assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 \\
    --reason 'The timeout falls inside the held checkout' \\
    --rival-expectation @h2:less_expected:'A leak would not release conn-7'
assessment add @h2 --relation contradicts --evidence @o3 \\
    --reason 'conn-7 came back when the callback arrived' \\
    --rival-expectation @h1:more_expected:'The callback released it'
c1: conclusion add 'The callback wait held the connection for the whole pool' \\
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log'
"
        ),
    );
}

fn created(receipt: &Value) -> String {
    receipt["created"][0]["id"].as_str().unwrap().to_owned()
}

/// The objection's current body.
fn objection(cwd: &Path, id: &str) -> Value {
    json_of(cwd, &["show", id, "--depth", "full"])["record"]["body"].clone()
}

fn review(cwd: &Path, verdict: &str, method: &str, extra: &[&str]) -> Value {
    json_as(
        cwd,
        REVIEWER,
        &[
            &[
                "review",
                "submit",
                "@c1",
                "--verdict",
                verdict,
                "--method",
                method,
                "--isolation",
                "fresh_context_unblinded",
            ],
            extra,
        ]
        .concat(),
    )
}

/// The dogfood round: an objecting review raises a material objection, the
/// investigator amends the conclusion, one supporting review answers the
/// objection, and the conclusion validates on that review.
#[test]
fn an_objection_round_validates_on_the_one_review_that_answers_it() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    text(cwd, &["conclusion", "request-review", "@c1"]);
    let objecting = created(&review(cwd, "objects", "Read pool.log", &[]));
    let raised = json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            "@c1",
            "The log shows one job, not the whole pool",
            "--scope",
            "Statement",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
            "--review",
            &objecting,
        ],
    );
    let raised = created(&raised);
    text(
        cwd,
        &[
            "conclusion",
            "amend",
            "@c1",
            "--statement",
            "The callback wait held the only free connection",
            "--reason",
            "The reviewer objected to the whole-pool claim",
        ],
    );
    text(cwd, &["conclusion", "request-review", "@c1"]);
    let receipt = review(
        cwd,
        "supports",
        "Re-read the log against the amended statement",
        &["--answers", &raised],
    );
    let answering = created(&receipt);
    // One write: the review and the objection's resolution.
    assert_eq!(receipt["updated"][0]["id"], raised.as_str(), "{receipt}");
    let body = objection(cwd, &raised);
    assert_eq!(body["status"], "resolved", "{body}");
    assert_eq!(body["resolution_review_ref"]["id"], answering.as_str());
    assert_eq!(
        body["resolution_reason"],
        "Answered by a supporting review: Re-read the log against the amended statement"
    );
    let listed = text(cwd, &["objection", "list"]);
    assert!(
        listed.contains(&format!("{raised}  status resolved  severity material")),
        "{listed}"
    );
    // The answering review stays current, and validation accepts it.
    let shown = json_of(cwd, &["show", &answering, "--depth", "full"]);
    assert_eq!(shown["freshness"]["effective"], "current", "{shown}");
    text(
        cwd,
        &["conclusion", "validate", "@c1", "--review", &answering],
    );
    let id = json_of(cwd, &["conclusion", "list"])["records"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let conclusion = json_of(cwd, &["show", &id, "--depth", "full"])["record"]["body"].clone();
    assert_eq!(conclusion["status"], "validated");
    assert_eq!(conclusion["review_ref"]["id"], answering.as_str());
    // The objecting review judged an earlier revision: history now, out of
    // the overview (rules version 9); the case reads current.
    assert_eq!(body["review_ref"]["id"], objecting.as_str());
    assert_current(cwd, "validation on the answering review");
}

/// bn-32cp: `--examined OBJ` is refused with the flag that answers an
/// objection and the repaired command; nothing is written.
#[test]
fn examining_an_objection_is_refused_with_the_answers_flag() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    text(cwd, &["conclusion", "request-review", "@c1"]);
    let objecting = created(&review(cwd, "objects", "Read pool.log", &[]));
    let raised = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            "@c1",
            "The log shows one job, not the whole pool",
            "--scope",
            "Statement",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
            "--review",
            &objecting,
        ],
    ));
    let args = [
        "--workspace",
        "casework",
        "--actor",
        REVIEWER,
        "--format",
        "json",
        "review",
        "submit",
        "@c1",
        "--verdict",
        "supports",
        "--method",
        "Re-read the log",
        "--isolation",
        "fresh_context_unblinded",
        "--examined",
        &raised,
    ];
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_ne!(code, 0, "{stdout}{stderr}");
    let out = format!("{stdout}{stderr}");
    assert!(
        out.contains(&format!(
            "{raised} is an objection. --examined takes observation"
        )),
        "{out}"
    );
    assert!(
        out.contains(&format!("To answer an objection, pass --answers {raised}")),
        "{out}"
    );
    let argv = serde_json::from_str::<Value>(&stdout).unwrap()["error"]["repair"]["argv"].clone();
    let argv: Vec<&str> = argv
        .as_array()
        .unwrap()
        .iter()
        .map(|word| word.as_str().unwrap())
        .collect();
    assert!(
        argv.windows(2)
            .any(|pair| pair == ["--answers", raised.as_str()]),
        "{argv:?}"
    );
    assert!(!argv.contains(&"--examined"), "{argv:?}");
}

/// Genuine staleness: an objection raised after the answering review still
/// disputes it, and validation refuses it.
#[test]
fn an_objection_raised_after_the_answer_still_disputes_the_review() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    text(cwd, &["conclusion", "request-review", "@c1"]);
    let first = json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            "@c1",
            "One job is thin",
            "--scope",
            "Statement",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
        ],
    );
    let first = created(&first);
    let answering = created(&review(
        cwd,
        "supports",
        "Checked the scope",
        &[
            "--answers",
            &first,
            "--resolution",
            "The scope names this log",
        ],
    ));
    assert_eq!(
        objection(cwd, &first)["resolution_reason"],
        "The scope names this log"
    );
    json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            "@c1",
            "The warm-up is excluded",
            "--scope",
            "Statement",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
        ],
    );
    let shown = json_of(cwd, &["show", &answering, "--depth", "full"]);
    assert_eq!(shown["freshness"]["effective"], "disputed", "{shown}");
    let args = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "conclusion",
        "validate",
        "@c1",
        "--review",
        &answering,
    ];
    let (code, _, _) = run(cwd, &args, None);
    assert_ne!(code, 0);
}

/// Genuine staleness: a review that cited the objection without resolving
/// it needs review once another settles it.
#[test]
fn a_resolution_by_another_hand_still_stales_the_review() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    text(cwd, &["conclusion", "request-review", "@c1"]);
    let raised = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            "@c1",
            "One job is thin",
            "--scope",
            "Statement",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
        ],
    ));
    // An inconclusive review cites the objection and leaves it open.
    let citing = created(&review(
        cwd,
        "inconclusive",
        "Could not tell",
        &["--answers", &raised],
    ));
    assert_eq!(objection(cwd, &raised)["status"], "open");
    // Settled on evidence by its raiser, who alone may (bn-2e02).
    text_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "resolve",
            &raised,
            "--reason",
            "The release line settles it",
            "--evidence",
            "@o3",
        ],
    );
    let shown = json_of(cwd, &["show", &citing, "--depth", "full"]);
    assert_eq!(shown["freshness"]["effective"], "needs_review", "{shown}");
}

/// `objection resolve`, `objection withdraw`, `objection list` and
/// `assessment supersede` as noun commands, with their refusals.
#[test]
fn objections_and_assessments_are_settled_by_noun_commands() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    let raise = |statement: &str| {
        created(&json_of(
            cwd,
            &[
                "objection",
                "raise",
                "@c1",
                statement,
                "--scope",
                "Statement",
                "--severity",
                "material",
                "--would-settle",
                "A second reading of the record.",
            ],
        ))
    };
    let resolved = raise("One job is thin");
    let withdrawn = raise("The clock may drift");
    // A resolution needs evidence or the review that answered it.
    let args = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "objection",
        "resolve",
        &resolved,
        "--reason",
        "Settled",
    ];
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_ne!(code, 0);
    assert!(
        format!("{stdout}{stderr}").contains("review that answered it"),
        "{stdout}{stderr}"
    );
    text(
        cwd,
        &[
            "objection",
            "resolve",
            &resolved,
            "--reason",
            "The scope names this log",
            "--evidence",
            "@o3",
        ],
    );
    text(
        cwd,
        &[
            "objection",
            "withdraw",
            &withdrawn,
            "--reason",
            "Both lines come from one clock",
        ],
    );
    let listed = text(cwd, &["objection", "list"]);
    assert!(
        listed.contains(&format!("{resolved}  status resolved")),
        "{listed}"
    );
    assert!(
        listed.contains(&format!("{withdrawn}  status withdrawn")),
        "{listed}"
    );
    // --resolution belongs to a supporting review that answers objections.
    let args = [
        "--workspace",
        "casework",
        "--actor",
        REVIEWER,
        "review",
        "submit",
        "@c1",
        "--verdict",
        "objects",
        "--method",
        "Read it",
        "--isolation",
        "fresh_context_unblinded",
        "--resolution",
        "Answered",
    ];
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_ne!(code, 0);
    assert!(format!("{stdout}{stderr}").contains("--resolution"));

    // assessment supersede: the replacement weighs the same subject.
    let assessments = json_of(cwd, &["assessment", "list"]);
    let old = assessments["records"][0]["id"].as_str().unwrap().to_owned();
    let receipt = json_of(
        cwd,
        &[
            "assessment",
            "supersede",
            &old,
            "--relation",
            "supports",
            "--evidence",
            "@o1",
            "--evidence",
            "@o3",
            "--reason",
            "The release line still falls after the timeout",
            "--rival-expectation",
            "@h2:less_expected:A leak would not release conn-7",
            "--why",
            "Narrowed to the two lines that bear on it",
        ],
    );
    let new = created(&receipt);
    assert_eq!(receipt["updated"][0]["id"], old.as_str(), "{receipt}");
    let old_body = json_of(cwd, &["show", &old, "--depth", "full"])["record"]["body"].clone();
    let new_body = json_of(cwd, &["show", &new, "--depth", "full"])["record"]["body"].clone();
    assert_eq!(old_body["status"], "superseded", "{old_body}");
    assert_eq!(new_body["subject_ref"]["id"], old_body["subject_ref"]["id"]);
    assert_eq!(new_body["evidence_refs"].as_array().unwrap().len(), 2);
}

/// bn-2r83 (ADR 0030 addendum): an objection names what would settle it.
/// It is optional but prompted: without it the receipt and the dry run warn
/// and point an unsettleable limit at the answer's caveats; with it, show,
/// list (text and JSON), the report and the vault note carry it, and it
/// stays through resolve and withdraw. A blank value is refused.
#[test]
fn an_objection_names_what_would_settle_it() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    let settle = "A second job log from the same pool";
    let raise = |statement: &str, extra: &[&str]| {
        json_as(
            cwd,
            REVIEWER,
            &[
                &[
                    "objection",
                    "raise",
                    "@c1",
                    statement,
                    "--scope",
                    "Coverage",
                    "--severity",
                    "critical",
                ][..],
                extra,
            ]
            .concat(),
        )
    };
    let prompt = "names nothing that would settle it. Name the evidence or check that would, with --would-settle TEXT; a limit that nothing available can settle belongs on the answer as a caveat (conclusion amend --caveat TEXT), not as an objection.";
    let warned = |receipt: &Value| {
        receipt["warnings"].as_array().is_some_and(|lines| {
            lines
                .iter()
                .any(|line| line.as_str().unwrap().contains(prompt))
        })
    };

    // Without it: committed, with the prompt in the dry run and the receipt.
    let dry = raise("Only one job is logged", &["--dry-run"]);
    assert!(warned(&dry), "{dry:#}");
    let bare = raise("Only one job is logged", &[]);
    assert!(warned(&bare), "{bare:#}");
    let bare = created(&bare);
    assert!(objection(cwd, &bare).get("would_settle").is_none());

    // With it: no prompt, and every read carries it.
    let named = raise("The log may miss a second job", &["--would-settle", settle]);
    assert!(!warned(&named), "{named:#}");
    let named = created(&named);
    assert_eq!(objection(cwd, &named)["would_settle"], settle);
    let shown = json_of(cwd, &["show", &named]);
    assert_eq!(shown["objection"]["would_settle"], settle, "{shown:#}");
    let line = format!("would_settle [authored_data]: \"{settle}\"");
    assert!(text(cwd, &["show", &named]).contains(&line));
    let listed = text(cwd, &["objection", "list"]);
    assert_eq!(listed.matches(&line).count(), 1, "{listed}");
    let rows = json_of(cwd, &["objection", "list"]);
    let row = rows["records"]
        .as_array()
        .unwrap()
        .iter()
        .find(|row| row["id"] == named.as_str())
        .unwrap();
    assert_eq!(row["fields"]["would_settle"], settle, "{row:#}");

    // The report shows it under the open objection.
    let report = text(cwd, &["report"]);
    assert!(
        report.contains(&format!("  - Would settle it: {settle}.")),
        "{report}"
    );

    // The handoff shows it under the strongest outstanding objection, once
    // the objection without one is withdrawn, by its raiser.
    text_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "withdraw",
            &bare,
            "--reason",
            "Covered by the other",
        ],
    );
    text(
        cwd,
        &[
            "export",
            "--kind",
            "handoff",
            "--audience",
            "internal",
            "--out",
            "./handoff",
        ],
    );
    let handoff = std::fs::read_to_string(cwd.join("handoff/handoff-brief.md")).unwrap();
    assert!(
        handoff.contains(&format!("  - Would settle it: {settle}")),
        "{handoff}"
    );
    // The objection's vault note has the line.
    let mut store = Store::open(Workspace::open(&cwd.join("casework")).unwrap());
    let snapshot = VerifiedSnapshot::read(&mut store).unwrap();
    let plan = render(&snapshot, &ViewPolicy::default()).unwrap();
    let note = plan
        .entries()
        .iter()
        .map(|entry| String::from_utf8_lossy(entry.content()).into_owned())
        .find(|content| content.contains(&format!("inv_id: \"{named}\"")))
        .expect("the objection has a note");
    assert!(
        note.contains(&format!("- Would settle it: {settle}")),
        "{note}"
    );

    // Kept through resolve and withdraw, each by the raiser (bn-2e02).
    text_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "resolve",
            &named,
            "--reason",
            "The scope names this log",
            "--evidence",
            "@o3",
        ],
    );
    assert_eq!(objection(cwd, &named)["status"], "resolved");
    assert_eq!(objection(cwd, &named)["would_settle"], settle);
    let again = created(&raise(
        "The clock may drift",
        &["--would-settle", "A second clock"],
    ));
    text_as(
        cwd,
        REVIEWER,
        &["objection", "withdraw", &again, "--reason", "One clock"],
    );
    assert_eq!(objection(cwd, &again)["would_settle"], "A second clock");

    // A blank value is refused at its path.
    let args = [
        "--workspace",
        "casework",
        "--actor",
        REVIEWER,
        "objection",
        "raise",
        "@c1",
        "Blank",
        "--scope",
        "Coverage",
        "--severity",
        "material",
        "--would-settle",
        "  ",
    ];
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_ne!(code, 0);
    assert!(
        format!("{stdout}{stderr}").contains("/would_settle: Supply nonblank text."),
        "{stdout}{stderr}"
    );
}

/// bn-3rck: at the point of objecting, the receipt and the dry run put the
/// sources an objection's evidence rests on beside the case's other sources,
/// with what is recorded about each one's origin, and ask whether what would
/// settle it can be obtained in the case. `show` of the objection carries the
/// same rows. Nothing is refused, and one source alone gets no comparison.
#[test]
fn an_objection_shows_its_sources_beside_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    std::fs::write(
        cwd.join("followup.txt"),
        "Follow-up: conn-7 was the only connection configured for the pool.\n",
    )
    .unwrap();
    let sources = || json_of(cwd, &["source", "list"])["sources"].clone();
    let pool = sources()[0]["id"].as_str().unwrap().to_owned();
    let raise = |statement: &str, extra: &[&str]| {
        json_as(
            cwd,
            REVIEWER,
            &[
                &[
                    "objection",
                    "raise",
                    "@c1",
                    statement,
                    "--scope",
                    "Support",
                    "--severity",
                    "critical",
                ][..],
                extra,
            ]
            .concat(),
        )
    };
    let warning = |receipt: &Value, needle: &str| -> Option<String> {
        receipt["warnings"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .find(|line| line.contains(needle))
            .map(str::to_owned)
    };
    let pool_row = format!(
        "{pool} [authored_data]: \"pool.log\" (cited): origin not judged, claim origin traced for 0 of 3 observations"
    );
    let same = "Hold every source to the same standard: a limit they share, such as an origin nobody recorded, is a caveat on the answer, not an objection to one of them.";

    // One source: the row and the question, no comparison.
    let alone = raise(
        "The log may be edited",
        &[
            "--evidence",
            "@o1",
            "--would-settle",
            "The pool's own audit log",
            "--dry-run",
        ],
    );
    let line = warning(&alone, "Recorded about where each source").expect("{alone:#}");
    assert!(line.contains(&pool_row), "{line}");
    assert!(!line.contains(same), "{line}");
    assert!(
        line.contains(
            "Can what --would-settle names be obtained in this case? If not, it is a caveat"
        ),
        "{line}"
    );

    // A second, later source: its rows side by side, the cited one first.
    batch(
        cwd,
        "s2: source add ./followup.txt\no4: observation add 'conn-7 was the only pool connection' --source @s2 --lines 1\n",
    );
    let followup = sources()
        .as_array()
        .unwrap()
        .iter()
        .map(|source| source["id"].as_str().unwrap().to_owned())
        .find(|id| *id != pool)
        .unwrap();
    let late = raise(
        "The follow-up's origin is not traced",
        &[
            "--evidence",
            "@o4",
            "--would-settle",
            "The pool configuration it quotes",
        ],
    );
    let line = warning(&late, "Recorded about where each source").expect("{late:#}");
    let followup_row = format!(
        "{followup} [authored_data]: \"followup.txt\" (cited): origin not judged, claim origin traced for 0 of 1 observations"
    );
    let pool_beside = format!(
        "{pool} [authored_data]: \"pool.log\": origin not judged, claim origin traced for 0 of 3 observations"
    );
    assert!(
        line.contains(&format!(
            "rests on {followup} [authored_data]: \"followup.txt\"."
        )),
        "{line}"
    );
    assert!(
        line.contains(&format!("{followup_row}; {pool_beside}.")),
        "{line}"
    );
    assert!(line.contains(same), "{line}");
    let objection_id = created(&late);
    assert!(
        line.contains(&format!("objection withdraw {objection_id} --reason TEXT")),
        "{line}"
    );
    // Committed, not refused; show carries the rows in text and JSON.
    assert_eq!(objection(cwd, &objection_id)["status"], "open");
    let shown = text(cwd, &["show", &objection_id]);
    assert!(
        shown.contains(&format!("source_origins  {followup_row}; {pool_beside}")),
        "{shown}"
    );
    let rows =
        json_of(cwd, &["show", &objection_id])["objection"]["source_origins"]["sources"].clone();
    assert_eq!(rows[0]["source_ref"]["id"], followup.as_str(), "{rows:#}");
    assert_eq!(rows[0]["cited"], true);
    assert_eq!(rows[1]["cited"], false);
    assert_eq!(rows[1]["claims"], 3);

    // A recorded origin judgment shows on its source's row.
    let case = json_of(cwd, &["source", "list"])["case"]
        .as_str()
        .map(str::to_owned);
    let envelope = serde_json::json!({
        "schema_version":"inv.command.v1","command_id":"judge-pool-origin",
        "case_id":case,"actor":ACTOR,"preconditions":[],
        "operations":[{"op":"source.assess","payload":{
            "source_ref":{"id":pool,"revision":1},
            "origin":{"judgment":"primary","rationale":"The pool wrote it."}}}]
    });
    let args = ["--workspace", "casework", "record", "--input", "-"];
    let (code, stdout, stderr) = run(cwd, &args, Some(&envelope.to_string()));
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let judged = raise(
        "The pool log may be edited",
        &[
            "--evidence",
            "@o4",
            "--evidence",
            "@o1",
            "--would-settle",
            "The pool's audit log",
            "--dry-run",
        ],
    );
    let line = warning(&judged, "Recorded about where each source").expect("{judged:#}");
    assert!(
        line.contains("\"pool.log\" (cited): origin judged primary"),
        "{line}"
    );
    assert!(!line.contains(same), "both sources are cited: {line}");

    // Without --would-settle the existing prompt covers it; no second question.
    let bare = raise(
        "The follow-up is unsigned",
        &["--evidence", "@o4", "--dry-run"],
    );
    let line = warning(&bare, "Recorded about where each source").expect("{bare:#}");
    assert!(!line.contains("Can what --would-settle names"), "{line}");
    assert!(warning(&bare, "names nothing that would settle it").is_some());
    // Evidence that rests on no source gets no rows.
    let none = raise("Unsupported", &["--would-settle", "A check", "--dry-run"]);
    assert!(
        warning(&none, "Recorded about where each source").is_none(),
        "{none:#}"
    );
}

/// bn-7nnv (ADR 0030 addendum): withdrawing an objection is the raiser's
/// act. The answer's author cannot drop a reviewer's objection, as a noun
/// command or a batch line; the refusal names the route `next` lists
/// (amend the answer, then a review that answers it). The raiser may.
#[test]
fn only_the_raiser_withdraws_an_objection() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    let raised = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            "@c1",
            "One job is thin",
            "--scope",
            "Statement",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
        ],
    ));
    let conclusion = objection(cwd, &raised)["subject_ref"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let refused = |output: &str| {
        for expected in [
            format!(
                "Only {REVIEWER}, who raised {raised}, can withdraw it; this command runs as {ACTOR}."
            ),
            format!("conclusion amend {conclusion} --add-caveat TEXT --reason TEXT"),
            format!("review submit {conclusion} --verdict supports"),
            format!("--answers {raised}"),
            "next lists the review routes".to_owned(),
        ] {
            assert!(output.contains(&expected), "{expected}\n{output}");
        }
    };
    // As a noun command.
    let args = [
        "--workspace",
        "casework",
        "--actor",
        ACTOR,
        "objection",
        "withdraw",
        &raised,
        "--reason",
        "A shared limit, recorded as a caveat",
    ];
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_ne!(code, 0);
    refused(&format!("{stdout}{stderr}"));
    assert_eq!(objection(cwd, &raised)["status"], "open");
    // As a batch line: the same operation, the same refusal, nothing written.
    let lines = format!(
        "conclusion amend @c1 --add-caveat 'Only job 41 was traced' --reason 'The objection names a limit'\n\
         objection withdraw {raised} --reason 'A shared limit, recorded as a caveat'\n"
    );
    let args = ["--workspace", "casework", "--actor", ACTOR, "batch", "-"];
    let (code, stdout, stderr) = run(cwd, &args, Some(&lines));
    assert_ne!(code, 0);
    refused(&format!("{stdout}{stderr}"));
    assert_eq!(objection(cwd, &raised)["status"], "open");
    let answer = json_of(cwd, &["show", &conclusion, "--depth", "full"])["record"].clone();
    assert_eq!(answer["header"]["revision"], 1, "{answer}");
    // The raiser may withdraw their own objection.
    text_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "withdraw",
            &raised,
            "--reason",
            "Both sources share this limit; it is a caveat",
        ],
    );
    let body = objection(cwd, &raised);
    assert_eq!(body["status"], "withdrawn", "{body}");
}

/// bn-2e02 (ADR 0030 addendum): resolving someone else's objection takes a
/// supporting review that answered it, recorded by another actor. The
/// answer's author cannot settle a reviewer's objection on evidence, nor on
/// a review that does not support, as a noun command or a batch line; the
/// refusal names the route `next` lists. The raiser may resolve on evidence,
/// and the author's disclosed self-review with `--answers` still resolves it.
#[test]
fn only_the_raiser_resolves_an_objection_without_another_reviewer() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    let raise = |statement: &str| {
        created(&json_as(
            cwd,
            REVIEWER,
            &[
                "objection",
                "raise",
                "@c1",
                statement,
                "--scope",
                "Statement",
                "--severity",
                "material",
                "--would-settle",
                "A second reading of the record.",
            ],
        ))
    };
    let raised = raise("One job is thin");
    let other = raise("The clock may drift");
    let conclusion = objection(cwd, &raised)["subject_ref"]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let refused = |output: &str| {
        for expected in [
            format!(
                "Only {REVIEWER}, who raised {raised}, can resolve it on evidence or any review; \
                 this command runs as {ACTOR}."
            ),
            format!(
                "Another actor resolves it only with --review, citing a supporting review that \
                 answers it, recorded by someone other than {ACTOR}."
            ),
            format!("conclusion amend {conclusion} --add-caveat TEXT --reason TEXT"),
            format!("review submit {conclusion} --verdict supports"),
            format!("--answers {raised}"),
            "next lists the review routes".to_owned(),
        ] {
            assert!(output.contains(&expected), "{expected}\n{output}");
        }
    };
    let as_author = |extra: &[&str]| {
        let args = [
            &[
                "--workspace",
                "casework",
                "--actor",
                ACTOR,
                "objection",
                "resolve",
                &raised,
                "--reason",
                "The amended statement names job 41",
            ][..],
            extra,
        ]
        .concat();
        let (code, stdout, stderr) = run(cwd, &args, None);
        assert_ne!(code, 0);
        format!("{stdout}{stderr}")
    };
    // On evidence, even evidence the answer cites.
    refused(&as_author(&["--evidence", "@o3"]));
    // On a review that answered it but does not support.
    let objecting = created(&review(
        cwd,
        "objects",
        "Read pool.log",
        // The reviewer's other new objection stands (bn-185e).
        &[
            "--answers",
            &raised,
            "--obtainable",
            &format!("{other}=yes"),
        ],
    ));
    let output = as_author(&["--review", &objecting]);
    refused(&output);
    assert!(
        output.contains(&format!("{objecting} does not support.")),
        "{output}"
    );
    assert_eq!(objection(cwd, &raised)["status"], "open");
    // As a batch line: the same operation, the same refusal, nothing written.
    let lines = format!(
        "conclusion amend @c1 --add-caveat 'Only job 41 was traced' --reason 'The objection names a limit'\n\
         objection resolve {raised} --reason 'Recorded as a caveat' --evidence @o3\n"
    );
    let args = ["--workspace", "casework", "--actor", ACTOR, "batch", "-"];
    let (code, stdout, stderr) = run(cwd, &args, Some(&lines));
    assert_ne!(code, 0);
    refused(&format!("{stdout}{stderr}"));
    assert_eq!(objection(cwd, &raised)["status"], "open");
    let answer = json_of(cwd, &["show", &conclusion, "--depth", "full"])["record"].clone();
    assert_eq!(answer["header"]["revision"], 1, "{answer}");
    // The raiser may resolve on evidence.
    text_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "resolve",
            &other,
            "--reason",
            "Both lines come from one clock",
            "--evidence",
            "@o3",
        ],
    );
    assert_eq!(objection(cwd, &other)["status"], "resolved");
    // The route the refusal names: amend, then a review that answers it. The
    // author's own supporting review is that review (bn-3t9d), disclosed in
    // the report; it resolves the objection through review submit.
    text(
        cwd,
        &[
            "conclusion",
            "amend",
            "@c1",
            "--add-caveat",
            "Only job 41 was traced",
            "--reason",
            "The objection names a limit",
        ],
    );
    let own = created(&json_of(
        cwd,
        &[
            "review",
            "submit",
            "@c1",
            "--verdict",
            "supports",
            "--method",
            "Checked the caveat against pool.log",
            "--isolation",
            "same_session_self_review",
            "--answers",
            &raised,
        ],
    ));
    let body = objection(cwd, &raised);
    assert_eq!(body["status"], "resolved", "{body}");
    assert_eq!(body["resolution_review_ref"]["id"], own.as_str(), "{body}");
}

/// bn-1s06: revisers answered an objection to a source's origin by
/// weakening the statement. An amend that rewords the claim while an
/// objection is open says that such a limit is a caveat beside the answer;
/// an amend that only adds the caveat, or rewords with no objection open,
/// says nothing. It never refuses.
#[test]
fn rewording_an_answer_under_an_open_objection_points_to_the_caveat() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    pool_case(cwd);
    let reminder = |receipt: &Value| -> Option<String> {
        receipt["warnings"]
            .as_array()?
            .iter()
            .filter_map(Value::as_str)
            .find(|line| line.starts_with("conclusion.objection_open:"))
            .map(str::to_owned)
    };
    let amend = |extra: &[&str]| {
        json_as(
            cwd,
            ACTOR,
            &[&["conclusion", "amend", "@c1"][..], extra].concat(),
        )
    };

    // No objection open: a reworded statement gets no reminder.
    let quiet = amend(&[
        "--statement",
        "The callback wait held the only connection",
        "--reason",
        "Plainer words",
    ]);
    assert!(reminder(&quiet).is_none(), "{quiet:#}");

    let raised = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            "@c1",
            "Nobody recorded where pool.log came from",
            "--scope",
            "Support",
            "--severity",
            "material",
            "--evidence",
            "@o1",
            "--would-settle",
            "The host's own copy of the log",
        ],
    ));
    let conclusion = objection(cwd, &raised)["subject_ref"]["id"]
        .as_str()
        .unwrap()
        .to_owned();

    // Only a caveat added: the statement stands, no reminder.
    let caveat = amend(&[
        "--add-caveat",
        "Where pool.log came from is not recorded",
        "--reason",
        "The objection names a limit",
    ]);
    assert!(reminder(&caveat).is_none(), "{caveat:#}");

    // A weaker statement while the objection is open: the reminder, and the
    // amend is recorded.
    let weaker = amend(&[
        "--statement",
        "The callback wait provisionally held the only connection, pending the log's origin",
        "--reason",
        "The log's origin is not traced",
    ]);
    assert_eq!(
        reminder(&weaker).as_deref(),
        Some(
            format!(
                "conclusion.objection_open: this amend rewords {conclusion} while {raised} is open. A limit that nothing in the case can settle, such as where a source came from, is a caveat beside the answer, not a weaker statement: investigation conclusion amend {conclusion} --add-caveat TEXT --reason TEXT. State the answer the evidence supports."
            )
            .as_str()
        ),
        "{weaker:#}"
    );
    let shown = json_of(cwd, &["show", &conclusion, "--depth", "full"])["record"].clone();
    assert_eq!(shown["header"]["revision"], 4, "{shown}");
    // A changed scope is a rewording too.
    let scoped = amend(&[
        "--scope",
        "This log, if it is the host's",
        "--reason",
        "Narrowed",
    ]);
    assert!(reminder(&scoped).is_some(), "{scoped:#}");
}
