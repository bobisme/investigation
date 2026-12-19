//! bn-1sob: every read surface cites an Observation by the file and the
//! lines its quote occupies, `` `pool.log` lines 1–2 (quote verified) ``,
//! not by selector type and artifact ID.
//!
//! - One case, built through the binary, holds every edge case the bone
//!   names: a multi-line quote, quotes on single lines, a quote inside one
//!   line, a source read from standard input, a quote on one huge line, a
//!   binary source cited by byte range, two sources with one file name, a
//!   source titled with a local absolute path, and a withdrawn source. The
//!   case-report, `explain` and `show` are checked against each.
//! - Round trip: for every citation by line printed in a case-report of that
//!   case and of the four scenario fixtures, `source read SRC --lines N-M`
//!   prints text that contains the quote the report shows under it.
//! - A public export of a cleared case cites by file and lines with remapped
//!   IDs, and leaks neither a canonical ID nor a local path.
//! - Bytes deleted from the store are said to be unavailable.
//! - Goldens: the case-report of every case and `explain` of every
//!   conclusion and decision of the four demo scenarios, under
//!   `fixtures/report-goldens/`. `INVESTIGATION_BLESS_REPORT_GOLDENS=1`
//!   rewrites them; check each diff by hand.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

use crate::support::fixtures;

const ACTOR: &str = "agent:citations";
const REVIEWER: &str = "agent:citation-reviewer";
const BLESS: &str = "INVESTIGATION_BLESS_REPORT_GOLDENS";

const POOL: &str = "12:00:01 pool: checkout conn-7 for job 41\n\
                    12:00:01 job 41: awaiting callback\n\
                    12:00:31 pool: wait timeout, 0 free connections\n\
                    12:00:45 job 41: callback received, conn-7 released\n";

fn invoke(cwd: &Path, args: &[&str], stdin: Option<&[u8]>) -> (bool, String) {
    let mut command = Command::new(env!("CARGO_BIN_EXE_investigation"));
    command
        .current_dir(cwd)
        .env_remove("AGENT")
        .env_remove("FORMAT")
        .env_remove("INVESTIGATION_SESSION")
        .args(args)
        .stdout(Stdio::piped())
        .stderr(Stdio::piped())
        .stdin(if stdin.is_some() {
            Stdio::piped()
        } else {
            Stdio::null()
        });
    let mut process = command.spawn().unwrap();
    if let Some(stdin) = stdin {
        process.stdin.take().unwrap().write_all(stdin).unwrap();
    }
    let output = process.wait_with_output().unwrap();
    (
        output.status.success(),
        String::from_utf8(output.stdout).unwrap(),
    )
}

fn ok(cwd: &Path, args: &[&str], stdin: Option<&[u8]>) -> String {
    let (success, out) = invoke(cwd, args, stdin);
    assert!(success, "{args:?}\n{out}");
    out
}

fn json_of(cwd: &Path, args: &[&str]) -> Value {
    let mut argv = args.to_vec();
    argv.extend(["--format", "json"]);
    serde_json::from_str(&ok(cwd, &argv, None)).unwrap()
}

/// A case started from standard input in a fresh directory, whose
/// workspace is `./casework`.
struct Case {
    _dir: tempfile::TempDir,
    root: PathBuf,
    id: String,
    /// The source `start --attach -` read from standard input.
    stdin: String,
    keys: usize,
}

