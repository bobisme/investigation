//! bn-1amh (ADR 0029): a conclusion names what it confirms (`--confirms`),
//! the rivals it rules out (`--rules-out`) and what would change it
//! (`--would-change`). `show`, `explain`, the brief and the case report then
//! give the confirmed explanation with its reasons, each ruled-out rival
//! with what counts against it, and the falsifiers that would change the
//! answer. A receipt warns of live rivals left unaddressed, and of a rival
//! ruled out on nothing. Each step logs its command, exit code and output;
//! `cargo test --test conclusion_relations -- --nocapture` shows them, so
//! this file is also the executable example of `docs/schema-v1.md`
//! ("What a conclusion confirms and rules out").

use std::{
    path::Path,
    process::{Command, Stdio},
};

use proptest::prelude::*;
use serde_json::{Value, json};

const ACTOR: &str = "agent:investigator";

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

/// One logged run of the binary in `cwd`: the command, its exit code, its
/// stdout and its stderr.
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
    println!("$ investigation {}", shown(args));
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

fn shown(args: &[&str]) -> String {
    args.iter()
        .map(|arg| {
            if arg
                .chars()
                .all(|c| c.is_ascii_alphanumeric() || "-_.:/@".contains(c))
            {
                (*arg).to_owned()
            } else {
                format!("'{arg}'")
            }
        })
        .collect::<Vec<_>>()
        .join(" ")
}

fn indent(text: &str) -> String {
    text.trim_end()
        .lines()
        .map(|line| format!("    {line}"))
        .collect::<Vec<_>>()
        .join("\n")
}

/// `args` in the case workspace, as text; asserts the exit code.
fn text(cwd: &Path, args: &[&str], exit: i32) -> String {
    let args = [&["--workspace", "casework", "--actor", ACTOR], args].concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, exit, "{args:?}\n{stdout}\n{stderr}");
    format!("{stdout}{stderr}")
}

/// `args` in the case workspace, as JSON; asserts the exit code.
fn json_of(cwd: &Path, args: &[&str], exit: i32) -> Value {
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
    assert_eq!(code, exit, "{args:?}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

/// One batch as JSON; asserts the exit code.
fn batch(cwd: &Path, lines: &str, exit: i32) -> Value {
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
    assert_eq!(code, exit, "{lines}\n{stdout}\n{stderr}");
    serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"))
}

fn warnings(receipt: &Value) -> Vec<String> {
    receipt["warnings"]
        .as_array()
        .into_iter()
        .flatten()
        .filter_map(|warning| warning.as_str().map(str::to_owned))
        .collect()
}

/// The pool case's IDs, by batch label.
struct Pool {
    ids: Value,
}

impl Pool {
    fn id(&self, label: &str) -> String {
        self.ids[label]
            .as_str()
            .unwrap_or_else(|| panic!("no @{label} in {}", self.ids))
            .to_owned()
    }
}

/// The pool case of bn-3n92: `start`, then one evidence batch with three
/// observations, a hypothesis with a falsifier and its rival, an assessment
/// of each, and a conclusion `@c1` whose line ends with `relations`.
fn pool_case(cwd: &Path, relations: &str) -> (Pool, Value) {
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
    let sources = json_of(cwd, &["source", "list"], 0);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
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
    --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' {relations}
"
        ),
        0,
    );
    (
        Pool {
            ids: receipt["items"].clone(),
        },
        receipt,
    )
}

/// The body of the case report exported to `out`: everything before its
/// appendix, with the closing day replaced by `DAY`.
fn report_body(cwd: &Path, out: &str) -> String {
    text(
        cwd,
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            out,
        ],
        0,
    );
    let report = std::fs::read_to_string(cwd.join(out).join("case-report.md")).unwrap();
    assert!(report.contains("inv.export.case-report.v27"), "{report}");
    // The draft banner's `next` command names the case, whose ID differs
    // from run to run.
    let case = report
        .split("\n- Case `")
        .nth(1)
        .and_then(|rest| rest.split('`').next())
        .unwrap();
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

/// `body` equals the golden `name` under `fixtures/report-goldens/pool/`,
/// with a line diff on mismatch. `INVESTIGATION_BLESS_REPORT_GOLDENS=1`
/// rewrites it.
fn assert_pool_golden(name: &str, body: &str) {
    let path = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/report-goldens/pool")
        .join(name);
    if std::env::var_os("INVESTIGATION_BLESS_REPORT_GOLDENS").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, body).unwrap();
        return;
    }
    let expected = std::fs::read_to_string(&path)
        .unwrap_or_else(|error| panic!("{}: {error}", path.display()));
    if expected != body {
        let (old, new): (Vec<&str>, Vec<&str>) =
            (expected.lines().collect(), body.lines().collect());
        let mut diff = String::new();
        for index in 0..old.len().max(new.len()) {
            match (old.get(index), new.get(index)) {
                (Some(a), Some(b)) if a == b => diff.push_str(&format!(" {a}\n")),
                (a, b) => {
                    if let Some(a) = a {
                        diff.push_str(&format!("-{a}\n"));
                    }
                    if let Some(b) = b {
                        diff.push_str(&format!("+{b}\n"));
                    }
                }
            }
        }
        panic!("{} differs (- golden, + rendered):\n{diff}", path.display());
    }
}

