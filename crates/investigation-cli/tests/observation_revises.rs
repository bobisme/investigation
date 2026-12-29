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
o2: observation add 'That baseline used a naive tokenizer; faithful gives +6.8/+5.0' --source {source} --lines 3 --revises @o1 --revision-note '{NOTE}'\n"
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

#[test]
fn default_compact_brief_keeps_a_correction_pair_with_both_limits_and_cites() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, source) = ledger_case(cwd, "How much does the stack beat BM25?");
    let before = "The initial runs suggested a gain near twelve percent.";
    let after = "The gain is closer to six percent against the faithful baseline.";
    let before_limit = "The first baseline was not audited.";
    let after_limit = "Only two workloads were rerun.";
    batch(
        cwd,
        &format!(
            "before: observation add '{before}' --source {source} --lines 1 --caveat '{before_limit}'\n\
             after: observation add '{after}' --source {source} --lines 3 --caveat '{after_limit}' --revises @before --revision-note '{NOTE}'\n"
        ),
    );

    let text = cli(cwd, &["brief"]);
    for part in [
        before,
        after,
        before_limit,
        after_limit,
        NOTE,
        "\"ledger.txt\" line 1 ",
        "\"ledger.txt\" line 3 ",
    ] {
        assert!(text.contains(part), "{part} missing:\n{text}");
    }
    assert!(!text.contains("Complete read:"), "{text}");

    let compact = json_of(cwd, &["brief", "--level", "compact"]);
    let evidence = compact["evidence"].as_array().unwrap();
    assert_eq!(compact["cap"]["room_bytes"], 1_024);
    assert_eq!(compact["omitted_items"]["evidence"], 0);
    assert_eq!(evidence.len(), 2);
    assert_eq!(evidence[0]["title"], before);
    assert_eq!(evidence[1]["title"], after);
    assert_eq!(evidence[0]["recorded_limitations"], json!([before_limit]));
    assert_eq!(evidence[1]["recorded_limitations"], json!([after_limit]));
    assert_eq!(
        evidence[0]["revised_by"][0]["observation"],
        evidence[1]["id"]
    );
    assert_eq!(evidence[1]["revises"][0]["observation"], evidence[0]["id"]);
    assert_eq!(evidence[1]["revises"][0]["note"], NOTE);
    assert_eq!(compact["citations"].as_array().unwrap().len(), 2);
    assert!(compact.get("complete_read_argv").is_none());

    let explicit = cli(
        cwd,
        &[
            "brief",
            "--level",
            "compact",
            "--max-bytes",
            "8192",
            "--json",
        ],
    );
    assert!(explicit.len() <= 8_192);
    let explicit: Value = serde_json::from_str(&explicit).unwrap();
    assert!(explicit.get("cap").is_none());
    assert_eq!(explicit["evidence"], compact["evidence"]);
}

#[test]
fn default_compact_brief_recovers_both_limits_when_the_revision_note_only_fits_once() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, source) = ledger_case(
        cwd,
        "How many parcels per hour did Cedar handle in the morning?",
    );
    let before =
        "Cedar dispatched 84 parcels in two hours, for a provisional rate of 42 parcels per hour.";
    let after = "The audit corrected Cedar’s morning rate to 36 distinct parcels per hour: 72 parcels in two hours.";
    let before_limit = "Provisional count for one morning shift at Cedar; night work was excluded.";
    let after_limit =
        "Only the Cedar morning shift was checked; no other day or depot was compared.";
    let note = "The audit found 12 of the original 84 scans were duplicate labels, reducing the count to 72 distinct parcels.";
    batch(
        cwd,
        &format!(
            "before: observation add '{before}' --source {source} --lines 1 --caveat '{before_limit}'\n\
             after: observation add '{after}' --source {source} --lines 3 --caveat '{after_limit}' --revises @before --revision-note '{note}'\n"
        ),
    );

    let compact = json_of(cwd, &["brief", "--level", "compact"]);
    assert_eq!(compact["cap"]["room_bytes"], 1_024);
    assert_eq!(compact["omitted_items"]["evidence"], 0, "{compact:#}");
    assert_eq!(
        compact["evidence"][0]["recorded_limitations"],
        json!([before_limit])
    );
    assert_eq!(
        compact["evidence"][0]["revised_by"][0]["observation"],
        compact["evidence"][1]["id"]
    );
    assert!(
        compact["evidence"][0]["revised_by"][0]
            .get("note")
            .is_none()
    );
    assert_eq!(compact["evidence"][1]["revises"][0]["note"], note);
    assert_eq!(
        compact["evidence"][1]["recorded_limitations"],
        json!([after_limit])
    );
    assert_eq!(compact["citations"].as_array().unwrap().len(), 2);
    assert!(compact.get("complete_read_argv").is_none());

    let text = cli(cwd, &["brief"]);
    for part in [before, after, before_limit, after_limit] {
        assert!(text.contains(part), "{part} missing:\n{text}");
    }
    assert_eq!(text.matches(note).count(), 1, "{text}");
}

