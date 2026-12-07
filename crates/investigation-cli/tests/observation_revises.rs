//! bn-dae3 (ADR 0037): a later observation can revise an earlier claim of its
//! source.
//!
//! Shaped like the fs-quality ledger: an early entry quotes a headline figure
//! (+12 percent over BM25), a later entry says that baseline used a naive
//! tokenizer and gives about +6.8 percent against a faithful one. Both
//! passages are recorded; the later observation links the earlier one with
//! `--revises` and a note. A conclusion that cites only the earlier one gets
//! a warning and a finishing step until it cites the reviser or a caveat
//! names the reviser's ID.

use std::{
    path::Path,
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:recorder";
const RULE: &str = "conclusion.rests_on_revised_claim";
const WARNING: &str = "observation.revised_by_later";
const NOTE: &str = "withdraws the +12 figure: that baseline used a naive tokenizer";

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

fn try_cli(cwd: &Path, args: &[&str]) -> (i32, String) {
    run(
        cwd,
        &[&["--workspace", "casework", "--actor", ACTOR], args].concat(),
        None,
    )
}

fn cli(cwd: &Path, args: &[&str]) -> String {
    let (code, out) = try_cli(cwd, args);
    assert_eq!(code, 0, "{out}");
    out
}

fn json_of(cwd: &Path, args: &[&str]) -> Value {
    let out = cli(cwd, &[&["--format", "json"], args].concat());
    serde_json::from_str(&out).unwrap_or_else(|error| panic!("{error}: {out}"))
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

/// The ID that follows `title_word` in a noun list.
fn id_of(cwd: &Path, kind: &str, title_word: &str) -> String {
    let list = cli(cwd, &[kind, "list"]);
    list.lines()
        .find(|line| line.contains(title_word))
        .and_then(|line| line.split_whitespace().next())
        .unwrap_or_else(|| panic!("{title_word} in {list}"))
        .to_owned()
}

const LEDGER: &str = "\
entry 1: recommended stack beats BM25 by +12/+13 percent\n\
entry 2: hubness correction is not yet wired into the Rust engine\n\
entry 3: the BM25 baseline used a naive tokenizer; against a faithful one the stack gains about +6.8 and +5.0 percent\n\
entry 4: audit: hubness correction is wired into Phase-1\n";

/// A case on the ledger: its ID and its source. `@o1` quotes entry 1.
fn ledger_case(cwd: &Path, title: &str) -> (String, String) {
    std::fs::write(cwd.join("ledger.txt"), LEDGER).unwrap();
    let (code, out) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "start",
            title,
            "--attach",
            "./ledger.txt",
        ],
        None,
    );
    assert_eq!(code, 0, "{out}");
    let cases = cli(cwd, &["case", "list"]);
    let case = cases
        .lines()
        .find(|line| line.contains(title))
        .and_then(|line| line.split_whitespace().next())
        .unwrap()
        .to_owned();
    let sources = json_of(cwd, &["--case", &case, "source", "list"]);
    let source = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    (case, source)
}

/// One case: the headline figure (`o1`, entry 1) and the ledger's later
/// entry that withdraws it (`o2`, entry 3), linked.
fn linked(cwd: &Path) -> (String, String, String) {
    let (_, source) = ledger_case(cwd, "How much does the stack beat BM25?");
    batch(
        cwd,
        &format!(
            "\
o1: observation add 'The stack beats BM25 by +12/+13 percent' --source {source} --lines 1
o2: observation add 'That baseline used a naive tokenizer; faithful gives +6.8/+5.0' --source {source} --lines 3 --revises @o1 --revision-note '{NOTE}'
"
        ),
    );
    let first = id_of(cwd, "observation", "+12/+13");
    let second = id_of(cwd, "observation", "naive tokenizer");
    (source, first, second)
}