impl Case {
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        fs::write(root.join("pool.log"), POOL).unwrap();
        let started: Value = serde_json::from_str(&ok(
            &root,
            &[
                "start",
                "What held the connection?",
                "--attach",
                "-",
                "--actor",
                ACTOR,
                "--format",
                "json",
            ],
            Some(b"Checkout timed out at 12:00:31.\n"),
        ))
        .unwrap();
        let created = |prefix: &str| {
            started["created"]
                .as_array()
                .unwrap()
                .iter()
                .filter_map(|change| change["id"].as_str())
                .find(|id| id.starts_with(prefix))
                .unwrap()
                .to_owned()
        };
        Self {
            id: created("case-"),
            stdin: created("src-"),
            _dir: dir,
            root,
            keys: 0,
        }
    }

    fn args<'a>(&'a self, tail: &[&'a str]) -> Vec<&'a str> {
        let mut argv = vec!["--workspace", "casework", "--actor", ACTOR];
        argv.extend(tail);
        argv
    }

    fn run(&self, tail: &[&str]) -> String {
        ok(&self.root, &self.args(tail), None)
    }

    fn json(&self, tail: &[&str]) -> Value {
        json_of(&self.root, &self.args(tail))
    }

    /// One batch; returns the IDs its labels name.
    fn batch(&self, lines: &str) -> Value {
        let receipt: Value = serde_json::from_str(&ok(
            &self.root,
            &self.args(&["batch", "-", "--format", "json"]),
            Some(lines.as_bytes()),
        ))
        .unwrap();
        // Items by label, and the sources a `source add` line added.
        let mut labels = receipt["items"].clone();
        for added in receipt["batch_sources"].as_array().into_iter().flatten() {
            if let Some(name) = added["label"].as_str() {
                labels[name] = added["sources"][0].clone();
            }
        }
        labels
    }

    fn submit(&mut self, actor: &str, op: &str, payload: Value) -> Value {
        self.keys += 1;
        let command = json!({
            "schema_version": "inv.command.v1", "command_id": format!("citations-{}", self.keys),
            "case_id": self.id, "actor": actor, "preconditions": [],
            "operations": [{"op": op, "payload": payload}]
        });
        let receipt: Value = serde_json::from_str(&ok(
            &self.root,
            &[
                "--workspace",
                "casework",
                "record",
                "--input",
                "-",
                "--format",
                "json",
            ],
            Some(command.to_string().as_bytes()),
        ))
        .unwrap();
        assert_eq!(receipt["result"], "committed", "{op}: {receipt:#}");
        receipt
    }

    fn record(&self, id: &str) -> Value {
        self.json(&["show", id, "--depth", "full"])["record"].clone()
    }

    /// The revision reference of a record's current revision.
    fn current(&self, id: &str) -> Value {
        json!({"id": id, "revision": self.record(id)["header"]["revision"]})
    }

    /// Clear a record for the public audience by a reviewed downgrade.
    fn clear(&mut self, id: &str) {
        let subject = self.current(id);
        // An Artifact's input is bound to the digest of its retained bytes.
        let digest = self.record(id)["body"]["digest"].clone();
        self.submit(
            REVIEWER,
            "classification.downgrade",
            json!({
                "subject_ref": subject, "level": "public",
                "reason": "Reviewed for publication.",
                "transformation": {
                    "inputs": [{"input_ref": subject, "digest": digest}],
                    "transformation": "manual_review", "version": "1",
                    "redaction_decisions": [{"scope": "Whole record", "action": "retained",
                        "rationale": "Nothing in it is sensitive."}],
                    "output_digest": digest
                },
                "review": {"method": "Read the whole record.", "coverage": "whole_output",
                    "examined": [subject]}
            }),
        );
    }

    fn export(&self, kind: &str, audience: &str) -> String {
        self.keys_export(kind, audience, &[])
    }

    fn keys_export(&self, kind: &str, audience: &str, extra: &[&str]) -> String {
        let out = format!("export-{kind}-{audience}-{}", extra.len());
        let mut tail = vec!["export", "--kind", kind, "--audience", audience, "--out"];
        tail.push(&out);
        tail.extend(extra);
        self.run(&tail);
        fs::read_to_string(self.root.join(&out).join(format!("{kind}.md"))).unwrap()
    }
}

/// The IDs `batch` labels: `@o1` and so on.
fn label(labels: &Value, name: &str) -> String {
    labels[name]
        .as_str()
        .unwrap_or_else(|| panic!("{name} in {labels}"))
        .to_owned()
}

/// The edge-case case: every kind of citation the bone names.
struct Edges {
    case: Case,
    ids: std::collections::BTreeMap<&'static str, String>,
}