fn body(cwd: &Path, id: &str) -> Value {
    json_of(cwd, &["show", id, "--depth", "full"], 0)["record"]["body"].clone()
}

/// `text` with each of the pool's IDs replaced by its label, as `<H1>`.
fn labelled(pool: &Pool, text: &str) -> String {
    let mut out = text.to_owned();
    for label in ["o1", "o2", "o3", "h1", "h2", "a1", "a2", "c1"] {
        out = out.replace(&pool.id(label), &format!("<{}>", label.to_uppercase()));
    }
    out
}

/// The lines of `text` from the first `Confirms:` up to the last relation
/// line, labelled.
fn relation_lines(pool: &Pool, text: &str) -> Vec<String> {
    let starts = [
        "Confirms:",
        "Because",
        "Rules out:",
        "Set aside because:",
        "Against it",
        "Named against it",
        "Would change it:",
        "Not addressed:",
        "Concern:",
        "Withheld:",
    ];
    labelled(pool, text)
        .lines()
        .map(str::trim)
        .filter(|line| starts.iter().any(|start| line.starts_with(start)))
        .map(str::to_owned)
        .collect()
}

/// DONE WHEN of bn-1amh: on the pool case, `conclusion add ... --confirms @h1
/// --rules-out @h2` makes `show CONCL` print the confirmed explanation with
/// its reason, the ruled-out rival with the evidence against it, and h1's
/// falsifier as what would change it; `explain`, the brief and the case
/// report say the same.
#[test]
fn pool_case_show_and_explain_name_what_the_answer_confirms_and_rules_out() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, receipt) = pool_case(cwd, "--confirms @h1 --rules-out @h2");
    assert!(
        warnings(&receipt)
            .iter()
            .all(|warning| !warning.contains("not addressed")),
        "every rival is addressed: {receipt:#}"
    );
    let conclusion = pool.id("c1");
    let stored = body(cwd, &conclusion);
    assert_eq!(stored["confirmed_refs"][0]["id"], pool.id("h1"));
    assert_eq!(stored["ruled_out_refs"][0]["id"], pool.id("h2"));
    assert!(
        stored["causal_factors"].as_array().unwrap().is_empty(),
        "--confirms is not a causal claim"
    );

    let expected = [
        "Confirms: <H1> \"The callback wait held the only connection\" (confirmed by this conclusion)",
        "Because (<A1>): \"The timeout falls inside the held checkout\"; evidence <O1>, <O2>, <O3>",
        "Rules out: <H2> \"A leak elsewhere exhausted the pool\" (the hypothesis itself is still open)",
        "Against it (<A2>): \"conn-7 came back when the callback arrived, so nothing leaked\"; evidence <O3>",
        "Would change it: \"A free connection during the wait\" (falsifier of <H1>)",
    ];
    let show = text(cwd, &["show", &conclusion], 0);
    assert_eq!(relation_lines(&pool, &show), expected, "{show}");
    // The documented example is this output.
    let doc = std::fs::read_to_string(
        Path::new(env!("CARGO_MANIFEST_DIR")).join("../../docs/schema-v1.md"),
    )
    .unwrap();
    let section = doc
        .split("## What a conclusion confirms and rules out")
        .nth(1)
        .expect("the schema document has the section");
    let block = section
        .split("```text\n")
        .nth(1)
        .and_then(|rest| rest.split("```").next())
        .expect("the section quotes show's output");
    let quoted: Vec<&str> = block.lines().map(str::trim).collect();
    assert_eq!(
        quoted, expected,
        "docs/schema-v1.md quotes show as it prints"
    );

    let account = &json_of(cwd, &["show", &conclusion], 0)["account"];
    assert_eq!(account["confirmed"][0]["id"], pool.id("h1"));
    assert_eq!(
        account["confirmed"][0]["support"][0]["reason"],
        "The timeout falls inside the held checkout"
    );
    assert_eq!(
        account["ruled_out"][0]["against"][0]["evidence"],
        json!([pool.id("o3")])
    );
    assert_eq!(
        account["would_change"][0],
        json!({"text": "A free connection during the wait",
            "source": {"kind": "falsifier", "hypothesis": pool.id("h1")}})
    );

    let explain = text(cwd, &["explain", &conclusion], 0);
    assert_eq!(relation_lines(&pool, &explain), expected, "{explain}");
    let walked = labelled(&pool, &explain);
    assert!(
        walked.contains("<H1> r1 via confirmed_refs (cites)"),
        "{walked}"
    );
    assert!(
        walked.contains("<H2> r1 via ruled_out_refs (cites)"),
        "{walked}"
    );
    assert!(
        walked.contains("<A2> r1 via assessed_by (cited_by)"),
        "{walked}"
    );

    let brief = text(cwd, &["brief"], 0);
    assert_eq!(relation_lines(&pool, &brief), expected, "{brief}");

    // The case report puts the answer first (ADR 0028): why it holds, the
    // evidence quoted under it, the rival it rules out and what would
    // change it. The draft adds only its status line to the closed case.
    let report = report_body(cwd, "report");
    println!("case-report.md:\n{}", indent(&report));
    assert_pool_golden("pool-draft.case-report-body.md", &report);
}

