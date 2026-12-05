//! bn-2pad (ADR 0035 addendum): an answer that claims less than its
//! evidence. In close5, 3 of 4 Final reports hedged an answer the evidence
//! supported ("not confirmed", "undetermined", "remain open"). A hedge warns
//! at `conclusion add/amend` and `report check` only when a current
//! assessment supports what the answer affirms and nothing recorded argues
//! against it; the warning names both honest routes. A review caveat for an
//! objection withdrawn as not obtainable is a limit: the receipt says so and
//! `report draft` lists it under Limits.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";
const REVIEWER: &str = "agent:reviewer";

fn run(cwd: &Path, args: &[&str], stdin: Option<&str>) -> (i32, String) {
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
    let text = format!(
        "{}{}",
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap()
    );
    println!("$ investigation {}\n  exit {code}\n{text}", args.join(" "));
    (code, text)
}

fn as_actor(cwd: &Path, actor: &str, args: &[&str]) -> (i32, String) {
    let args = [&["--workspace", "casework", "--actor", actor], args].concat();
    run(cwd, &args, None)
}

fn batch(cwd: &Path, actor: &str, lines: &str) -> String {
    let (code, out) = run(
        cwd,
        &["--workspace", "casework", "--actor", actor, "batch", "-"],
        Some(lines),
    );
    assert_eq!(code, 0, "{out}");
    out
}

fn json(cwd: &Path, args: &[&str]) -> Value {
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
    let (code, out) = run(cwd, &args, None);
    assert_eq!(code, 0, "{out}");
    serde_json::from_str(&out).unwrap_or_else(|error| panic!("{error}: {out}"))
}