fn edges() -> Edges {
    let mut case = Case::start();
    let root = case.root.clone();
    // One line of more than 4096 bytes: cited by byte range.
    let huge = format!(
        "{{\"pad\":\"{}\",\"needle\":\"needle-xyz\",\"tail\":\"{}\"}}\n",
        "x".repeat(3000),
        "y".repeat(3000)
    );
    fs::write(root.join("huge.json"), huge).unwrap();
    fs::write(root.join("dup.log"), "first capture: A\n").unwrap();
    fs::write(root.join("private.log"), "private hello\n").unwrap();
    fs::write(root.join("withdrawn.log"), "withdrawn says X\n").unwrap();
    fs::write(root.join("blob.bin"), b"\x00\x01\x02\xffBINARYDATA\xfe\n").unwrap();
    let stdin = case.stdin.clone();
    let labels = case.batch(&format!(
        "s1: source add pool.log
         s2: source add huge.json
         s3: source add dup.log
         s5: source add private.log --title /srv/private/private.log
         s6: source add withdrawn.log
         s7: source add blob.bin
         o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source @s1 --lines 1-2
         o2: observation add 'The pool then ran out of connections' --source @s1 --lines 3
         o3: observation add 'The callback released conn-7' --source @s1 --lines 4
         o4: observation add 'No connection was free' --source @s1 --quote '0 free connections'
         o5: observation add 'The attachment names the timeout' --source {stdin} --lines 1
         o6: observation add 'The minified trace holds the needle' --source @s2 --quote 'needle-xyz'
         o7: observation add 'The first capture shows A' --source @s3 --lines 1
         o9: observation add 'The private log says hello' --source @s5 --lines 1
         o10: observation add 'The withdrawn log says X' --source @s6 --lines 1
         c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 --support @o3 --support @o4 --scope 'This log'
"
    ));
    // The same file name again, with new bytes: a second source.
    fs::write(root.join("dup.log"), "second capture: B\n").unwrap();
    let second = case.batch(
        "s4: source add dup.log
         o8: observation add 'The second capture shows B' --source @s4 --lines 1
",
    );
    let mut ids = std::collections::BTreeMap::new();
    for name in [
        "s1", "s2", "s3", "s5", "s6", "s7", "o1", "o2", "o3", "o4", "o5", "o6", "o7", "o9", "o10",
        "c1",
    ] {
        ids.insert(name, label(&labels, name));
    }
    for name in ["s4", "o8"] {
        ids.insert(name, label(&second, name));
    }
    // A binary source has no lines: a measurement cites its bytes 4..14.
    let original = case.json(&["source", "list"])["sources"]
        .as_array()
        .unwrap()
        .iter()
        .find(|source| source["id"] == ids["s7"].as_str())
        .map(|_| ())
        .and_then(|()| {
            fs::read_dir(
                root.join("casework/state/cases")
                    .join(&case.id)
                    .join("events"),
            )
            .unwrap()
            .filter_map(|entry| {
                let event: Value =
                    serde_json::from_slice(&fs::read(entry.unwrap().path()).unwrap()).ok()?;
                event["accepted_operations"]["records"]
                    .as_array()?
                    .iter()
                    .find(|record| {
                        record["body"]["source"]["id"] == ids["s7"].as_str()
                            && record["header"]["id"]
                                .as_str()
                                .is_some_and(|id| id.starts_with("art-"))
                    })
                    .cloned()
            })
            .next()
        })
        .unwrap();
    let receipt = case.submit(
        ACTOR,
        "observation.add",
        json!({
            "value": {"kind": "measurement", "value": "10", "unit": "bytes"},
            "basis": {"kind": "source",
                "artifact_ref": {"id": original["header"]["id"], "revision": 1},
                "selector": {"schema_version": "inv.selector.v1",
                    "artifact_digest": original["body"]["digest"],
                    "selector": {"type": "byte_range", "start": 4, "end": 14}},
                "text_quote": null},
            "validity": "unknown", "quality": [], "limitations": [],
            "evidence_kind": "observational", "variables_changed": []
        }),
    );
    ids.insert(
        "o11",
        receipt["created"][0]["id"].as_str().unwrap().to_owned(),
    );
    let withdrawn = ids["s6"].clone();
    case.run(&[
        "source",
        "withdraw",
        &withdrawn,
        "--category",
        "collection_error",
        "--reason",
        "The wrong file was added.",
    ]);
    Edges { case, ids }
}

/// `show ID` in text, after its first line.
fn shown(case: &Case, id: &str) -> String {
    case.run(&["show", id])
}