/// Relations take labels from an earlier batch, on a batch line and on the
/// noun command; amend replaces only the lists it is given. A conclusion
/// that confirms one explanation while a rival stays live and unaddressed
/// earns a warning with the flag to add; nothing is added silently.
#[test]
fn relations_take_earlier_labels_and_unaddressed_rivals_are_warned_not_refused() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, receipt) = pool_case(cwd, "");
    // Without a confirmed explanation the question is unknown: nothing is
    // asked of an answer that names no hypothesis (plan §1.2).
    assert!(
        warnings(&receipt)
            .iter()
            .all(|warning| !warning.contains("not addressed")),
        "{receipt:#}"
    );
    let conclusion = pool.id("c1");
    let before = body(cwd, &conclusion);

    let receipt = batch(
        cwd,
        "conclusion amend @c1 --confirms @h1 --reason 'Names its explanation'\n",
        0,
    );
    let h2 = pool.id("h2");
    let expected = format!(
        "1 other explanation of the same question is not addressed: {h2} \"A leak elsewhere \
         exhausted the pool\". If the evidence rules it out, add --rules-out {h2}; if it stays \
         open, add --keeps-open {h2} --open-reason TEXT to say why."
    );
    assert!(warnings(&receipt).contains(&expected), "{receipt:#}");
    let amended = body(cwd, &conclusion);
    assert_eq!(
        amended["ruled_out_refs"],
        Value::Null,
        "nothing is ruled out silently"
    );
    assert_eq!(amended["confirmed_refs"][0]["id"], pool.id("h1"));

    // The noun command takes a label from the first batch too.
    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            "@c1",
            "--rules-out",
            "@h2",
            "--would-change",
            "Another job timed out while conn-7 was free",
            "--reason",
            "The release rules out a leak",
        ],
        0,
    );
    assert!(
        warnings(&receipt)
            .iter()
            .all(|warning| !warning.contains("not addressed")),
        "{receipt:#}"
    );
    let amended = body(cwd, &conclusion);
    assert_eq!(amended["confirmed_refs"][0]["id"], pool.id("h1"), "kept");
    assert_eq!(amended["ruled_out_refs"][0]["id"], h2);
    assert_eq!(
        amended["would_change"],
        json!(["Another job timed out while conn-7 was free"])
    );
    for field in [
        "statement",
        "scope",
        "significance",
        "support_refs",
        "caveats",
        "contradiction_refs",
    ] {
        assert_eq!(amended[field], before[field], "{field} is kept");
    }
    let show = text(cwd, &["show", &conclusion], 0);
    let lines = relation_lines(&pool, &show);
    assert_eq!(
        lines
            .iter()
            .filter(|line| line.starts_with("Would change it:"))
            .collect::<Vec<_>>(),
        [
            "Would change it: \"Another job timed out while conn-7 was free\"",
            "Would change it: \"A free connection during the wait\" (falsifier of <H1>)",
        ]
    );
}

/// ADR 0029, item 5: ruling out a rival that nothing on record counts
/// against is written, with a warning that names the step that would back
/// it; a rival disposed with evidence needs no assessment.
#[test]
fn ruling_out_a_rival_with_nothing_against_it_warns_and_writes() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, _) = pool_case(cwd, "--confirms @h1 --rules-out @h2");
    let receipt = batch(
        cwd,
        "\
h3: hypothesis add 'Thermal throttling slowed the pool'
conclusion amend @c1 --rules-out @h2 --rules-out @h3 --reason 'Also rules out throttling'
",
        0,
    );
    let h3 = receipt["items"]["h3"].as_str().unwrap().to_owned();
    let warned: Vec<String> = warnings(&receipt);
    assert!(
        warned
            .iter()
            .any(|warning| warning.starts_with(&format!("Nothing on record counts against {h3}"))),
        "{warned:?}"
    );
    let show = text(cwd, &["show", &pool.id("c1")], 0);
    assert!(
        show.contains(&format!("Concern: Nothing on record counts against {h3}")),
        "{show}"
    );

    // Disposing it with evidence backs the rule-out: no concern remains.
    text(
        cwd,
        &[
            "hypothesis",
            "dispose",
            &h3,
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "The timestamps show no slowdown",
            "--evidence",
            &pool.id("o2"),
        ],
        0,
    );
    let show = text(cwd, &["show", &pool.id("c1")], 0);
    assert!(!show.contains("Concern:"), "{show}");
    assert!(
        show.contains(&format!(
            "Rules out: {h3} \"Thermal throttling slowed the pool\" (ruled out within this scope)"
        )),
        "{show}"
    );
    assert!(
        show.contains(&format!(
            "Set aside because: \"The timestamps show no slowdown\"; evidence {}",
            pool.id("o2")
        )),
        "{show}"
    );
}

/// A conclusion cannot confirm and rule out the same hypothesis, and only a
/// hypothesis can be named either way.
#[test]
fn a_hypothesis_is_named_on_one_side_only() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, _) = pool_case(cwd, "--confirms @h1");
    let refused = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &pool.id("c1"),
            "--rules-out",
            &pool.id("h1"),
            "--reason",
            "Both ways",
        ],
        2,
    );
    assert_eq!(refused["error"]["code"], "INVALID_INPUT", "{refused:#}");
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("cannot confirm and rule out the same hypothesis"),
        "{refused:#}"
    );
    let refused = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &pool.id("c1"),
            "--confirms",
            &pool.id("o1"),
            "--reason",
            "Wrong kind",
        ],
        3,
    );
    assert_eq!(refused["error"]["code"], "UNKNOWN_REFERENCE", "{refused:#}");
    assert_eq!(refused["error"]["path"], "--confirms", "{refused:#}");
}

