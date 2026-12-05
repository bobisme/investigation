//! bn-ohe6 (ADR 0030 and ADR 0035 addenda): a record against the answer
//! that newer evidence answered.
//!
//! In close5 1203 r0005 and 1204 r0011 and close6 1203 r0005, a current
//! assessment said the first source's counter-case (Trace S5) contradicts
//! the leading explanation. The follow-up source explained the trace away
//! and later assessments of the same hypothesis supported it, but nothing
//! revised the first one, so the answer hedged and the bn-2pad hedge warning
//! stayed quiet. In close6 1203 r0007 an old assessment supported the rival
//! the answer ruled out on contrary evidence, and that alone kept the
//! warning quiet.
//!
//! Read from structure only: an assessment against the answer is answered
//! when another current assessment of the same hypothesis has the opposite
//! relation and weighs evidence from a source acquired after every source
//! of its own evidence, or weighs its own evidence again in a later record.
//! The step asks whether it still stands; nothing dismisses it.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";
const RULE: &str = "assessment.answered_later";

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

fn cli(cwd: &Path, args: &[&str]) -> String {
    let args = [&["--workspace", "casework", "--actor", ACTOR], args].concat();
    let (code, out) = run(cwd, &args, None);
    assert_eq!(code, 0, "{out}");
    out
}

fn batch(cwd: &Path, lines: &str) -> String {
    let (code, out) = run(
        cwd,
        &["--workspace", "casework", "--actor", ACTOR, "batch", "-"],
        Some(lines),
    );
    assert_eq!(code, 0, "{out}");
    out
}

fn json(cwd: &Path, args: &[&str]) -> Value {
    let out = cli(cwd, &[&["--format", "json"], args].concat());
    serde_json::from_str(&out).unwrap_or_else(|error| panic!("{error}: {out}"))
}

/// The ID a batch label stands for, from its receipt line "o1: obs-…".
fn id_of(cwd: &Path, kind: &str, title_word: &str) -> String {
    let list = cli(cwd, &[kind, "list"]);
    list.lines()
        .find(|line| line.contains(title_word))
        .and_then(|line| line.split_whitespace().next())
        .unwrap_or_else(|| panic!("{title_word} in {list}"))
        .to_owned()
}