fn warnings_named(out: &str) -> Vec<&str> {
    out.lines()
        .filter(|line| line.contains(&format!("{WARNING}:")))
        .collect()
}

fn gap_rules(cwd: &Path) -> Vec<String> {
    json_of(cwd, &["gaps", "list"])["gaps"]
        .as_array()
        .unwrap_or_else(|| panic!("no gaps array"))
        .iter()
        .filter_map(|gap| gap["rule_id"].as_str().map(str::to_owned))
        .collect()
}

#[test]
fn a_link_is_stored_pinned_and_shown_from_both_sides() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, first, second) = linked(cwd);

    // The later observation stores the link, pinned to the exact revision;
    // the earlier one is not changed and has no new revision.
    let later = json_of(cwd, &["show", &second, "--depth", "full"]);
    let stored = &later["record"]["body"]["revises"];
    assert_eq!(
        stored[0]["observation_ref"]["id"],
        first.as_str(),
        "{later:#}"
    );
    assert_eq!(stored[0]["observation_ref"]["revision"], 1);
    assert_eq!(stored[0]["note"], NOTE);
    let earlier = json_of(cwd, &["show", &first]);
    assert_eq!(earlier["basis_revision"], 1, "the earlier one is unchanged");

    // show: the earlier lists revised_by with the note and the quote's
    // source location; the later lists revises.
    let revised_by = &earlier["revised_by"][0];
    assert_eq!(revised_by["observation"], second.as_str(), "{earlier:#}");
    assert_eq!(revised_by["note"], NOTE);
    assert_eq!(revised_by["content_trust"], "authored_data");
    assert!(
        revised_by["cite"].as_str().unwrap().contains("ledger.txt"),
        "{revised_by:#}"
    );
    assert!(revised_by["cite"].as_str().unwrap().contains("line 3"));
    assert!(earlier.get("revises").is_none(), "{earlier:#}");
    assert_eq!(later["revises"][0]["observation"], first.as_str());
    assert!(later.get("revised_by").is_none());
    let text = cli(cwd, &["show", &first]);
    assert!(
        text.lines()
            .any(|line| line.starts_with(&format!("revised by {second}"))
                && line.contains("line 3")
                && line.contains("note [authored_data]:")),
        "{text}"
    );
    assert!(cli(cwd, &["show", &second]).contains(&format!("revises {first}")));

    // observation list marks both rows.
    let list = json_of(cwd, &["observation", "list"]);
    let row = |id: &str| {
        list["records"]
            .as_array()
            .unwrap()
            .iter()
            .find(|row| row["id"] == id)
            .unwrap_or_else(|| panic!("{id} in {list:#}"))
            .clone()
    };
    assert_eq!(row(&first)["fields"]["revised_by"][0], second.as_str());
    assert_eq!(row(&second)["fields"]["revises"][0], first.as_str());
    let text = cli(cwd, &["observation", "list"]);
    assert!(text.contains(&format!("revised_by {second}")), "{text}");
    assert!(text.contains(&format!("revises {first}")), "{text}");

    // explain follows the link both ways.
    let from_first = cli(cwd, &["explain", &first]);
    assert!(
        from_first.contains(&format!("{second} r1 via revised_by (cited_by)")),
        "{from_first}"
    );
    let from_second = cli(cwd, &["explain", &second]);
    assert!(
        from_second.contains(&format!("{first} r1 via revises.observation_ref (cites)")),
        "{from_second}"
    );

    // brief lists the revised observation with its reviser, and the delta
    // lists the reviser with what it revises.
    let brief = cli(cwd, &["brief"]);
    assert!(brief.contains(&format!("revised by {second}")), "{brief}");
    assert!(brief.contains(&format!("revises {first}")), "{brief}");
    let brief_json = json_of(cwd, &["brief", "--level", "compact"]);
    let evidence = brief_json["evidence"]["items"]
        .as_array()
        .or_else(|| brief_json["evidence"].as_array())
        .unwrap_or_else(|| panic!("{brief_json:#}"));
    let item = evidence
        .iter()
        .find(|item| item["id"] == first.as_str())
        .unwrap();
    assert_eq!(item["revised_by"][0]["observation"], second.as_str());
    let since = cli(
        cwd,
        &["brief", "--since", &first_snapshot_before(cwd, &second)],
    );
    assert!(since.contains(&format!("revises {first}")), "{since}");

    // The thread walk reaches the reviser from the revised claim and back.
    for (root, other) in [(&first, &second), (&second, &first)] {
        let thread = json_of(cwd, &["observation", "list", "--under", root]);
        let ids: Vec<&str> = thread["records"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|row| row["id"].as_str())
            .collect();
        assert!(ids.contains(&other.as_str()), "{root}: {ids:?}");
    }
}