/// A rival the reader may not see is never named, counted or quoted: not
/// by `show`, not by the brief, not by the case report for a lower
/// audience. The answer says that something was withheld.
#[test]
fn a_withheld_rival_is_never_named_to_a_lower_audience() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, _) = pool_case(cwd, "--confirms @h1 --rules-out @h2");
    let h2 = pool.id("h2");
    let current = json_of(cwd, &["show", &h2], 0);
    let case = current["record"]["header"]["case_id"]
        .as_str()
        .map(str::to_owned)
        .unwrap_or_else(|| {
            json_of(cwd, &["case", "list"], 0)["cases"][0]["id"]
                .as_str()
                .unwrap()
                .to_owned()
        });
    let command = json!({
        "schema_version": "inv.command.v1", "command_id": "raise-h2", "case_id": case,
        "actor": ACTOR, "preconditions": [], "operations": [{"op": "classification.raise",
            "payload": {"subject_ref": {"id": h2, "revision": 1}, "level": "restricted",
                "reason": "The leak theory names a customer"}}]
    });
    let (code, stdout, stderr) = run(
        cwd,
        &["--workspace", "casework", "record", "--input", "-"],
        Some(&command.to_string()),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");

    let secret = ["A leak elsewhere", "nothing leaked"];
    let show = text(cwd, &["show", &pool.id("c1")], 0);
    let shown_json = json_of(cwd, &["show", &pool.id("c1")], 0)["account"].to_string();
    let brief = text(cwd, &["brief"], 0);
    for (surface, output) in [
        ("show", &show),
        ("show json", &shown_json),
        ("brief", &brief),
    ] {
        for words in secret.iter().copied().chain([h2.as_str()]) {
            assert!(
                !output.contains(words),
                "{surface} names {words}:\n{output}"
            );
        }
    }
    assert!(
        show.contains("Withheld: material bearing on these relations"),
        "{show}"
    );

    text(
        cwd,
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            "internal",
        ],
        0,
    );
    let report = std::fs::read_to_string(cwd.join("internal/case-report.md")).unwrap();
    println!("internal case-report.md:\n{}", indent(&report));
    for words in secret.iter().copied().chain([h2.as_str()]) {
        assert!(!report.contains(words), "the internal report names {words}");
    }
    assert!(
        report.contains("Material that challenges or reviews this record is withheld"),
        "{report}"
    );
}