#[test]
fn default_compact_brief_recovers_an_omitted_observation_when_its_command_does_not_fit() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, source) = ledger_case(cwd, "What remains after the benchmark audit?");
    let before = "The initial runs suggested a gain near twelve percent.";
    let before_limit = format!(
        "{}No audit was available.",
        "The initial baseline was not audited. ".repeat(50)
    );
    let after = "The audited comparison isolates the setup difference.";
    // Long enough that the row fits the compact room and the command that
    // reads the omitted one does not fit after it.
    let after_limit = format!(
        "Only the two original workloads were rerun.{}",
        " Both kept their setup.".repeat(9)
    );
    batch(
        cwd,
        &format!(
            "before: observation add '{before}' --source {source} --lines 1 --caveat '{before_limit}'\n\
             after: observation add '{after}' --source {source} --lines 3 --caveat '{after_limit}' --revises @before --revision-note '{NOTE}'\n"
        ),
    );
    let earlier = id_of(cwd, "observation", before);
    let compact = json_of(cwd, &["brief", "--level", "compact"]);
    assert_eq!(compact["omitted_items"]["evidence"], 1);
    assert_eq!(compact["evidence"][0]["title"], after);
    assert_eq!(
        compact["evidence"][0]["recorded_limitations"],
        json!([after_limit])
    );
    assert_eq!(compact["citations"].as_array().unwrap().len(), 2);
    let omission = compact["omitted"]
        .as_array()
        .unwrap()
        .iter()
        .find(|item| item["section"] == "evidence")
        .unwrap();
    assert!(omission.get("argv").is_none(), "{omission:#}");

    let text = cli(cwd, &["brief"]);
    let command = text
        .lines()
        .find_map(|line| line.strip_prefix("  Read: "))
        .unwrap_or_else(|| panic!("missing recovery command: {text}"));
    assert!(command.contains(&format!(" show {earlier} --depth summary --snapshot ")));
    assert!(command.contains(compact["snapshot"]["head_hash"].as_str().unwrap()));
    let (_, show_args) = command.split_once(" show ").unwrap();
    let mut args = vec!["show"];
    args.extend(show_args.split_whitespace());
    let recovered = json_of(cwd, &args);
    assert_eq!(recovered["title"], before);
    assert_eq!(recovered["recorded_limitations"], json!([before_limit]));
    assert_eq!(recovered["snapshot"], compact["snapshot"]);
}