/// The snapshot just before `observation` was recorded: its `--since`.
fn first_snapshot_before(cwd: &Path, observation: &str) -> String {
    let shown = json_of(cwd, &["show", observation]);
    let sequence = shown["snapshot"]["sequence"].as_u64().unwrap();
    // The receipt of the last write is the snapshot itself; one before it
    // is the case as it was before the batch's single transaction.
    (sequence - 1).to_string()
}

#[test]
fn a_batch_line_links_by_label_and_a_correction_keeps_or_replaces_the_links() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (source, first, second) = linked(cwd);
    // The label resolved to the earlier observation's ID.
    let later = json_of(cwd, &["show", &second]);
    assert_eq!(later["revises"][0]["observation"], first.as_str());

    // A correction that names no link keeps the links of its revision.
    cli(
        cwd,
        &[
            "observation",
            "correct",
            &second,
            "--reason",
            "Say it plainly",
            "Faithful gives +6.8/+5.0",
        ],
    );
    let later = json_of(cwd, &["show", &second]);
    assert_eq!(
        later["revises"][0]["observation"],
        first.as_str(),
        "{later:#}"
    );
    assert_eq!(later["revises"][0]["note"], NOTE);

    // One that names links replaces them: a third claim, revised too.
    cli(
        cwd,
        &[
            "observation",
            "add",
            "Entry 2 says hubness is not wired",
            "--source",
            &source,
            "--lines",
            "2",
        ],
    );
    let third = id_of(cwd, "observation", "hubness is not wired");
    cli(
        cwd,
        &[
            "observation",
            "correct",
            &second,
            "--reason",
            "Also rescope entry 2",
            "--revises",
            &third,
            "--revision-note",
            "rescopes it",
        ],
    );
    let later = json_of(cwd, &["show", &second]);
    assert_eq!(later["revises"].as_array().unwrap().len(), 1, "{later:#}");
    assert_eq!(later["revises"][0]["observation"], third.as_str());
    // The first no longer has a reviser.
    assert!(json_of(cwd, &["show", &first]).get("revised_by").is_none());

    // Correcting the earlier claim makes the later passage's pin stale.
    cli(
        cwd,
        &[
            "observation",
            "correct",
            &third,
            "--reason",
            "Reworded",
            "Hubness not wired, per entry 2",
        ],
    );
    let freshness = json_of(cwd, &["show", &second])["freshness"]["state"].clone();
    assert_eq!(freshness, "stale", "{freshness}");
}