/// The help of `conclusion add` and `conclusion amend`, as printed, is the
/// golden `fixtures/development/conclusion-help.txt`.
/// `INVESTIGATION_BLESS_HELP=1` rewrites it for review as a git diff.
#[test]
fn conclusion_help_teaches_the_relations() {
    let dir = tempfile::tempdir().unwrap();
    let mut actual = String::new();
    for command in ["add", "amend"] {
        let (code, stdout, stderr) = run(dir.path(), &["conclusion", command, "--help"], None);
        assert_eq!(code, 0, "{stderr}");
        // Each flag is listed, and an example uses it.
        for taught in [
            "--confirms <HYP_ID>",
            "--rules-out <HYP_ID>",
            "--would-change <TEXT>",
            if command == "add" {
                "--confirms <HYP_ID> --rules-out <RIVAL_HYP_ID> --would-change"
            } else {
                "--rules-out <RIVAL_HYP_ID> --reason"
            },
        ] {
            assert!(
                stdout.contains(taught),
                "{taught} in conclusion {command} --help"
            );
        }
        actual.push_str(&format!(
            "$ investigation conclusion {command} --help\n{stdout}\n"
        ));
    }
    let golden = Path::new(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/development/conclusion-help.txt");
    if std::env::var_os("INVESTIGATION_BLESS_HELP").is_some() {
        std::fs::write(&golden, &actual).unwrap();
    }
    assert_eq!(
        std::fs::read_to_string(&golden).unwrap_or_default(),
        actual,
        "conclusion help changed; INVESTIGATION_BLESS_HELP=1 rewrites the golden"
    );
}

/// One field of a conclusion and the `conclusion amend` flags that set it.
struct Field {
    key: &'static str,
    flag: &'static str,
}

const FIELDS: &[Field] = &[
    Field {
        key: "statement",
        flag: "--statement",
    },
    Field {
        key: "scope",
        flag: "--scope",
    },
    Field {
        key: "significance",
        flag: "--significance",
    },
    Field {
        key: "caveats",
        flag: "--caveat",
    },
    Field {
        key: "would_change",
        flag: "--would-change",
    },
    Field {
        key: "confirmed_refs",
        flag: "--confirms",
    },
    Field {
        key: "ruled_out_refs",
        flag: "--rules-out",
    },
    Field {
        key: "support_refs",
        flag: "--support",
    },
    Field {
        key: "contradiction_refs",
        flag: "--contradiction",
    },
];

proptest! {
    #![proptest_config(ProptestConfig { cases: 6, failure_persistence: None, ..ProptestConfig::default() })]

    /// `conclusion amend` changes the fields it is given and keeps every
    /// other field of the conclusion as it stood, whichever flags are given.
    #[test]
    fn amend_keeps_every_field_it_is_not_given(mask in 1u16..(1 << 9), round in 0u32..1000) {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path();
        let (pool, _) = pool_case(cwd, "--confirms @h1 --rules-out @h2 --would-change 'A second log'");
        let conclusion = pool.id("c1");
        let before = body(cwd, &conclusion);
        let mut args: Vec<String> = vec!["conclusion".into(), "amend".into(), conclusion.clone()];
        let mut given = Vec::new();
        for (index, field) in FIELDS.iter().enumerate() {
            if mask & (1 << index) == 0 {
                continue;
            }
            given.push(field.key);
            let value = match field.key {
                "confirmed_refs" => pool.id("h1"),
                "ruled_out_refs" => pool.id("h2"),
                "support_refs" => pool.id("o1"),
                "contradiction_refs" => pool.id("o3"),
                key => format!("{key} {round}"),
            };
            args.extend([field.flag.to_owned(), value]);
        }
        args.extend(["--reason".to_owned(), format!("Round {round}")]);
        let args: Vec<&str> = args.iter().map(String::as_str).collect();
        text(cwd, &args, 0);
        let after = body(cwd, &conclusion);
        for field in FIELDS {
            if given.contains(&field.key) {
                prop_assert_ne!(&after[field.key], &Value::Null, "{} was given", field.key);
            } else {
                prop_assert_eq!(&after[field.key], &before[field.key], "{} is kept", field.key);
            }
        }
        for key in ["causal_factors", "confidence", "likelihood", "status"] {
            prop_assert_eq!(&after[key], &before[key], "{} is kept", key);
        }
    }
}

/// bn-1ytb: a conclusion that names its relations goes through review,
/// validation and the clean finish. Its basis digest refused the three fields,
/// so `conclusion request-review` failed with "Record contains an
/// unclassified basis field".
/// A rival's ruling and the assessment against it are both printed when
/// they say different things, and the assessment is dropped when it only
/// restates the ruling; its evidence is cited either way (bn-1ela).
/// A reason under Why says what it rests on, so reasoning from evidence
/// corrected since does not read as current support (bn-10oy): the
/// assessment and the evidence it cites by label and ID, the revision it
/// cited, and the needs-review state freshness already gives it.
#[test]
fn a_reason_names_what_it_rests_on_and_says_when_its_evidence_changed() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, _) = pool_case(cwd, "--confirms @h1 --rules-out @h2");
    let (assessment, o1) = (pool.id("a1"), pool.id("o1"));
    // The report as written: the golden helper masks the IDs.
    let rests = |out: &str| -> String {
        report_body(cwd, out);
        let body = std::fs::read_to_string(cwd.join(out).join("case-report.md")).unwrap();
        body.lines()
            .skip_while(|line| !line.starts_with("- Reasoning: The timeout falls inside"))
            .nth(1)
            .unwrap_or_else(|| panic!("{body}"))
            .to_owned()
    };
    let before = rests("before");
    assert!(
        before.starts_with(&format!(
            "  - Rests on Assessment 1 (`{assessment}`), which cites Observation 1 (`{o1}`), "
        )),
        "{before}"
    );
    assert!(!before.contains("Needs review"), "{before}");
    text(
        cwd,
        &[
            "observation",
            "correct",
            &o1,
            "Job 41 checked out conn-7 and then awaited a callback",
            "--reason",
            "The statement named the order of the two lines",
        ],
        0,
    );
    let after = rests("after");
    assert!(
        after.contains(&format!(
            "Observation 1 (`{o1}`; cited at revision 1, now at revision 2)"
        )),
        "{after}"
    );
    assert!(
        after.ends_with(&format!(
            "Needs review: Observation 1 (`{o1}`) changed after it was written."
        )),
        "{after}"
    );
}

#[test]
fn a_ruled_out_rival_prints_an_assessment_only_when_it_adds_to_the_ruling() {
    for (reason, both) in [
        ("No other job held a connection during the wait", true),
        ("conn-7 came back when the callback arrived", false),
    ] {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path();
        let (pool, _) = pool_case(cwd, "--confirms @h1 --rules-out @h2");
        text(
            cwd,
            &[
                "hypothesis",
                "dispose",
                &pool.id("h2"),
                "--lifecycle",
                "rejected_within_scope",
                "--reason",
                reason,
                "--evidence",
                &pool.id("o3"),
            ],
            0,
        );
        let body = report_body(cwd, "out");
        let rival = body
            .lines()
            .find(|line| line.starts_with("A leak elsewhere exhausted the pool."))
            .unwrap_or_else(|| panic!("{body}"));
        let against = "Against it: conn-7 came back when the callback arrived, so nothing leaked.";
        assert!(
            rival.contains(&format!("**Ruled out** within this scope: {reason}.")),
            "{rival}"
        );
        assert_eq!(rival.contains(against), both, "{rival}");
        assert!(
            rival.ends_with("Evidence: `pool.log` line 4, quoted above."),
            "{rival}"
        );
    }
}