#[test]
fn default_compact_brief_prioritizes_the_latest_correction_and_recovers_a_long_limit() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, source) = ledger_case(cwd, "What remains after the benchmark audit?");
    let middle_limit = format!(
        "{}Scope ends at the two measured workloads.",
        "On the two measured workloads only. ".repeat(50)
    );
    let latest_statement = "The audit isolates the setup difference.";
    let latest_limit = "No third workload was sampled.";
    let latest_reason = "The audit repeated the revised comparison with a fixed setup.";
    batch(
        cwd,
        &format!(
            "old: observation add 'First comparison' --source {source} --lines 1\n\
             middle: observation add 'Intermediate comparison' --source {source} --lines 3 --caveat '{middle_limit}' --revises @old --revision-note 'The initial baseline had a tokenizer mismatch.'\n\
             latest: observation add '{latest_statement}' --source {source} --lines 4 --caveat '{latest_limit}' --revises @middle --revision-note '{latest_reason}'\n"
        ),
    );
    let middle = id_of(cwd, "observation", "Intermediate comparison");
    let latest = id_of(cwd, "observation", latest_statement);

    let brief = json_of(cwd, &["brief", "--level", "compact"]);
    let items = brief["evidence"].as_array().unwrap();
    assert_eq!(items[0]["id"], latest.as_str(), "{brief:#}");
    assert_eq!(items[0]["title"], latest_statement);
    assert_eq!(items[0]["recorded_limitations"], json!([latest_limit]));
    assert_eq!(items[0]["revises"][0]["observation"], middle.as_str());
    assert_eq!(items[0]["revises"][0]["note"], latest_reason);
    assert!(items.iter().all(|item| item["id"] != middle.as_str()));
    assert_eq!(brief["citations"].as_array().unwrap().len(), 3);
    assert_eq!(
        items.len() as u64 + brief["omitted_items"]["evidence"].as_u64().unwrap(),
        3
    );

    let omission = brief["omitted"]
        .as_array()
        .unwrap()
        .iter()
        .find(|entry| entry["section"] == "evidence")
        .unwrap();
    let argv: Vec<&str> = omission["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|arg| arg.as_str().unwrap())
        .collect();
    assert!(argv.windows(2).any(|parts| parts == ["show", &middle]));
    assert!(argv.contains(&"--head-hash"));
    assert!(brief["complete_read_argv"].is_array());

    let text = cli(cwd, &["brief"]);
    assert!(text.contains(latest_statement), "{text}");
    assert!(text.contains(latest_limit), "{text}");
    assert!(
        text.contains(&format!(" show {middle} --depth full --snapshot ")),
        "{text}"
    );

    cli(
        cwd,
        &[
            "observation",
            "retract",
            &latest,
            "--reason",
            "The audit was rescinded.",
        ],
    );
    let (code, output) = run(cwd, &argv[1..], None);
    assert_eq!(code, 0, "{output}");
    let recovered: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(recovered["id"], middle.as_str());
    assert_eq!(recovered["snapshot"], brief["snapshot"]);
    assert_eq!(recovered["historical"], true);
    assert_eq!(recovered["recorded_limitations"], json!([middle_limit]));
}

#[test]
fn compact_brief_keeps_a_multi_range_correction_when_its_note_does_not_fit() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path().join("handoff-workspace-".repeat(6));
    std::fs::create_dir(&cwd).unwrap();
    let (_, source) = ledger_case(&cwd, "How many parcels per hour did Cedar handle?");
    let before =
        "Cedar provisionally counted 84 scans over two hours, averaging 42 parcels per hour.";
    let after = "The corrected Cedar rate is 36 distinct parcels per hour: 72 parcels over the same two hours after the morning audit removed 12 duplicate labels.";
    let before_limit = "The initial count includes scans on one morning only and cannot be applied to other shifts, which were not included in the manifest.";
    let after_limit =
        "Only one morning shift at Cedar was checked; no other day or depot was compared.";
    let second_limit = "The corrected count excludes 12 duplicate labels.";
    let note = "The audit found 12 of the original 84 scans were duplicate labels. It reduced the count to 72 distinct parcels and checked the morning shift at Cedar only; the data cannot establish a daily average.";
    batch(
        &cwd,
        &format!(
            "before: observation add '{before}' --source {source} --lines 1 --caveat '{before_limit}'\n\
             after: observation add '{after}' --source {source} --lines 2,3,4 --caveat '{after_limit}' --caveat '{second_limit}' --revises @before --revision-note '{note}'\n"
        ),
    );
    let earlier = id_of(&cwd, "observation", before);
    let latest = id_of(&cwd, "observation", after);
    let compact = json_of(&cwd, &["brief", "--level", "compact"]);
    assert_eq!(compact["omitted_items"]["evidence"], 1, "{compact:#}");
    let correction = &compact["evidence"][0];
    assert_eq!(correction["id"], latest);
    assert_eq!(correction["title"], after);
    assert_eq!(
        correction["recorded_limitations"],
        json!([after_limit, second_limit])
    );
    assert_eq!(
        correction["revises"],
        json!([{"observation":earlier, "note_omitted":true}])
    );
    let text = cli(&cwd, &["brief"]);
    for part in [
        after,
        after_limit,
        second_limit,
        "citations  shown 4",
        "note omitted",
    ] {
        assert!(text.contains(part), "{part} missing:\n{text}");
    }
    for (position, citation) in compact["citations"].as_array().unwrap().iter().enumerate() {
        let line = position + 1;
        assert_eq!(citation["lines"], json!({"start":line, "end":line}));
        assert!(text.contains(citation["cite"].as_str().unwrap()), "{text}");
    }

    let argv: Vec<&str> = compact["complete_read_argv"]
        .as_array()
        .unwrap()
        .iter()
        .skip(1)
        .map(|part| part.as_str().unwrap())
        .collect();
    let (code, output) = run(&cwd, &argv, None);
    assert_eq!(code, 0, "{output}");
    let recovered: Value = serde_json::from_str(&output).unwrap();
    assert_eq!(recovered["snapshot"], compact["snapshot"]);
    assert_eq!(
        recovered["evidence"][0]["recorded_limitations"],
        json!([before_limit])
    );
    assert_eq!(recovered["evidence"][1]["revises"][0]["note"], note);

    // Explicit caps still account for every byte, even below the minimum
    // envelope. The repair returns honest omissions at the advertised size.
    let (code, refused) = try_cli(
        &cwd,
        &["--json", "brief", "--level", "compact", "--max-bytes", "1"],
    );
    assert_ne!(code, 0);
    let refused: Value = serde_json::from_str(&refused).unwrap();
    assert_eq!(refused["error"]["code"], "BUDGET_TOO_SMALL");
    let minimum = refused["error"]["expected"]["minimum_bytes"]
        .as_u64()
        .unwrap();
    let bounded = cli(
        &cwd,
        &[
            "--json",
            "brief",
            "--level",
            "compact",
            "--max-bytes",
            &minimum.to_string(),
        ],
    );
    assert!(bounded.len() as u64 <= minimum, "{bounded}");
    let bounded: Value = serde_json::from_str(&bounded).unwrap();
    assert_eq!(bounded["omitted_items"]["evidence"], 2);
    assert!(bounded["complete_read_argv"].is_array());
}