#[test]
fn a_link_that_cannot_stand_is_refused() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (source, first, second) = linked(cwd);
    let before = cli(cwd, &["observation", "list"]);

    // No note, and a note without a link.
    let (code, out) = try_cli(
        cwd,
        &[
            "observation",
            "add",
            "x",
            "--source",
            &source,
            "--lines",
            "2",
            "--revises",
            &first,
        ],
    );
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("--revises needs --revision-note"), "{out}");
    let (code, out) = try_cli(
        cwd,
        &[
            "observation",
            "add",
            "x",
            "--source",
            &source,
            "--lines",
            "2",
            "--revision-note",
            "n",
        ],
    );
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("--revision-note"), "{out}");
    // A blank note.
    let (code, out) = try_cli(
        cwd,
        &[
            "observation",
            "add",
            "x",
            "--source",
            &source,
            "--lines",
            "2",
            "--revises",
            &first,
            "--revision-note",
            "  ",
        ],
    );
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("/revises/0/note"), "{out}");

    // An observation cannot revise itself.
    let (code, out) = try_cli(
        cwd,
        &[
            "observation",
            "correct",
            &second,
            "--reason",
            "r",
            "--revises",
            &second,
            "--revision-note",
            "n",
        ],
    );
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("cannot revise itself"), "{out}");

    // The same one twice.
    let (code, out) = try_cli(
        cwd,
        &[
            "observation",
            "add",
            "x",
            "--source",
            &source,
            "--lines",
            "2",
            "--revises",
            &first,
            "--revises",
            &first,
            "--revision-note",
            "n",
        ],
    );
    assert_eq!(code, 2, "{out}");
    assert!(out.contains("named twice"), "{out}");

    // An observation that is not a record of this case: another case's.
    let (other_case, other_source) = ledger_case(cwd, "A second case on the same ledger");
    cli(
        cwd,
        &[
            "--case",
            &other_case,
            "observation",
            "add",
            "Other case claim",
            "--source",
            &other_source,
            "--lines",
            "1",
        ],
    );
    let foreign = json_of(cwd, &["--case", &other_case, "observation", "list"])["records"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let first_case = json_of(cwd, &["show", &first])["id"].clone();
    assert_eq!(first_case, first.as_str());
    let cases = cli(cwd, &["case", "list"]);
    let case = cases
        .lines()
        .find(|line| line.contains("How much does the stack"))
        .and_then(|line| line.split_whitespace().next())
        .unwrap()
        .to_owned();
    let (code, out) = try_cli(
        cwd,
        &[
            "--case",
            &case,
            "observation",
            "add",
            "x",
            "--source",
            &source,
            "--lines",
            "2",
            "--revises",
            &foreign,
            "--revision-note",
            "n",
        ],
    );
    assert_ne!(code, 0, "{out}");
    assert!(out.contains("--revises"), "{out}");

    // A retracted observation has nothing left to revise.
    cli(
        cwd,
        &[
            "--case",
            &case,
            "observation",
            "add",
            "Entry 4 audit",
            "--source",
            &source,
            "--lines",
            "4",
        ],
    );
    let audit = id_of_in(cwd, &case, "Entry 4 audit");
    cli(
        cwd,
        &[
            "--case",
            &case,
            "observation",
            "retract",
            &audit,
            "--reason",
            "wrong entry",
        ],
    );
    let (code, out) = try_cli(
        cwd,
        &[
            "--case",
            &case,
            "observation",
            "add",
            "x",
            "--source",
            &source,
            "--lines",
            "2",
            "--revises",
            &audit,
            "--revision-note",
            "n",
        ],
    );
    assert_eq!(code, 5, "{out}");
    assert!(out.contains("is retracted"), "{out}");

    // An assertion with no source passage to rest on, through the raw
    // record command.
    let request = json!({
        "schema_version": "inv.command.v1",
        "command_id": "assertion-revises",
        "case_id": case,
        "actor": ACTOR,
        "preconditions": [],
        "operations": [{"op": "observation.add", "payload": {
            "value": {"kind": "text", "statement": "Someone says it was revised"},
            "basis": {"kind": "assertion", "assertion": "A reviewer said so", "context": null},
            "extraction_method": null, "validity": "unknown", "quality": [], "limitations": [],
            "evidence_kind": null, "variables_changed": [], "observed_at": null, "run_ref": null,
            "revises": [{"observation_ref": {"id": first, "revision": 1}, "note": "n"}]
        }}]
    });
    let (code, out) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "record",
            "--input",
            "-",
        ],
        Some(&request.to_string()),
    );
    assert_eq!(code, 2, "{out}");
    assert!(
        out.contains("/payload/basis") && out.contains("quotes the source passage"),
        "{out}"
    );

    // Nothing was written by any refused call: the same observations, and
    // the reviser's link is the one it had.
    let after = cli(cwd, &["--case", &case, "observation", "list"]);
    assert!(!after.contains("Someone says"), "{after}");
    assert!(before.lines().count() <= after.lines().count());
}