#[test]
fn a_conclusion_with_relations_is_reviewed_validated_and_closed() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, _) = pool_case(
        cwd,
        "--confirms @h1 --rules-out @h2 --would-change 'A free connection during the wait'",
    );
    let conclusion = pool.id("c1");
    text(cwd, &["conclusion", "request-review", &conclusion], 0);
    let review = json_of(
        cwd,
        &[
            "review",
            "submit",
            &conclusion,
            "--verdict",
            "supports",
            "--method",
            "Re-read pool.log lines 1-4 against each cited observation",
            "--isolation",
            "same_session_self_review",
        ],
        0,
    );
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    text(
        cwd,
        &["conclusion", "validate", &conclusion, "--review", &review],
        0,
    );
    let validated = body(cwd, &conclusion);
    assert_eq!(validated["status"], "validated", "{validated}");
    assert!(validated["confirmed_refs"].is_array(), "{validated}");
    text(
        cwd,
        &[
            "hypothesis",
            "dispose",
            &pool.id("h2"),
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "conn-7 came back when the callback arrived",
            "--evidence",
            &pool.id("o3"),
        ],
        0,
    );
    text(
        cwd,
        &[
            "question",
            "resolve",
            "--answer",
            "The callback wait held conn-7",
            "--evidence",
            &conclusion,
        ],
        0,
    );
    let retrospective = json_of(
        cwd,
        &[
            "retrospective",
            "record",
            "--method",
            "Log tracing",
            "--worked",
            "Rejected the leak on the release line",
            "--none-misled",
            "Every step held",
            "--costs",
            "Ten minutes",
            "--no-lesson-reason",
            "One log of one job",
        ],
        0,
    );
    let retrospective = retrospective["created"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    text(
        cwd,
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
        0,
    );
    let brief = text(cwd, &["brief"], 0);
    assert!(
        brief.lines().next().unwrap().contains("closed / current"),
        "{brief}"
    );
    // ADR 0028 item 7: before the appendix, the closed pool case fits in 40
    // lines.
    let report = report_body(cwd, "report");
    println!("case-report.md:\n{}", indent(&report));
    assert!(
        report.lines().count() <= 40,
        "{} lines:\n{report}",
        report.lines().count()
    );
    assert_pool_golden("pool-closed.case-report-body.md", &report);
}

/// bn-rh35: a caveat list given to `conclusion amend` replaces the stored
/// one, so an amend that drops a caveat names it in the receipt, and
/// `--add-caveat` adds one and keeps the rest.
#[test]
fn an_amend_that_drops_a_caveat_says_so_and_add_caveat_keeps_the_others() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, _) = pool_case(cwd, "--confirms @h1 --caveat 'One pool'");
    let conclusion = pool.id("c1");
    let dropped = |receipt: &Value| {
        warnings(receipt)
            .into_iter()
            .filter(|warning| warning.starts_with("conclusion.caveats_dropped:"))
            .collect::<Vec<_>>()
    };

    // --add-caveat keeps the others and does not repeat one already there.
    let h2 = pool.id("h2");
    let open = format!("{h2} stays open: one log cannot rule out a leak");
    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--add-caveat",
            &open,
            "--add-caveat",
            "One pool",
            "--reason",
            "Keep the rival open",
        ],
        0,
    );
    assert!(dropped(&receipt).is_empty(), "{receipt:#}");
    assert_eq!(
        body(cwd, &conclusion)["caveats"],
        json!(["One job in one log", "One pool", open])
    );

    // --caveat replaces them: the receipt names each caveat it drops.
    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--caveat",
            "One pool",
            "--caveat",
            "Only this log",
            "--reason",
            "Narrow the caveats",
        ],
        0,
    );
    assert_eq!(
        dropped(&receipt),
        [format!(
            "conclusion.caveats_dropped: this amend drops 2 caveats of {conclusion}: \"One job \
             in one log\"; \"{open}\". A caveat list replaces the stored one; to keep a caveat, \
             add it back (investigation conclusion amend {conclusion} --add-caveat TEXT \
             --reason TEXT adds one and keeps the rest)."
        )],
        "{receipt:#}"
    );
    assert_eq!(
        body(cwd, &conclusion)["caveats"],
        json!(["One pool", "Only this log"])
    );

    // An amend that names no caveat keeps them and warns of nothing.
    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "This log only",
            "--reason",
            "Narrow the scope",
        ],
        0,
    );
    assert!(dropped(&receipt).is_empty(), "{receipt:#}");
    assert_eq!(
        body(cwd, &conclusion)["caveats"],
        json!(["One pool", "Only this log"])
    );
}

/// The rule IDs of the case's gaps that name `subject`.
fn gaps_about(cwd: &Path, subject: &str) -> Vec<String> {
    let frontier = json_of(cwd, &["gaps", "list"], 0);
    frontier["gaps"]
        .as_array()
        .into_iter()
        .flatten()
        .filter(|gap| gap.to_string().contains(subject))
        .filter_map(|gap| gap["rule_id"].as_str().map(str::to_owned))
        .collect()
}