#[test]
fn every_surface_cites_the_file_and_lines_of_each_quote() {
    let Edges { case, ids } = edges();
    let src = |name: &str| ids[name].clone();
    let report = case.export("case-report", "internal");
    let explain = case.run(&["explain", &ids["c1"]]);
    let read = |source: &str, lines: &str| {
        format!(
            "read: investigation --workspace {} --case {} source read {source} --lines {lines}",
            case.root.join("casework").display(),
            case.id
        )
    };

    // A multi-line quote, quotes on single lines and a quote inside one
    // line: one cite each, never merged, on every surface.
    for (observation, markdown, text, lines) in [
        (
            "o1",
            "`pool.log` lines 1\u{2013}2",
            "\"pool.log\" lines 1-2",
            "1-2",
        ),
        ("o2", "`pool.log` line 3", "\"pool.log\" line 3", "3"),
        ("o3", "`pool.log` line 4", "\"pool.log\" line 4", "4"),
        ("o4", "`pool.log` line 3", "\"pool.log\" line 3", "3"),
    ] {
        let id = &ids[observation];
        assert!(
            report.contains(&format!(" {markdown}, quote verified:\n```")),
            "{observation}\n{report}"
        );
        assert!(
            report.contains(&format!("{id}` revision 1, ")),
            "{observation}\n{report}"
        );
        let show = shown(&case, id);
        assert!(
            show.contains(&format!("\ncites {text} (quote verified)\n")),
            "{show}"
        );
        assert!(show.contains(&read(&src("s1"), lines)), "{show}");
        let full = case.run(&["show", id, "--depth", "full"]);
        assert_eq!(full.matches("\ncites ").count(), 1, "{full}");
        assert!(
            explain.contains(&format!("    cites {text} (quote verified)\n")),
            "{explain}"
        );
        assert!(explain.contains(&read(&src("s1"), lines)), "{explain}");
    }
    // Each line is cited apart, under its own observation; the conclusion's
    // evidence names those observations.
    for cite in [
        " `pool.log` lines 1\u{2013}2, quote verified:",
        " `pool.log` line 4, quote verified:",
    ] {
        assert_eq!(report.matches(cite).count(), 1, "{cite}\n{report}");
    }
    assert_eq!(
        report
            .matches(" `pool.log` line 3, quote verified:")
            .count(),
        2,
        "{report}"
    );
    assert!(!report.contains("lines 1\u{2013}4"), "{report}");
    assert!(!report.contains("selector `whole`"), "{report}");
    // The quote inside line 3 is printed under its line.
    assert!(
        report.contains("```text\n0 free connections\n```"),
        "{report}"
    );

    // Standard input: named so, with its source's label in the body and its
    // ID in the appendix.
    let stdin = &case.stdin;
    let stdin_label = label_of(&report, stdin);
    assert!(
        report.contains(&format!(
            " standard input ({stdin_label}) line 1, quote verified:"
        )),
        "{report}"
    );
    let show = shown(&case, &ids["o5"]);
    assert!(
        show.contains(&format!(
            "cites standard input ({stdin}) line 1 (quote verified)"
        )),
        "{show}"
    );
    assert!(show.contains(&read(stdin, "1")), "{show}");

    // One huge line and a binary source: byte ranges.
    assert!(
        report.contains(" `huge.json` bytes 3020\u{2013}3030, quote verified:"),
        "{report}"
    );
    assert!(
        shown(&case, &ids["o6"]).contains("cites \"huge.json\" bytes 3020-3030 (quote verified)")
    );
    assert!(
        report.contains(" `blob.bin` bytes 4\u{2013}14, no quote; selector verified."),
        "{report}"
    );
    let binary = shown(&case, &ids["o11"]);
    assert!(
        binary.contains("cites \"blob.bin\" bytes 4-14 (no quote; selector verified)"),
        "{binary}"
    );
    assert!(!binary.contains("read: "), "{binary}");

    // Two sources named dup.log: told apart by label in the body and by ID
    // elsewhere, each read by its own.
    for (source, observation) in [("s3", "o7"), ("s4", "o8")] {
        let id = src(source);
        let label = label_of(&report, &id);
        assert!(
            report.contains(&format!(" `dup.log` ({label}) line 1, quote verified:")),
            "{report}"
        );
        let show = shown(&case, &ids[observation]);
        assert!(
            show.contains(&format!("cites \"dup.log\" ({id}) line 1 (quote verified)")),
            "{show}"
        );
        assert!(show.contains(&read(&id, "1")), "{show}");
    }

    // A title that is a local absolute path is elided everywhere.
    for text in [
        report.clone(),
        shown(&case, &ids["o9"]),
        case.run(&["show", &ids["o9"], "--depth", "full"]),
    ] {
        assert!(!text.contains("/srv/private"), "{text}");
        assert!(text.contains("local path elided) / private.log"), "{text}");
    }

    // A withdrawn source says so, keeps its line, and offers no read.
    assert!(
        report.contains(
            " `withdrawn.log` line 1, quote verified; source withdrawn from evidentiary use: excerpt withheld."
        ) && !report.contains("withdrawn says X"),
        "{report}"
    );
    let show = shown(&case, &ids["o10"]);
    assert!(
        show.contains(
            "cites \"withdrawn.log\" line 1 (quote verified; source withdrawn from evidentiary use)"
        ),
        "{show}"
    );
    assert!(!show.contains("read: "), "{show}");

    // JSON: `show` carries the citation, the brief its cite lines.
    let citation = &case.json(&["show", &ids["o1"]])["citation"];
    assert_eq!(citation["lines"], json!({"start":1,"end":2}));
    assert_eq!(citation["source"]["name"], "pool.log");
    assert_eq!(citation["read_id"], src("s1").as_str());
    assert_eq!(citation["quote_state"], "verified");
    let brief = case.json(&["brief"]);
    let cites: Vec<&str> = brief["citations"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|cite| cite["cite"].as_str())
        .collect();
    assert!(
        cites.contains(
            &format!("standard input ({stdin}) line 1 \"Checkout timed out at 12:00:31.\"")
                .as_str()
        ),
        "{cites:#?}"
    );
    assert!(
        cites.contains(
            &format!("\"dup.log\" ({}) line 1 \"second capture: B\"", src("s4")).as_str()
        ),
        "{cites:#?}"
    );
    assert!(
        cites.contains(&"\"pool.log\" lines 1-2 \"12:00:01 pool: checkout conn-7 for job 41\\n12:00:01 job 41: awaiting callback\""),
        "{cites:#?}"
    );

    // The other report kinds cite the same way.
    let analysis = case.export("analysis-report", "internal");
    assert!(
        analysis.contains(
            "\nJob 41 held conn-7 while it awaited a callback. `pool.log` lines 1\u{2013}2, quote \
             verified:\n```text\n"
        ),
        "{analysis}"
    );
    assert!(
        analysis.contains(" `blob.bin` bytes 4\u{2013}14, no quote; selector verified."),
        "{analysis}"
    );
}