fn id_of_in(cwd: &Path, case: &str, title_word: &str) -> String {
    let list = cli(cwd, &["--case", case, "observation", "list"]);
    list.lines()
        .find(|line| line.contains(title_word))
        .and_then(|line| line.split_whitespace().next())
        .unwrap_or_else(|| panic!("{title_word} in {list}"))
        .to_owned()
}

#[test]
fn a_write_that_cites_a_revised_observation_warns_and_names_the_reviser() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, first, second) = linked(cwd);
    cli(
        cwd,
        &[
            "hypothesis",
            "add",
            "The stack beats BM25 by about 12 percent",
        ],
    );
    let hypothesis = id_of(cwd, "hypothesis", "about 12 percent");

    // Assessment.
    let out = cli(
        cwd,
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "supports",
            "--evidence",
            &first,
            "--reason",
            "The ledger says +12",
        ],
    );
    let warnings = warnings_named(&out);
    assert_eq!(warnings.len(), 1, "{out}");
    assert!(
        warnings[0].contains(&first) && warnings[0].contains(&second),
        "{out}"
    );
    assert!(warnings[0].contains("assessment assess-"), "{out}");
    assert!(warnings[0].contains("naive tokenizer"), "the note: {out}");
    // Citing the reviser too: nothing to warn about.
    let out = cli(
        cwd,
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "inconclusive",
            "--evidence",
            &first,
            "--evidence",
            &second,
            "--reason",
            "Both passages read",
        ],
    );
    assert!(warnings_named(&out).is_empty(), "{out}");
    // Supersede.
    let assessment = json_of(cwd, &["assessment", "list"])["records"][0]["id"]
        .as_str()
        .unwrap()
        .to_owned();
    let out = cli(
        cwd,
        &[
            "assessment",
            "supersede",
            &assessment,
            "--relation",
            "supports",
            "--evidence",
            &first,
            "--reason",
            "Restate",
            "--why",
            "Why",
        ],
    );
    assert_eq!(warnings_named(&out).len(), 1, "{out}");

    // Conclusion add and amend.
    let out = cli(
        cwd,
        &[
            "conclusion",
            "add",
            "The stack beats BM25 by about 12 percent",
            "--scope",
            "the ledger",
            "--support",
            &first,
            "--confirms",
            &hypothesis,
        ],
    );
    assert_eq!(warnings_named(&out).len(), 1, "{out}");
    assert!(out.contains("conclusion concl-"), "{out}");
    let conclusion = id_of(cwd, "conclusion", "12 percent");
    let out = cli(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--add-support",
            &second,
            "--reason",
            "Cite the later passage",
        ],
    );
    assert!(warnings_named(&out).is_empty(), "{out}");

    // Objection evidence.
    let out = cli(
        cwd,
        &[
            "objection",
            "raise",
            &conclusion,
            "The headline figure is stale",
            "--scope",
            "the figure",
            "--severity",
            "material",
            "--evidence",
            &first,
            "--would-settle",
            "Re-run on the faithful baseline",
        ],
    );
    assert_eq!(warnings_named(&out).len(), 1, "{out}");
    assert!(warnings_named(&out)[0].contains("objection obj-"), "{out}");
}