/// The first source: Trace S5 (a counter-case for the option) and Trace F1
/// (read as support for the sync rival). `@a1` contradicts the option on
/// S5, `@a2` supports the sync on F1. Then the follow-up source: S5 was a
/// swapped unit, and switching the option off stopped the shortening, which
/// supports the option (`@a3`, `@a4`) and contradicts the sync (`@a5`).
/// Returns the follow-up source's ID.
fn case(cwd: &Path) -> String {
    std::fs::write(
        cwd.join("source.txt"),
        "Trace S5: scanner HX2-117, recorded with the option off, shortened 4 codes in 200 scans\n\
         Trace F1: with the evening sync paused, 0 shortened codes in 900 scans\n\
         312 shortened scans, all of zero-leading labels\n",
    )
    .unwrap();
    let (code, out) = run(
        cwd,
        &[
            "start",
            "Why do codes lose their leading zero?",
            "--attach",
            "./source.txt",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{out}");
    let first = json(cwd, &["source", "list"])["sources"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    batch(
        cwd,
        &format!(
            "\
o1: observation add 'HX2-117, recorded option off, shortened 4 of 200' --source {first} --lines 1
o2: observation add 'Sync paused: 0 shortened in 900' --source {first} --lines 2
o3: observation add 'All 312 shortened scans were zero-leading' --source {first} --lines 3
h1: hypothesis add 'The scanner option strips the leading zero'
h2: hypothesis add 'The evening sync drops the leading zero'
a1: assessment add @h1 --relation contradicts --evidence @o1 --reason 'A unit with the option off still shortened'
a2: assessment add @h2 --relation supports --evidence @o2 --reason 'Pausing the sync stopped it'
"
        ),
    );
    std::fs::write(
        cwd.join("update.txt"),
        "HX2-117 was swapped for an option-on spare mid-shift, so S5 did not test the option off\n\
         After the option was switched off on the 9 units, shortened codes fell from 312 to 0\n\
         The F1 sync pause ran on a day with no zero-leading labels\n",
    )
    .unwrap();
    cli(cwd, &["source", "add", "./update.txt"]);
    let update = json(cwd, &["source", "list"])["sources"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|source| source["id"].as_str())
        .find(|id| *id != first)
        .unwrap()
        .to_owned();
    batch(
        cwd,
        &format!(
            "\
o4: observation add 'S5 unit was swapped for an option-on spare' --source {update} --lines 1
o5: observation add 'Option off: 312 to 0 shortened' --source {update} --lines 2
a3: assessment add @h1 --relation supports --evidence @o5 --reason 'Switching the option off stopped it'
a4: assessment add @h1 --relation supports --evidence @o4 --reason 'The counter-case was a swapped unit'
a5: assessment add @h2 --relation contradicts --evidence @o5 --reason 'Shortening stopped with the sync unchanged'
"
        ),
    );
    update
}

const HEDGED: &str =
    "The scanner option strips the zero on the 9 scanners. This is not established.";

fn next_text(cwd: &Path) -> String {
    cli(cwd, &["next"])
}

fn gap_rules(cwd: &Path) -> Vec<String> {
    json(cwd, &["gaps", "list"])["gaps"]
        .as_array()
        .unwrap_or_else(|| panic!("no gaps array"))
        .iter()
        .filter_map(|gap| gap["rule_id"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn an_old_contradiction_answered_by_newer_evidence_is_a_step_and_the_hedge_names_it() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    let a1 = id_of(cwd, "assessment", "A unit with the option off");
    let out = batch(
        cwd,
        &format!(
            "c1: conclusion add '{HEDGED}' --scope 'This log' --support @o3 --support @o5 --confirms @h1 \
             --rules-out @h2\n"
        ),
    );
    // The hedge rests only on the answered record: it warns and names it,
    // with both routes. Nothing is dismissed.
    let warning = out
        .lines()
        .find(|line| line.contains("conclusion.answer_hedge"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        warning.contains("the hedge rests only on records a later assessment answered"),
        "{warning}"
    );
    assert!(
        warning.contains(&format!("{a1} (contradicts hyp-")),
        "{warning}"
    );
    assert!(
        warning.contains(&format!(
            "assessment supersede {a1} --relation RELATION --evidence obs-"
        )),
        "{warning}"
    );
    assert!(warning.contains("--contradiction ID"), "{warning}");

    // next and gaps list agree: one step on the old assessment, with the
    // supersede and the keep commands.
    let next = next_text(cwd);
    assert!(next.contains(&format!("about {a1} ")), "{next}");
    assert!(
        next.contains(&format!("assessment supersede {a1} --relation RELATION")),
        "{next}"
    );
    assert!(next.contains("conclusion amend concl-"), "{next}");
    assert!(
        next.contains(&format!("Assessment {a1} contradicts hyp-")),
        "{next}"
    );
    assert!(next.contains("Is it still current?"), "{next}");
    let rules = gap_rules(cwd);
    assert_eq!(
        rules.iter().filter(|rule| *rule == RULE).count(),
        1,
        "{rules:?}"
    );
    let steps = json(cwd, &["next"]);
    let finishing = steps["finishing"]["steps"]
        .as_array()
        .unwrap_or_else(|| panic!("{steps:#}"));
    let step = finishing
        .iter()
        .find(|step| step["rule_id"] == RULE)
        .unwrap_or_else(|| panic!("{steps:#}"));
    assert_eq!(step["step"], "reasoning_missing", "{step:#}");
    assert_eq!(step["subject_refs"][0]["id"], a1.as_str(), "{step:#}");

    // report draft asks the same in the finding's material.
    let draft = cli(cwd, &["report", "draft"]);
    let line = draft
        .lines()
        .find(|line| line.contains("still counts against this answer"))
        .unwrap_or_else(|| panic!("{draft}"));
    assert!(
        line.starts_with(&format!("- `{a1}` contradicts `hyp-")),
        "{line}"
    );
    assert!(line.contains("Is it still current?"), "{line}");
    assert!(
        line.contains(&format!("assessment supersede {a1}")),
        "{line}"
    );

    // Superseding it ends the step; the hedge then has nothing against it.
    cli(
        cwd,
        &[
            "assessment",
            "supersede",
            &a1,
            "--relation",
            "non_diagnostic",
            "--evidence",
            "@o1",
            "--evidence",
            "@o4",
            "--reason",
            "S5 was a swapped unit, so it does not test the option",
            "--why",
            "The follow-up explained the trace",
        ],
    );
    assert!(!gap_rules(cwd).contains(&RULE.to_owned()));
    let (code, amended) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "conclusion",
            "amend",
            "@c1",
            "--reason",
            "Same words",
            "--dry-run",
        ],
        None,
    );
    assert_eq!(code, 0, "{amended}");
    assert!(
        amended.contains("and nothing recorded argues against it"),
        "{amended}"
    );
}

#[test]
fn naming_it_against_the_answer_keeps_it_and_ends_the_step() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    batch(
        cwd,
        &format!(
            "c1: conclusion add '{HEDGED}' --scope 'This log' --support @o3 --support @o5 --confirms @h1 \
             --rules-out @h2\n"
        ),
    );
    assert!(gap_rules(cwd).contains(&RULE.to_owned()));
    let out = cli(
        cwd,
        &[
            "conclusion",
            "amend",
            "@c1",
            "--contradiction",
            "@o1",
            "--reason",
            "The swap is asserted, not shown; S5 still stands against the option",
        ],
    );
    // The record still counts and is named: the hedge has a reason.
    assert!(!out.contains("hedges the answer"), "{out}");
    assert!(!gap_rules(cwd).contains(&RULE.to_owned()));
    let draft = cli(cwd, &["report", "draft"]);
    assert!(
        !draft.contains("still counts against this answer"),
        "{draft}"
    );
}

#[test]
fn contrary_evidence_from_the_same_source_is_not_answered() {
    // Mixed evidence in one source: a later supporting assessment of other
    // lines does not answer an earlier contradiction.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    std::fs::write(
        cwd.join("source.txt"),
        "Trace S5: scanner HX2-117, recorded with the option off, shortened 4 codes in 200 scans\n\
         After the option was switched off on the 9 units, shortened codes fell from 312 to 0\n",
    )
    .unwrap();
    let (code, out) = run(
        cwd,
        &[
            "start",
            "Why do codes lose their leading zero?",
            "--attach",
            "./source.txt",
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
        &format!(
            "\
o1: observation add 'HX2-117, recorded option off, shortened 4 of 200' --source {source} --lines 1
h1: hypothesis add 'The scanner option strips the leading zero'
a1: assessment add @h1 --relation contradicts --evidence @o1 --reason 'A unit with the option off still shortened'
"
        ),
    );
    let out = batch(
        cwd,
        &format!(
            "\
o2: observation add 'Option off: 312 to 0 shortened' --source {source} --lines 2
a2: assessment add @h1 --relation supports --evidence @o2 --reason 'Switching the option off stopped it'
c1: conclusion add '{HEDGED}' --scope 'This log' --support @o2 --confirms @h1
"
        ),
    );
    assert!(!out.contains("hedges the answer"), "{out}");
    assert!(!gap_rules(cwd).contains(&RULE.to_owned()));
    assert!(!cli(cwd, &["report", "draft"]).contains("still counts against"));

    // Its own evidence weighed again the other way, in a later record, does
    // answer it.
    batch(
        cwd,
        "a3: assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --reason 'Read with the switch-off, S5 is an outlier the option still explains'\n",
    );
    assert!(gap_rules(cwd).contains(&RULE.to_owned()));
}

#[test]
fn support_for_a_rival_ruled_out_on_contrary_evidence_does_not_hold_the_hedge() {
    // close6 1203 r0007: old support for the rival the answer rules out,
    // with a current assessment contradicting that rival.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    // The S5 contradiction superseded, only the rival's old support is
    // left, and the answer rules the rival out on a current contradiction:
    // that support no longer counts against the answer.
    let a1 = id_of(cwd, "assessment", "A unit with the option off");
    let a2 = id_of(cwd, "assessment", "Pausing the sync stopped it");
    cli(
        cwd,
        &[
            "assessment",
            "supersede",
            &a1,
            "--relation",
            "non_diagnostic",
            "--evidence",
            "@o1",
            "--evidence",
            "@o4",
            "--reason",
            "S5 was a swapped unit",
        ],
    );
    let out = batch(
        cwd,
        &format!(
            "\
c1: conclusion add '{HEDGED}' --scope 'This log' --support @o3 --support @o5 --confirms @h1 --rules-out @h2
"
        ),
    );
    let warning = out
        .lines()
        .find(|line| line.contains("conclusion.answer_hedge"))
        .unwrap_or_else(|| panic!("{out}"));
    assert!(
        warning.contains("and nothing recorded argues against it"),
        "{warning}"
    );
    // No step: the answer weighed the rival's support. report draft still
    // asks whether it stands, offering the supersede only.
    assert!(!gap_rules(cwd).contains(&RULE.to_owned()));
    let draft = cli(cwd, &["report", "draft"]);
    let line = draft
        .lines()
        .find(|line| line.contains(&format!("- `{a2}` supports `hyp-")))
        .unwrap_or_else(|| panic!("{draft}"));
    assert!(
        line.contains("a rival of this answer, still stands in the case"),
        "{line}"
    );
    assert!(
        line.contains(&format!("assessment supersede {a2}")),
        "{line}"
    );
    assert!(!line.contains("--contradiction"), "{line}");

    // A ruled-out rival's support with nothing contradicting the rival
    // still counts against the answer, as before.
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    case(cwd);
    let a1 = id_of(cwd, "assessment", "A unit with the option off");
    cli(
        cwd,
        &[
            "assessment",
            "supersede",
            &a1,
            "--relation",
            "non_diagnostic",
            "--evidence",
            "@o1",
            "--reason",
            "S5 was a swapped unit",
        ],
    );
    cli(
        cwd,
        &[
            "assessment",
            "retract",
            "@a5",
            "--reason",
            "Recorded on the wrong hypothesis",
        ],
    );
    let out = batch(
        cwd,
        &format!(
            "c1: conclusion add '{HEDGED}' --scope 'This log' --support @o3 --support @o5 --confirms @h1 --rules-out @h2\n"
        ),
    );
    assert!(!out.contains("hedges the answer"), "{out}");
}