/// A log repeats lines: `--lines 3` records the range it names, so the
/// quote is verified at line 3 though line 1 holds the same text, and every
/// surface cites line 3.
#[test]
fn a_repeated_line_is_verified_and_cited_where_it_was_named() {
    let case = Case::start();
    fs::write(
        case.root.join("retry.log"),
        "retry connect\nok\nretry connect\nok\n",
    )
    .unwrap();
    let labels = case.batch(
        "s1: source add retry.log
         o1: observation add 'The second retry' --source @s1 --lines 3
         o2: observation add 'The second connect' --source @s1 --lines 3 --quote connect
",
    );
    for name in ["o1", "o2"] {
        let observation = label(&labels, name);
        let body = &case.record(&observation)["body"];
        assert_eq!(
            body["basis"]["selector"]["selector"]["type"], "text_lines",
            "{body}"
        );
        assert_eq!(body["basis"]["selector"]["selector"]["start_line"], 3);
        assert_eq!(body["basis"]["text_quote"]["state"], "verified", "{body}");
        assert_eq!(body["validity"], "valid", "{body}");
        let show = shown(&case, &observation);
        assert!(
            show.contains("\ncites \"retry.log\" line 3 (quote verified)\n"),
            "{show}"
        );
    }
    let report = case.export("case-report", "internal");
    assert_eq!(
        report
            .matches(" `retry.log` line 3, quote verified:")
            .count(),
        2,
        "{report}"
    );
    assert!(!report.contains("`retry.log` line 1"), "{report}");
    let brief = case.json(&["brief"]);
    assert_eq!(
        brief["citations"][0]["cite"], "\"retry.log\" line 3 \"retry connect\"",
        "{brief}"
    );
    assert_eq!(
        round_trip(&case.root, &["--workspace", "casework"], &report, None),
        2
    );
}

#[test]
fn bytes_gone_from_the_store_are_said_to_be_unavailable() {
    let case = Case::start();
    fs::write(case.root.join("gone.log"), "alpha\nbeta gamma\n").unwrap();
    let labels = case.batch(
        "s1: source add gone.log
         o1: observation add 'Beta follows alpha' --source @s1 --lines 2
",
    );
    let observation = label(&labels, "o1");
    let artifact = case.json(&["show", &observation])["citation"]["artifact"]
        .as_str()
        .unwrap()
        .to_owned();
    let digest = case.record(&artifact)["body"]["digest"]
        .as_str()
        .unwrap()
        .strip_prefix("sha256:")
        .unwrap()
        .to_owned();
    fs::remove_file(
        case.root
            .join("casework/state/blobs/sha256")
            .join(&digest[..2])
            .join(&digest),
    )
    .unwrap();
    let show = shown(&case, &observation);
    assert!(
        show.contains(
            "cites \"gone.log\" (quote verified; source bytes no longer available; place not located)"
        ),
        "{show}"
    );
    assert!(!show.contains("read: "), "{show}");
    let citation = &case.json(&["show", &observation])["citation"];
    assert_eq!(citation["bytes_state"], "unavailable");
    assert_eq!(citation["quote"], "beta gamma");
}