#[test]
fn a_withheld_correction_keeps_its_note_and_claim_out_of_pinned_reads() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let (_, first, second) = linked(cwd);
    let brief = json_of(cwd, &["brief", "--level", "compact"]);
    let snapshot = brief["snapshot"]["sequence"].as_u64().unwrap().to_string();
    let case = brief["case"]["id"].as_str().unwrap();
    let raise = json!({
        "schema_version": "inv.command.v1", "command_id": "withhold-correction",
        "case_id": case, "actor": ACTOR, "preconditions": [],
        "operations": [{"op": "classification.raise", "payload": {
            "subject_ref": {"id": second, "revision": 1},
            "level": "restricted", "reason": "Internal benchmark methodology."
        }}],
    });
    let (code, output) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "record",
            "--input",
            "-",
        ],
        Some(&raise.to_string()),
    );
    assert_eq!(code, 0, "{output}");

    for command in [
        vec![
            "brief",
            "--level",
            "compact",
            "--snapshot",
            snapshot.as_str(),
        ],
        vec![
            "show",
            first.as_str(),
            "--snapshot",
            snapshot.as_str(),
            "--depth",
            "full",
        ],
    ] {
        let view = json_of(cwd, &command);
        let output = view.to_string();
        assert!(!output.contains(NOTE), "{output}");
        assert!(!output.contains("faithful gives"), "{output}");
        assert!(!output.contains("against a faithful one"), "{output}");
        let earlier = if command[0] == "brief" {
            view["evidence"]
                .as_array()
                .unwrap()
                .iter()
                .find(|item| item["id"] == first)
                .unwrap()
        } else {
            &view
        };
        assert_eq!(earlier["revised_by"][0]["observation"], second.as_str());
        assert_eq!(earlier["revised_by"][0]["content_state"], "restricted");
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
    assert!(out.contains("observation add --revises OBS_ID"), "{out}");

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
            next["finishing"]["rule_version"], "slice-gaps.v10",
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

#[test]
fn observation_help_explains_new_evidence_and_keeps_evidence_flags() {
    let cwd = std::env::current_dir().unwrap();
    let (code, correct) = run(&cwd, &["observation", "correct", "--help"], None);
    assert_eq!(code, 0, "{correct}");
    assert!(correct.contains("Select the lines that support the reason"));
    assert!(
        correct
            .contains("--revises OBS_ID --revision-note 'The source corrected its earlier claim'")
    );
    assert!(correct.find("For new evidence").unwrap() < correct.find("Usage:").unwrap());
    for flag in [
        "--reason",
        "--source",
        "--lines",
        "--quote",
        "--validity",
        "--revises",
        "--revision-note",
    ] {
        assert!(correct.contains(flag), "missing {flag}: {correct}");
    }
    let (code, add) = run(&cwd, &["observation", "add", "--help"], None);
    assert_eq!(code, 0, "{add}");
    for flag in [
        "--source",
        "--lines",
        "--quote",
        "--value",
        "--unit",
        "--caveat",
        "--validity",
        "--revises",
        "--revision-note",
    ] {
        assert!(add.contains(flag), "missing {flag}: {add}");
    }
}