/// bn-39v3 (ADR 0029 addendum): a rival kept open on purpose is recorded,
/// not read from a caveat. Following `next`'s second command for the open
/// rival clears the gap and the step; the receipt stops warning; `show` and
/// the report print "Left open" with the reason, never "Not addressed", also
/// once the rival has since been ruled out on its own; and ruling it out on
/// the conclusion moves it off the list.
#[test]
fn following_next_with_keeps_open_clears_the_open_rival_step() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, receipt) = pool_case(cwd, "--confirms @h1");
    let conclusion = pool.id("c1");
    let h2 = pool.id("h2");
    assert!(
        warnings(&receipt)
            .iter()
            .any(|warning| warning.contains(&format!("add --keeps-open {h2} --open-reason TEXT"))),
        "{receipt:#}"
    );
    assert!(
        gaps_about(cwd, &h2).contains(&"conclusion.rivals_unaddressed".to_owned()),
        "the gap before"
    );
    let before = report_body(cwd, "report-before");
    assert!(before.contains("**Not addressed:**"), "{before}");

    // The step offers --keeps-open beside --rules-out.
    let next = json_of(cwd, &["next"], 0);
    let open_steps = |next: &Value| -> Vec<Value> {
        next["finishing"]["steps"]
            .as_array()
            .into_iter()
            .flatten()
            .filter(|step| {
                step["summary"]
                    .as_str()
                    .is_some_and(|summary| summary.contains("neither confirms nor rules out"))
            })
            .cloned()
            .collect()
    };
    let steps = open_steps(&next);
    assert_eq!(steps.len(), 1, "{next:#}");
    let argv: Vec<String> = steps[0]["commands"][1]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|word| word.as_str().map(str::to_owned))
        .collect();
    let at = argv.iter().position(|word| word == "conclusion").unwrap();
    assert_eq!(
        argv[at..],
        [
            "conclusion",
            "amend",
            &conclusion,
            "--keeps-open",
            &h2,
            "--open-reason",
            "TEXT",
            "--reason",
            "TEXT"
        ],
        "{:#}",
        steps[0]
    );

    // Follow it, filling each TEXT.
    let reason = "One log cannot rule out a leak elsewhere";
    let mut filled: Vec<String> = vec![
        "--actor".into(),
        ACTOR.into(),
        "--format".into(),
        "json".into(),
    ];
    let mut texts = [reason, "Keep the leak open"].into_iter();
    filled.extend(argv[1..].iter().map(|word| {
        if word == "TEXT" {
            texts.next().unwrap().to_owned()
        } else {
            word.clone()
        }
    }));
    let filled: Vec<&str> = filled.iter().map(String::as_str).collect();
    let (code, stdout, stderr) = run(cwd, &filled, None);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let receipt: Value = serde_json::from_str(&stdout).unwrap();
    assert!(
        warnings(&receipt)
            .iter()
            .all(|warning| !warning.contains("not addressed")),
        "{receipt:#}"
    );
    assert_eq!(
        body(cwd, &conclusion)["kept_open"][0]["reason"],
        json!(reason)
    );
    assert!(
        !gaps_about(cwd, &h2).contains(&"conclusion.rivals_unaddressed".to_owned()),
        "the gap after"
    );
    assert!(
        open_steps(&json_of(cwd, &["next"], 0)).is_empty(),
        "the step after"
    );

    let show = text(cwd, &["show", &conclusion], 0);
    assert!(
        show.contains(&format!(
            "Left open: {h2} \"A leak elsewhere exhausted the pool\" (still open)\n  Because: \"{reason}\""
        )),
        "{show}"
    );
    let after = report_body(cwd, "report-after");
    assert!(
        after.contains(&format!("**Left open:** {reason}.")),
        "{after}"
    );
    assert!(!after.contains("**Not addressed:**"), "{after}");

    // Disposed on its own later, it still shows, with its state now.
    text(
        cwd,
        &[
            "hypothesis",
            "dispose",
            &h2,
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "conn-7 came back",
            "--evidence",
            &pool.id("o3"),
        ],
        0,
    );
    let disposed = report_body(cwd, "report-disposed");
    assert!(
        disposed.contains(&format!(
            "**Left open:** {reason}. The hypothesis itself is now "
        )),
        "{disposed}"
    );

    // Ruling it out on the conclusion moves it off the kept-open list.
    json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--confirms",
            &pool.id("h1"),
            "--rules-out",
            &h2,
            "--reason",
            "The release rules it out",
        ],
        0,
    );
    let amended = body(cwd, &conclusion);
    assert_eq!(amended["kept_open"], Value::Null, "{amended:#}");
    assert_eq!(amended["ruled_out_refs"][0]["id"], json!(h2));

    // --keeps-open needs its reason.
    let refused = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--keeps-open",
            &h2,
            "--reason",
            "No reason given",
        ],
        2,
    );
    assert_eq!(refused["error"]["path"], "--keeps-open", "{refused:#}");
}