#[test]
fn a_public_export_cites_by_file_with_remapped_ids_and_no_path() {
    let mut case = Case::start();
    fs::write(case.root.join("private.log"), "private hello\n").unwrap();
    let labels = case.batch(
        "s1: source add pool.log
         s2: source add private.log --title /srv/private/private.log
         o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source @s1 --lines 1-2
         o2: observation add 'The private log says hello' --source @s2 --lines 1
",
    );
    let case_id = case.id.clone();
    case.clear(&case_id);
    let mut canonical = vec![case_id];
    for (source, observation) in [("s1", "o1"), ("s2", "o2")] {
        let observation = label(&labels, observation);
        let citation = case.json(&["show", &observation])["citation"].clone();
        let derivative = citation["artifact"].as_str().unwrap().to_owned();
        let original = case.record(&derivative)["body"]["transforms"][0]["input"]["id"]
            .as_str()
            .unwrap()
            .to_owned();
        for id in [label(&labels, source), original, derivative, observation] {
            case.clear(&id);
            canonical.push(id);
        }
    }
    let report = case.keys_export("case-report", "public", &[]);
    assert!(
        report.contains(" `pool.log` lines 1\u{2013}2, quote verified:"),
        "{report}"
    );
    assert!(
        report.contains(" `(local path elided) / private.log` line 1, quote verified:"),
        "{report}"
    );
    for id in &canonical {
        assert!(!report.contains(id.as_str()), "{id}\n{report}");
    }
    assert!(!report.contains("/srv/private"), "{report}");
    assert!(!report.contains(case.root.to_str().unwrap()), "{report}");
    // The withheld standard-input source is not named or counted.
    assert!(!report.contains("standard input"), "{report}");
}

// ------------------------------------------------------------ Round trip

/// The label a case-report's body gives `id`, read from its appendix.
fn label_of(report: &str, id: &str) -> String {
    let needle = format!(": `{id}` revision");
    report
        .split("\n## Appendix: records and verification\n")
        .nth(1)
        .unwrap_or_default()
        .lines()
        .find(|line| line.starts_with("- ") && line.contains(&needle))
        .map(|line| line[2..line.find(&needle).unwrap()].to_owned())
        .unwrap_or_else(|| panic!("{id} is not in the appendix\n{report}"))
}

/// Each citation by line a case-report's body quotes: the observation ID,
/// the first and last line, and the excerpt shown under it (`None` when the
/// quote was shortened). The body names no ID, so each quoted paragraph is
/// matched to the observation whose statement it opens with.
fn line_citations(
    report: &str,
    observations: &[(String, String)],
) -> Vec<(String, u64, u64, Option<String>)> {
    let body = report
        .split("\n## Appendix: records and verification\n")
        .next()
        .unwrap_or_default();
    let lines: Vec<&str> = body.lines().collect();
    let mut out = Vec::new();
    for (index, line) in lines.iter().enumerate() {
        // Only a span the quote verifies, shown in full here, is a claim
        // to check.
        if !line.contains(", quote verified") || !line.ends_with(':') {
            continue;
        }
        if !lines
            .get(index + 1)
            .is_some_and(|next| next.starts_with("```"))
        {
            continue;
        }
        let Some((id, _)) = observations.iter().find(|(_, title)| {
            let title = title.trim_end_matches('.');
            line.starts_with(&format!("{title}.")) || line.starts_with(&format!("{title} "))
        }) else {
            continue;
        };
        let head = line.split(", quote verified").next().unwrap();
        let words: Vec<&str> = head.split(' ').collect();
        let span = words.windows(2).rev().find_map(|pair| match pair {
            ["line", n] => n.parse::<u64>().ok().map(|n| (n, n)),
            ["lines", range] => {
                let (start, end) = range.split_once('\u{2013}')?;
                Some((start.parse().ok()?, end.parse().ok()?))
            }
            _ => None,
        });
        let Some((start, end)) = span else {
            continue;
        };
        let fence = lines[index + 1].trim_end_matches("text");
        let quote: Vec<&str> = lines[index + 2..]
            .iter()
            .take_while(|text| **text != fence)
            .copied()
            .collect();
        let shortened = lines
            .get(index + 2 + quote.len() + 1)
            .is_some_and(|next| next.contains("not shown") || next.starts_with("Lines longer"));
        let excerpt = (!shortened).then(|| quote.join("\n"));
        out.push((id.clone(), start, end, excerpt));
    }
    out
}