/// A case with a log, two observations and two rival hypotheses: `@h1`
/// (the setting) and `@h2` (the sync). `@a1` supports `@h1`.
fn case(cwd: &Path) -> String {
    std::fs::write(
        cwd.join("scan.log"),
        "312 shortened scans, all from the 9 scanners with the option on\n\
         after the option was switched off, 0 shortened scans in 5 shifts\n",
    )
    .unwrap();
    let (code, out) = run(
        cwd,
        &[
            "start",
            "Why do codes lose their leading zero?",
            "--attach",
            "./scan.log",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{out}");
    let source = json(cwd, &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    batch(
        cwd,
        ACTOR,
        &format!(
            "\
o1: observation add 'All 312 shortened scans came from the 9 option-on scanners' --source {source} --lines 1
o2: observation add 'Switching the option off stopped the shortening' --source {source} --lines 2
h1: hypothesis add 'The scanner option strips the leading zero'
h2: hypothesis add 'The evening sync drops the leading zero'
a1: assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --reason 'The intervention the option predicts'
"
        ),
    );
    source
}

const HEDGED: &str = "The scanner option strips the zero on the 9 scanners. Whether the sync \
also drops it is undetermined.";

fn add_hedged(cwd: &Path, extra: &str) -> String {
    batch(
        cwd,
        ACTOR,
        &format!(
            "c1: conclusion add '{HEDGED}' --scope 'This log' --support @o1 --support @o2 --confirms @h1 \
             --keeps-open @h2 --open-reason 'The sync path was not inspected' {extra}\n"
        ),
    )
}

#[test]
fn a_supported_uncontradicted_hedge_warns_with_both_routes() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    let out = add_hedged(cwd, "");
    let warning = out
        .lines()
        .find(|line| line.contains("conclusion.answer_hedge"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        warning.contains(
            "the statement hedges the answer with \"undetermined\": \"Whether the sync also drops it is undetermined.\""
        ),
        "{warning}"
    );
    assert!(warning.contains("supports hyp-"), "{warning}");
    assert!(
        warning.contains("Either state the answer the evidence supports"),
        "{warning}"
    );
    assert!(warning.contains("--add-caveat TEXT"), "{warning}");
    assert!(
        warning.contains("record the evidence that justifies the hedge"),
        "{warning}"
    );
    assert!(warning.contains("--contradiction ID"), "{warning}");

    // The report check reads the Summary, not Limits.
    let conclusion = json(cwd, &["conclusion", "list"])["records"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let report = format!(
        "# Leading zero\n\n**Draft.** Case open.\n\n## Summary\n\n`{conclusion}`: the option strips the zero. \
         Whether the sync also drops it remains open.\n\n## Limits\n\n- The sync path is undetermined.\n"
    );
    std::fs::write(cwd.join("report.md"), report).unwrap();
    let (_, checked) = as_actor(cwd, ACTOR, &["report", "check", "report.md"]);
    let hedges: Vec<&str> = checked
        .lines()
        .filter(|line| line.contains("hedges the answer"))
        .collect();
    assert_eq!(hedges.len(), 1, "{checked}");
    assert!(
        hedges[0].contains("the Summary hedges the answer with \"remain open\"")
            || hedges[0].contains("the Summary hedges the answer with \"remains open\""),
        "{checked}"
    );
    assert!(
        hedges[0].contains("put its limits under Limits"),
        "{checked}"
    );
}

#[test]
fn a_recorded_reason_for_the_hedge_keeps_it_quiet() {
    // A contradicting assessment of what the answer affirms.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    batch(
        cwd,
        ACTOR,
        "a2: assessment add @h1 --relation contradicts --evidence @o1 --reason 'One trace shortened with the option off'\n",
    );
    assert!(!add_hedged(cwd, "").contains("answer_hedge"));

    // A supported rival it keeps open.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    batch(
        cwd,
        ACTOR,
        "a2: assessment add @h2 --relation supports --evidence @o1 --reason 'Also fits a sync drop'\n",
    );
    assert!(!add_hedged(cwd, "").contains("answer_hedge"));

    // A contradiction the answer names.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    assert!(!add_hedged(cwd, "--contradiction @o1").contains("answer_hedge"));

    // No evidence for any answer: the hedge is the honest answer.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    let out = batch(
        cwd,
        ACTOR,
        "c1: conclusion add 'The cause is undetermined.' --scope 'This log' --support @o1 --keeps-open @h2 --open-reason 'Not inspected'\n",
    );
    assert!(!out.contains("answer_hedge"), "{out}");
}

#[test]
fn an_open_objection_keeps_the_amend_quiet_and_a_status_word_always_warns() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    add_hedged(cwd, "");
    batch(
        cwd,
        REVIEWER,
        "objection raise @c1 'The sync path was never inspected' --scope 'Rivals' --severity material --would-settle 'Raw scanner output before sync'\n",
    );
    let (code, out) = as_actor(
        cwd,
        ACTOR,
        &[
            "conclusion",
            "amend",
            "@c1",
            "--reason",
            "Same words",
            "--dry-run",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert!(!out.contains("hedges the answer"), "{out}");

    let (code, out) = as_actor(
        cwd,
        ACTOR,
        &[
            "conclusion",
            "amend",
            "@c1",
            "--statement",
            "Provisional: the scanner option strips the zero.",
            "--reason",
            "Status",
            "--dry-run",
        ],
    );
    assert_eq!(code, 0, "{out}");
    assert!(
        out.contains(
            "conclusion.answer_hedge: the statement says \"provisional\": \"Provisional: the scanner option strips the zero.\" The conclusion's status gives the review status."
        ),
        "{out}"
    );
}

#[test]
fn a_not_obtainable_caveat_is_a_limit() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    batch(
        cwd,
        ACTOR,
        "c1: conclusion add 'The scanner option strips the leading zero.' --scope 'This log' --support @o1 --support @o2 --confirms @h1 --keeps-open @h2 --open-reason 'Not inspected'\n",
    );
    let out = batch(
        cwd,
        REVIEWER,
        "\
x1: objection raise @c1 'No record shows these are the re-provisioned scanners' --scope 'Identity' --severity material --would-settle 'A per-scanner provisioning record'
review submit @c1 --verdict objects --method 'Re-read the log' --isolation fresh_context_unblinded --obtainable @x1=no
",
    );
    assert!(
        out.contains("It is a limit of the answer: report draft puts it under Limits, and the answer's statement need not weaken for it unless evidence contradicts the answer."),
        "{out}"
    );
    let (code, draft) = as_actor(cwd, ACTOR, &["report", "draft"]);
    assert_eq!(code, 0, "{draft}");
    let limits = draft
        .split("## Limits")
        .nth(1)
        .unwrap_or_else(|| panic!("{draft}"));
    let limits = limits.split("## What would change").next().unwrap();
    assert!(
        limits.contains("an objection withdrawn as not obtainable: No record shows these are the re-provisioned scanners (what would settle it cannot be obtained in this case: A per-scanner provisioning record)"),
        "{limits}"
    );
    assert!(
        limits.contains(
            "the answer's statement need not weaken for it unless evidence contradicts the answer"
        ),
        "{limits}"
    );
}

#[test]
fn the_review_help_and_brief_name_under_claiming() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    for path in [["review", "submit"], ["objection", "raise"]] {
        let (code, help) = run(cwd, &[path[0], path[1], "--help"], None);
        assert_eq!(code, 0, "{help}");
        assert!(
            help.contains("Object when it claims\nmore than that evidence supports, or less"),
            "{help}"
        );
    }
    case(cwd);
    batch(
        cwd,
        ACTOR,
        "c1: conclusion add 'The scanner option strips the leading zero.' --scope 'This log' --support @o1 --support @o2 --confirms @h1\n",
    );
    let brief = json(cwd, &["brief"]);
    assert!(
        brief["review_grounds"].as_str().is_some_and(
            |text| text.contains("claims more, or less, than its cited evidence supports")
        ),
        "{brief:#}"
    );
}