/// bn-1sb0: an amend after `conclusion request-review` withdraws the request
/// (an amended revision needs a new one), and says so: the receipt names the
/// exact `request-review` command, and `next` lists asking again.
#[test]
fn an_amend_after_request_review_says_the_request_is_withdrawn_and_next_asks_again() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, _) = pool_case(cwd, "--confirms @h1 --rules-out @h2");
    let conclusion = pool.id("c1");
    let ask = format!("investigation conclusion request-review {conclusion}");
    let withdrawn = |receipt: &Value| {
        warnings(receipt)
            .into_iter()
            .filter(|warning| warning.starts_with("conclusion.review_request_withdrawn:"))
            .collect::<Vec<_>>()
    };

    // An amend of a candidate that was never put up for review is silent.
    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "This log",
            "--reason",
            "Narrow",
        ],
        0,
    );
    assert!(withdrawn(&receipt).is_empty(), "{receipt:#}");

    text(cwd, &["conclusion", "request-review", &conclusion], 0);
    assert_eq!(body(cwd, &conclusion)["status"], "review_ready");

    // The amend returns it to candidate, and the receipt says why and how.
    let amend = [
        "conclusion",
        "amend",
        &conclusion,
        "--scope",
        "This log only",
        "--reason",
        "Narrow again",
    ];
    let receipt = json_of(cwd, &amend, 0);
    assert_eq!(body(cwd, &conclusion)["status"], "candidate");
    let lines = withdrawn(&receipt);
    assert_eq!(lines.len(), 1, "{receipt:#}");
    assert!(
        lines[0].contains("review request on its earlier revision is withdrawn")
            && lines[0].ends_with(&format!("{ask}.")),
        "{}",
        lines[0]
    );

    // next lists asking again as a step, with that command.
    let next = json_of(cwd, &["next"], 0);
    let step = next["finishing"]["steps"]
        .as_array()
        .unwrap()
        .iter()
        .find(|step| step["rule_id"] == "conclusion.candidate_not_in_review")
        .unwrap_or_else(|| panic!("{:#}", next["finishing"]));
    assert!(
        step["summary"]
            .as_str()
            .unwrap()
            .contains("request is withdrawn"),
        "{step:#}"
    );
    let commands = step["commands"].to_string();
    assert!(commands.contains("request-review"), "{commands}");

    // Asking again clears it; a second amend before asking says it too.
    text(cwd, &["conclusion", "request-review", &conclusion], 0);
    let text_receipt = text(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "The log",
            "--reason",
            "Again",
        ],
        0,
    );
    assert!(
        text_receipt.contains("conclusion.review_request_withdrawn:")
            && text_receipt.contains(&ask),
        "{text_receipt}"
    );
    let again = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "The log, whole",
            "--reason",
            "Once more",
        ],
        0,
    );
    assert!(
        withdrawn(&again).is_empty(),
        "no request left to withdraw: {again:#}"
    );
    let next = json_of(cwd, &["next"], 0);
    assert!(
        next["finishing"]
            .to_string()
            .contains("request is withdrawn"),
        "the step stays while no request stands: {:#}",
        next["finishing"]
    );
}

/// bn-rhu0: `--add-support` and `--remove-support` change the support list
/// one ID at a time, and the receipt names what each list gained and lost.
#[test]
fn add_support_and_remove_support_change_one_id_and_the_receipt_names_it() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (pool, _) = pool_case(cwd, "--confirms @h1 --rules-out @h2");
    let conclusion = pool.id("c1");
    let (o1, o2, o3) = (pool.id("o1"), pool.id("o2"), pool.id("o3"));
    let ids = |value: &Value| -> Vec<String> {
        value["support_refs"]
            .as_array()
            .unwrap()
            .iter()
            .map(|reference| reference["id"].as_str().unwrap().to_owned())
            .collect()
    };
    let changed = |receipt: &Value| {
        warnings(receipt)
            .into_iter()
            .filter(|warning| warning.starts_with("conclusion.lists_changed:"))
            .collect::<Vec<_>>()
    };

    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--remove-support",
            &o3,
            "--reason",
            "Drop o3",
        ],
        0,
    );
    assert_eq!(ids(&body(cwd, &conclusion)), [o1.clone(), o2.clone()]);
    assert_eq!(
        changed(&receipt),
        [format!(
            "conclusion.lists_changed: this amend changed {conclusion}: support removed {o3}."
        )],
        "{receipt:#}"
    );

    // Adding keeps the others; an ID already there is not repeated.
    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--add-support",
            &o3,
            "--add-support",
            &o1,
            "--reason",
            "Restore o3",
        ],
        0,
    );
    assert_eq!(
        ids(&body(cwd, &conclusion)),
        [o1.clone(), o2.clone(), o3.clone()]
    );
    assert_eq!(
        changed(&receipt),
        [format!(
            "conclusion.lists_changed: this amend changed {conclusion}: support added {o3}."
        )],
        "{receipt:#}"
    );

    // --support still replaces, and the receipt names what it dropped.
    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--support",
            &o1,
            "--support",
            &o2,
            "--reason",
            "Restate",
        ],
        0,
    );
    assert_eq!(ids(&body(cwd, &conclusion)), [o1.clone(), o2.clone()]);
    assert_eq!(
        changed(&receipt),
        [format!(
            "conclusion.lists_changed: this amend changed {conclusion}: support removed {o3}."
        )]
    );

    // An amend that changes no list names none.
    let receipt = json_of(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--scope",
            "This log only",
            "--reason",
            "Narrow",
        ],
        0,
    );
    assert!(changed(&receipt).is_empty(), "{receipt:#}");

    // Refused: mixing with --support, removing an ID that is not there, and
    // the same ID on both sides. Nothing is written.
    let before = body(cwd, &conclusion);
    for (args, message) in [
        (
            vec!["--support", &o1, "--add-support", &o3],
            "--support replaces the whole support list",
        ),
        (
            vec!["--support", &o1, "--remove-support", &o2],
            "--support replaces the whole support list",
        ),
        (vec!["--remove-support", &o3], "is not in the support list"),
        (
            vec!["--add-support", &o3, "--remove-support", &o3],
            "is in both --add-support and --remove-support",
        ),
    ] {
        let mut line = vec!["conclusion", "amend", &conclusion, "--reason", "Try"];
        line.extend(args);
        let refused = text(cwd, &line, 2);
        assert!(refused.contains(message), "{line:?}\n{refused}");
    }
    assert_eq!(body(cwd, &conclusion), before);
}