/// The case's observations as (ID, statement), from `observation list`.
fn observations(cwd: &Path, workspace: &[&str]) -> Vec<(String, String)> {
    let mut list = workspace.to_vec();
    list.extend(["observation", "list"]);
    json_of(cwd, &list)["records"]
        .as_array()
        .unwrap()
        .iter()
        .map(|record| {
            (
                record["id"].as_str().unwrap().to_owned(),
                record["title"].as_str().unwrap_or_default().to_owned(),
            )
        })
        .collect()
}

/// Check every citation by line of `report` against `source read`, run in
/// `cwd` with `workspace` args, and, given the export's `manifest`, that the
/// cited artifact is among its source digests (bn-2n8v); returns how many
/// were checked.
fn round_trip(cwd: &Path, workspace: &[&str], report: &str, manifest: Option<&Value>) -> usize {
    let mut checked = 0;
    let known = observations(cwd, workspace);
    for (observation, start, end, excerpt) in line_citations(report, &known) {
        let mut show = workspace.to_vec();
        show.extend(["show", observation.as_str()]);
        let shown = json_of(cwd, &show);
        let citation = shown["citation"].clone();
        if let Some(manifest) = manifest {
            let artifact = &citation["artifact"];
            assert!(artifact.is_string(), "{observation}: {shown}");
            assert!(
                manifest["sources"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .any(|source| source["artifact"]["id"] == *artifact),
                "{observation} cites {artifact}, which the manifest's sources do not list"
            );
        }
        let source = citation["read_id"]
            .as_str()
            .unwrap_or_else(|| panic!("{observation}: {citation}"));
        let lines = format!("{start}-{end}");
        let mut read = workspace.to_vec();
        read.extend(["source", "read", source, "--lines", lines.as_str()]);
        let printed = ok(cwd, &read, None);
        let text: Vec<&str> = printed
            .lines()
            .filter_map(|line| {
                let (number, text) = line.trim_start().split_once(" | ")?;
                number
                    .bytes()
                    .all(|byte| byte.is_ascii_digit())
                    .then_some(text)
            })
            .collect();
        assert_eq!(
            text.len() as u64,
            end - start + 1,
            "{observation}: {printed}"
        );
        if let Some(excerpt) = excerpt {
            assert!(
                text.join("\n").contains(&excerpt),
                "{observation} lines {lines} of {source} do not hold the printed quote\n\
                 quote: {excerpt:?}\nread: {printed}"
            );
        }
        checked += 1;
    }
    checked
}

#[test]
fn every_citation_by_line_in_a_report_reads_back_its_quote() {
    let Edges { case, .. } = edges();
    let report = case.export("case-report", "internal");
    let checked = round_trip(&case.root, &["--workspace", "casework"], &report, None);
    // Lines 1-2, 3, 4, the quote in line 3, standard input, two dup.log
    // captures, the private log and the withdrawn log, which is read by
    // artifact only when not withdrawn: it is skipped by `source read`.
    assert!(checked >= 8, "{checked}\n{report}");

    let mut total = 0;
    for scenario in fixtures::SCENARIOS {
        let dir = tempfile::tempdir().unwrap();
        let workspace = fixtures::workspace(scenario, &dir.path().join("ws"), false);
        let workspace = workspace.to_str().unwrap();
        for case_id in cases(Path::new(workspace)) {
            let out = dir.path().join(format!("report-{case_id}"));
            ok(
                dir.path(),
                &[
                    "--workspace",
                    workspace,
                    "--case",
                    &case_id,
                    "export",
                    "--kind",
                    "case-report",
                    "--audience",
                    "internal",
                    "--out",
                    out.to_str().unwrap(),
                ],
                None,
            );
            let report = fs::read_to_string(out.join("case-report.md")).unwrap();
            let manifest: Value = serde_json::from_str(
                &fs::read_to_string(out.join("export-manifest.json")).unwrap(),
            )
            .unwrap();
            total += round_trip(
                dir.path(),
                &["--workspace", workspace, "--case", &case_id],
                &report,
                Some(&manifest),
            );
        }
    }
    assert!(total > 0, "no scenario report cites a line");
}

/// The case IDs of a workspace, sorted.
fn cases(workspace: &Path) -> Vec<String> {
    let mut ids: Vec<String> = fs::read_dir(workspace.join("state/cases"))
        .unwrap()
        .map(|entry| entry.unwrap().file_name().to_string_lossy().into_owned())
        .filter(|name| name.starts_with("case-"))
        .collect();
    ids.sort();
    ids
}

// --------------------------------------------------------------- Goldens

/// The case-report of every case and `explain` of every conclusion and
/// decision of the four demo scenarios match `fixtures/report-goldens/`, and
/// so do the analysis report of `demo --scenario performance` (Scenario B)
/// and the decision record of `demo --scenario choice` (Scenario C), the
/// kinds ADR 0028's samples show for them (bn-3m2y).
#[test]
fn demo_scenario_reports_and_explains_match_their_goldens() {
    let bless = std::env::var_os(BLESS).is_some();
    let goldens = fixtures::repository().join("fixtures/report-goldens");
    let mut stale = Vec::new();
    for scenario in fixtures::SCENARIOS {
        // In /tmp whatever TMPDIR says: explain's byte budget counts the
        // absolute workspace path it prints, so a longer path leaves room
        // for fewer nodes than the goldens were blessed with (bn-32on).
        let dir = tempfile::tempdir_in("/tmp").unwrap();
        let path = fixtures::workspace(scenario, &dir.path().join("ws"), false);
        let workspace = path.to_str().unwrap();
        let mut explains = String::new();
        let kinds: &[&str] = match scenario {
            "scenario-b" => &["case-report", "analysis-report"],
            "scenario-c" => &["case-report", "decision-record"],
            _ => &["case-report"],
        };
        for case_id in cases(&path) {
            for kind in kinds {
                let out = dir.path().join(format!("{kind}-{case_id}"));
                ok(
                    dir.path(),
                    &[
                        "--workspace",
                        workspace,
                        "--case",
                        &case_id,
                        "export",
                        "--kind",
                        kind,
                        "--audience",
                        "internal",
                        "--out",
                        out.to_str().unwrap(),
                    ],
                    None,
                );
                let report = fs::read_to_string(out.join(format!("{kind}.md"))).unwrap();
                stale.extend(compare(
                    &goldens.join(scenario).join(format!("{case_id}.{kind}.md")),
                    &report,
                    bless,
                ));
            }
            let brief = json_of(
                dir.path(),
                &[
                    "--workspace",
                    workspace,
                    "--case",
                    &case_id,
                    "brief",
                    "--level",
                    "deep",
                    "--max-bytes",
                    "1000000",
                ],
            );
            let mut subjects: Vec<String> = ["full_outcomes", "outcomes"]
                .iter()
                .flat_map(|section| brief[section].as_array().cloned().unwrap_or_default())
                .filter_map(|item| item["id"].as_str().map(str::to_owned))
                .filter(|id| id.starts_with("concl-") || id.starts_with("dec-"))
                .collect();
            subjects.sort();
            subjects.dedup();
            for subject in subjects {
                let text = ok(
                    dir.path(),
                    &[
                        "--workspace",
                        workspace,
                        "--case",
                        &case_id,
                        "explain",
                        &subject,
                    ],
                    None,
                );
                explains.push_str(&format!("$ investigation explain {subject}\n"));
                explains.push_str(&text.replace(workspace, "WORKSPACE"));
                explains.push('\n');
            }
        }
        stale.extend(compare(
            &goldens.join(scenario).join("explain.txt"),
            &explains,
            bless,
        ));
    }
    assert!(
        stale.is_empty(),
        "these goldens changed; check the output, then rerun with {BLESS}=1:\n{}",
        stale.join("\n")
    );
}

fn compare(path: &Path, actual: &str, bless: bool) -> Option<String> {
    if bless {
        fs::create_dir_all(path.parent().unwrap()).unwrap();
        fs::write(path, actual).unwrap();
        return None;
    }
    let expected = fs::read_to_string(path).unwrap_or_default();
    (expected != actual).then(|| path.display().to_string())
}