#[test]
fn a_conclusion_resting_on_the_revised_claim_has_a_finishing_step_until_it_meets_the_reviser() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, first, second) = linked(cwd);
    cli(
        cwd,
        &[
            "hypothesis",
            "add",
            "The stack beats BM25 by about 12 percent",
        ],
    );
    let hypothesis = id_of(cwd, "hypothesis", "about 12 percent");
    cli(
        cwd,
        &[
            "conclusion",
            "add",
            "The stack beats BM25 by about 12 percent",
            "--scope",
            "the ledger",
            "--support",
            &first,
            "--confirms",
            &hypothesis,
        ],
    );
    let conclusion = id_of(cwd, "conclusion", "12 percent");
    let finishing_step = |cwd: &Path| -> Option<Value> {
        let next = json_of(cwd, &["next"]);
        assert_eq!(
            next["finishing"]["rule_version"], "slice-gaps.v9",
            "{next:#}"
        );
        next["finishing"]["steps"]
            .as_array()
            .unwrap()
            .iter()
            .find(|step| step["rule_id"] == RULE)
            .cloned()
    };

    // Present: one step in the reasoning-missing group, one gap, with the
    // two ways out.
    let step = finishing_step(cwd).unwrap_or_else(|| panic!("no step"));
    assert_eq!(step["step"], "reasoning_missing", "{step:#}");
    assert_eq!(step["subject_refs"][0]["id"], conclusion.as_str());
    assert_eq!(step["ready"], true);
    let commands: Vec<String> = step["commands"]
        .as_array()
        .unwrap()
        .iter()
        .map(|command| {
            command["args"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(Value::as_str)
                .collect::<Vec<_>>()
                .join(" ")
        })
        .collect();
    assert!(
        commands.contains(&format!(
            "conclusion amend {conclusion} --add-support {second} --reason TEXT"
        )),
        "{commands:?}"
    );
    assert!(
        commands
            .iter()
            .any(|command| command.contains("--add-caveat")),
        "{commands:?}"
    );
    assert_eq!(
        gap_rules(cwd).iter().filter(|rule| *rule == RULE).count(),
        1
    );
    let text = cli(cwd, &["next"]);
    assert!(text.contains(&format!("--add-support {second}")), "{text}");

    // A caveat that does not name the reviser leaves it.
    cli(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--add-caveat",
            "The figure is from one ledger",
            "--reason",
            "Say where it holds",
        ],
    );
    assert!(finishing_step(cwd).is_some());

    // A caveat that names the reviser's ID clears it, and the write does not
    // warn about it.
    let out = cli(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--add-caveat",
            &format!(
                "{second} withdraws the +12 figure; it still holds for the unfaithful baseline"
            ),
            "--reason",
            "Say why",
        ],
    );
    assert!(warnings_named(&out).is_empty(), "{out}");
    assert!(finishing_step(cwd).is_none());
    assert!(!gap_rules(cwd).contains(&RULE.to_owned()));

    // Replacing the caveats brings it back; citing both clears it for good.
    cli(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--caveat",
            "One ledger",
            "--reason",
            "Reset",
        ],
    );
    assert!(finishing_step(cwd).is_some());
    cli(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--support",
            &first,
            "--support",
            &second,
            "--reason",
            "Cite both passages",
        ],
    );
    assert!(finishing_step(cwd).is_none());
    assert!(!gap_rules(cwd).contains(&RULE.to_owned()));

    // Dropping the reviser again brings the step back; retracting the
    // reviser removes the revision.
    cli(
        cwd,
        &[
            "conclusion",
            "amend",
            &conclusion,
            "--support",
            &first,
            "--reason",
            "Back to one",
        ],
    );
    assert!(finishing_step(cwd).is_some());
    cli(
        cwd,
        &[
            "observation",
            "retract",
            &second,
            "--reason",
            "Read the wrong entry",
        ],
    );
    assert!(finishing_step(cwd).is_none());
    assert!(json_of(cwd, &["show", &first]).get("revised_by").is_none());
}
