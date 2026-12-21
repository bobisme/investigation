//! bn-1fr8: `report check FILE` verifies a report an agent wrote against
//! the case (ADR 0035, items 3 and 4). The two samples in
//! `docs/adr/0035-samples/` are checked against fixture cases that
//! reproduce the records they cite, built here from the sources in
//! `fixtures/development/report-check/`; each sample's record IDs are
//! mapped onto the fixture's before the check. pkg-cost passes with the
//! four caveats of its validating review as warnings; query-scope passes;
//! the ADR's refused first draft gives its four problems. A small pool case
//! covers the other refusals. The refused draft is the executable example
//! of `docs/schema-v1.md` ("Checking a report the agent wrote"). Each step
//! logs its command, exit code and output; `cargo test --test report_check
//! -- --nocapture` shows them.

use std::{
    collections::{BTreeMap, BTreeSet},
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:investigator";
const REVIEWER: &str = "agent:reviewer";

/// One logged run of the binary in `cwd`: its exit code, stdout and stderr.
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
        println!("  stdin:\n{text}");
    }
    println!("  exit {code}\n  stdout:\n{stdout}\n  stderr:\n{stderr}");
    (code, stdout, stderr)
}

/// `args` in the case workspace as `actor`, as JSON; asserts exit 0 and
/// returns the receipt.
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

fn created(receipt: &Value) -> String {
    receipt["created"][0]["id"]
        .as_str()
        .unwrap_or_else(|| panic!("nothing created in {receipt}"))
        .to_owned()
}

/// One batch; asserts exit 0 and returns the item IDs by label.
fn batch(cwd: &Path, lines: &str) -> BTreeMap<String, String> {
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
    let receipt: Value =
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}"));
    receipt["items"]
        .as_object()
        .unwrap()
        .iter()
        .map(|(label, id)| (label.clone(), id.as_str().unwrap().to_owned()))
        .collect()
}

/// `report check FILE` with `extra` flags: exit code, stdout, stderr.
/// Each finishing step a Draft leaves that the actor could take now is
/// given a reason first ([`excused`]): these tests are about the other
/// checks, and `draft_reason.rs` tests that refusal (bn-3nbw).
fn check(cwd: &Path, file: &str, extra: &[&str]) -> (i32, String, String) {
    let excused = excused(cwd, file, extra);
    let extra: Vec<&str> = extra
        .iter()
        .copied()
        .chain(excused.iter().map(String::as_str))
        .collect();
    let args = [
        &["--workspace", "casework", "report", "check", file],
        &extra[..],
    ]
    .concat();
    run(cwd, &args, None)
}

/// The same, as the JSON envelope (on stdout, refused or not).
fn check_json(cwd: &Path, file: &str, extra: &[&str]) -> (i32, Value) {
    let excused = excused(cwd, file, extra);
    let extra: Vec<&str> = extra
        .iter()
        .copied()
        .chain(excused.iter().map(String::as_str))
        .collect();
    check_json_as_given(cwd, file, &extra)
}

/// `--draft-reason KEY=TEXT` for each step the check of `file` names as one
/// the actor can take now (bn-3nbw), unless `extra` gives reasons itself.
fn excused(cwd: &Path, file: &str, extra: &[&str]) -> Vec<String> {
    if extra.contains(&"--draft-reason") {
        return Vec::new();
    }
    let (_, value) = check_json_as_given(cwd, file, extra);
    let finishing = if value["finishing"].is_object() {
        &value["finishing"]
    } else {
        &value["error"]["actual"]["finishing"]
    };
    finishing["takeable"]
        .as_array()
        .into_iter()
        .flatten()
        .flat_map(|step| {
            [
                "--draft-reason".to_owned(),
                format!("{}=Left for this test", step["key"].as_str().unwrap()),
            ]
        })
        .collect()
}

/// `report check FILE --format json` with exactly `extra`.
fn check_json_as_given(cwd: &Path, file: &str, extra: &[&str]) -> (i32, Value) {
    let args = [
        &[
            "--workspace",
            "casework",
            "--format",
            "json",
            "report",
            "check",
            file,
        ],
        extra,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    let value =
        serde_json::from_str(&stdout).unwrap_or_else(|error| panic!("{error}: {stdout}\n{stderr}"));
    (code, value)
}

fn repo() -> PathBuf {
    Path::new(env!("CARGO_MANIFEST_DIR")).join("../..")
}

/// Copy a fixture's evidence files into `cwd/evidence`, so the sources are
/// named `evidence/FILE` as the samples quote them.
fn copy_evidence(cwd: &Path, fixture: &str) {
    let from = repo()
        .join("fixtures/development/report-check")
        .join(fixture)
        .join("evidence");
    std::fs::create_dir_all(cwd.join("evidence")).unwrap();
    for entry in std::fs::read_dir(from).unwrap() {
        let entry = entry.unwrap();
        std::fs::copy(entry.path(), cwd.join("evidence").join(entry.file_name())).unwrap();
    }
}

/// Start a case on `first`, add `second` as a source; the case and both
/// source IDs.
fn start(cwd: &Path, question: &str, first: &str, second: &str) -> (String, String, String) {
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start", question, "--attach", first, "--actor", ACTOR, "--format", "json",
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let started: Value = serde_json::from_str(&stdout).unwrap();
    let case = created(&started);
    let source = started["items"][0]["source_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let added = json_as(cwd, ACTOR, &["source", "add", second]);
    let other = added["items"][0]["source_id"].as_str().unwrap().to_owned();
    (case, source, other)
}

/// A sample report with its record IDs mapped onto the fixture's, written
/// to `cwd/NAME`.
fn write_sample(cwd: &Path, name: &str, ids: &BTreeMap<&str, String>) {
    let mut text =
        std::fs::read_to_string(repo().join("docs/adr/0035-samples").join(name)).unwrap();
    // Through placeholders: a fixture's random ID may equal another
    // sample ID, which a second pass would rewrite again.
    for (index, sample) in ids.keys().enumerate() {
        text = text.replace(&format!("`{sample}`"), &format!("`\u{0}{index}\u{0}`"));
    }
    for (index, fixture) in ids.values().enumerate() {
        text = text.replace(&format!("`\u{0}{index}\u{0}`"), &format!("`{fixture}`"));
    }
    std::fs::write(cwd.join(name), text).unwrap();
}

const PKG_CAVEATS: [&str; 3] = [
    "Model calls and input per call are not independent: each call re-sends the conversation so far.",
    "The package changed the binary, the agent instructions (v14 to v17) and the reviewer prompt at once; nothing here separates them.",
    "hyp-3f4 (more model calls cancelled the per-call cut) stays open: it fits the totals, but the call counts are as noisy as the input.",
];

const PKG_REVIEW_CAVEATS: [&str; 4] = [
    "run-spread.txt line 1 prints \"binary recorded in plan.json: old {} | new {}\", but plan.json does record binaries (old commit a8ad33cb, new 4bc997be, different sha256). The script drops dict values. The strongest evidence against hyp-7p6 is therefore not cited, and the printed line reads as if nothing was recorded.",
    "obs-1uh (input per call -8.6%) is weak support against hyp-7p6: it mixes phases; investigator per-call input rose 32% while reviser and closer fell, and per-call input also depends on conversation length. The Whole record line (obs-3c2, obs-17k: 3 summary-prompted full reads, none in the old trial) is the sound evidence.",
    "depth-full-lines.txt is pooled and unlabelled by trial; only depth-provenance shows the Whole record line occurs in the new trial alone.",
    "The interval treats the six families as exchangeable pairs; the conclusion is that the pair cannot resolve a 6-13% effect, which holds, but it does not show the package had no effect.",
];

/// `pkg_cost_case` in a new folder, made again when a fixture's random record ID equals an ID
/// that appears in the sample or its caveats as plain text for another record. `normalized`
/// reads words, so such a clash names the plain text by the wrong sample ID and the golden
/// differs from run to run (a three-character ID is one of 46,656; bn-2nny).
fn pkg_cost_case_without_clashes() -> (tempfile::TempDir, BTreeMap<&'static str, String>) {
    let sample = std::fs::read_to_string(repo().join("docs/adr/0035-samples/pkg-cost.md")).unwrap();
    let plain: BTreeSet<String> = sample
        .split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
        .chain(
            PKG_CAVEATS
                .iter()
                .chain(&PKG_REVIEW_CAVEATS)
                .flat_map(|text| text.split(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))),
        )
        .map(str::to_owned)
        .collect();
    for _ in 0..50 {
        let temp = tempfile::tempdir().unwrap();
        let ids = pkg_cost_case(temp.path());
        let clash = ids
            .iter()
            .any(|(sample, fixture)| fixture != sample && plain.contains(fixture));
        if !clash {
            return (temp, ids);
        }
    }
    panic!("fifty fixtures in a row drew a record ID that is plain text in the sample");
}

/// The pkg-cost sample's record IDs and the batch labels that stand for them.
const PKG_SAMPLE_LABELS: [(&str, &str); 11] = [
    ("hyp-7p6", "p76"),
    ("hyp-3f4", "f3h"),
    ("obs-ies", "ies"),
    ("obs-3f4", "f34"),
    ("obs-1bw", "bw1"),
    ("obs-17k", "k17"),
    ("obs-1uh", "uh1"),
    ("obs-c9q", "q9c"),
    ("obs-1v2", "v21"),
    ("obs-3m2", "m23"),
    ("obs-3c2", "c23"),
];

/// The pkg-cost case: answered, validated by a fresh-context review with
/// four caveats, closed; `hyp-3f4` stays open and unaddressed.
fn pkg_cost_case(cwd: &Path) -> BTreeMap<&'static str, String> {
    pkg_cost_with(cwd, || {})
}

fn pkg_cost_with(cwd: &Path, extra: impl FnOnce()) -> BTreeMap<&'static str, String> {
    copy_evidence(cwd, "pkg-cost");
    let (case, spread, depth) = start(
        cwd,
        "Why did the token-cost package seem to save only 3.4%?",
        "./evidence/run-spread.txt",
        "./evidence/depth-provenance.txt",
    );
    extra();
    let quote = |text: &str| format!("'{}'", text.replace('\'', "'\\''"));
    let caveats: String = PKG_CAVEATS
        .iter()
        .map(|caveat| format!(" --caveat {}", quote(caveat)))
        .collect();
    let items = batch(
        cwd,
        &format!(
            "\
ies: observation add 'Six families changed by -38% to +92%' --source {spread} --lines 4-9
f34: observation add 'The 95% interval is -39% to +70%' --source {spread} --lines 10
bw1: observation add 'Agents read whole records 87 times' --source {depth} --lines 16-17
k17: observation add 'Most whole-record reads were unprompted' --source {depth} --lines 15-20
uh1: observation add 'Input per call fell' --source {spread} --lines 10
q9c: observation add 'Investigators recorded more' --source {depth} --lines 22
v21: observation add 'More calls in the investigator phase' --source {depth} --lines 13
m23: observation add 'The trials recorded different binaries' --source {spread} --lines 1
c23: observation add 'A line only the new binary prints' --source {depth} --lines 19
td1: hypothesis add 'One run per family cannot resolve a 6 to 13% effect'
gis: hypothesis add 'Agents still read whole records'
p76: hypothesis add 'The test ran the old binary' --falsifier 'A line only the new binary prints'
f3h: hypothesis add 'More model calls cancelled the saving'
assessment add @td1 --relation supports --evidence @ies --evidence @f34 --reason 'The spread is far wider than the effect'
assessment add @gis --relation supports --evidence @bw1 --evidence @k17 --reason 'Most reads were whole records'
assessment add @p76 --relation contradicts --evidence @m23 --evidence @c23 --reason 'The new binary ran'
hypothesis dispose @p76 --lifecycle rejected_within_scope --reason 'The new binary ran'
a3: conclusion add 'The 3.4% is not a measured effect of the package' --support @ies --support @f34 --support @bw1 --support @k17 --support @uh1 --scope 'Two development trials' --confirms @td1 --confirms @gis --rules-out @p76{caveats} --would-change 'A repeat with several runs per family'
conclusion request-review @a3
"
        ),
    );
    let answer = items["a3"].clone();
    // The caveats quote sample IDs; record them with the fixture's IDs so
    // `normalized` maps them back, and a generated ID that happens to equal a
    // quoted sample ID cannot rename it (bn-3dny).
    let caveats: Vec<String> = PKG_REVIEW_CAVEATS
        .iter()
        .map(|caveat| {
            // One pass over the words, so an inserted ID is never rewritten.
            let mut out = String::new();
            let mut rest = *caveat;
            while !rest.is_empty() {
                let end = rest
                    .find(|c: char| !(c.is_ascii_alphanumeric() || c == '-'))
                    .map_or(rest.len(), |at| {
                        if at == 0 {
                            rest.chars().next().map_or(1, char::len_utf8)
                        } else {
                            at
                        }
                    });
                let (word, tail) = rest.split_at(end);
                match PKG_SAMPLE_LABELS.iter().find(|(sample, _)| *sample == word) {
                    Some((_, label)) => out.push_str(&items[*label]),
                    None => out.push_str(word),
                }
                rest = tail;
            }
            out
        })
        .collect();
    let mut review = vec![
        "review",
        "submit",
        &answer,
        "--verdict",
        "supports",
        "--method",
        "Read every cited file",
        "--isolation",
        "fresh_context_unblinded",
    ];
    for caveat in &caveats {
        review.extend(["--caveat", caveat.as_str()]);
    }
    let rev = created(&json_as(cwd, REVIEWER, &review));
    batch(
        cwd,
        &format!(
            "\
conclusion validate {answer} --review {rev}
r1: retrospective record --method 'Trial comparison' --worked 'Per-family spread' --none-misled 'Every step held' --residual 'One run per family' --costs 'An hour' --no-lesson-reason 'Nothing portable'
case close --outcome answered --answer 'The test cannot tell' --reason 'The spread settles it' --retrospective-ref @r1
"
        ),
    );
    let mut ids = BTreeMap::from([("case-2tz", case), ("concl-3a4", answer), ("rev-146", rev)]);
    for (sample, label) in PKG_SAMPLE_LABELS {
        ids.insert(sample, items[label].clone());
    }
    ids
}

/// pkg-cost.md passes with four warnings: the caveats of the validating
/// review, which the report leaves for its reviewer (its .check.txt).
#[test]
fn pkg_cost_sample_passes_with_the_review_caveats_as_warnings() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    let (concl, rev, case) = (&ids["concl-3a4"], &ids["rev-146"], &ids["case-2tz"]);

    let (code, stdout, stderr) = check(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    for line in [
        format!("report check: pass with 4 warnings. {case} at snapshot "),
        "audience internal".to_owned(),
        format!("status    Final: {case} is closed and {concl} is validated and current"),
        "records   13 cited, 13 resolve: 9 observations, 2 hypotheses, 1 conclusion, 1 review"
            .to_owned(),
        "quotes    2 of 2 match their source bytes".to_owned(),
        format!(
            "line 24  evidence/run-spread.txt lines 4-9 ({} records lines 4-9)",
            ids["obs-ies"]
        ),
        format!(
            "line 40  evidence/depth-provenance.txt lines 16-19 ({} records lines 15-20)",
            ids["obs-17k"]
        ),
        format!("answers   1 of 1 current conclusion(s) cited: {concl}"),
        "rivals    2 of 2 named with their state".to_owned(),
        format!(
            "line 56  {} \"Ruled out\" ({concl} rules it out)",
            ids["hyp-7p6"]
        ),
        format!(
            "line 52  {} \"stays open\" (still open; {concl} does not address it)",
            ids["hyp-3f4"]
        ),
        format!("caveats   3 of 3 caveats of {concl} found (lines 62, 60, 52)"),
        format!("0 of 4 caveats of the validating review {rev} found"),
        format!("{rev} caveat 1: \"run-spread.txt line 1 prints"),
        format!("{rev} caveat 4: \"The interval treats"),
        "not checked: whether each sentence says no more than the records it cites.".to_owned(),
        format!(
            "next: record it: investigation --workspace {ws} --case {case} report submit pkg-cost.md --audience internal; then hand over the case with it: investigation --workspace {ws} --case {case} export --kind web --audience internal",
            ws = cwd.join("casework").display()
        ),
    ] {
        assert!(stdout.contains(&line), "missing {line:?} in\n{stdout}");
    }

    let (code, value) = check_json(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{value}");
    assert_eq!(value["result"], "report_check", "{value}");
    assert_eq!(value["verdict"], "pass_with_warnings", "{value}");
    assert_eq!(value["problems"], json!([]), "{value}");
    let warnings = value["warnings"].as_array().unwrap();
    assert_eq!(warnings.len(), 4, "{value}");
    for (index, warning) in warnings.iter().enumerate() {
        let text = warning["warning"].as_str().unwrap();
        assert!(
            text.contains(&format!("{rev} caveat {}", index + 1)),
            "{warning}"
        );
    }
    assert_eq!(
        value["records"],
        json!({"cited": 13, "resolved": 13}),
        "{value}"
    );
}

const QUERY_CAVEATS: [&str; 4] = [
    "4 repetitions per question, correlated; parts 7 and 8 are separate runs and Luna moved from 20 to 17 of 24 with no change on its path, so differences of about 3 are noise",
    "The frozen grader counts extra IDs named in prose as wrong; no answer was regraded by hand",
    "Two Luna q14 misses came from the 4096-byte output cap cutting the scoped list, a harness choice",
    "hyp-2x1 names only filtering inside the right thread; the finding is wider: search hits outside it count too",
];

/// The query-scope case: a first review objects and raises a material
/// objection; a second review answers it; the conclusion is amended and
/// validated by a third that supersedes the second; closed. Returns the
/// sample-to-fixture IDs and the snapshot sequence just after the
/// objection, when the ADR's first draft was checked.
fn query_scope_case(cwd: &Path) -> (BTreeMap<&'static str, String>, u64) {
    copy_evidence(cwd, "query-scope");
    let (case, failures, tables) = start(
        cwd,
        "Why does Haiku find fewer records than Luna with --under?",
        "./evidence/failures-part8.txt",
        "./evidence/tables-part8.txt",
    );
    let caveats: String = QUERY_CAVEATS
        .iter()
        .map(|caveat| format!(" --caveat '{caveat}'"))
        .collect();
    let items = batch(
        cwd,
        &format!(
            "\
qu9: observation add 'Haiku q14 grepped the right list with the question words' --source {failures} --lines 3-8
v16: observation add 'Every wrong Haiku session that reached the list filtered it' --source {failures} --lines 9
i25: observation add 'Before the fixes Haiku 16 and Luna 20' --source {tables} --lines 1
se2: observation add 'After the fixes Haiku 16 and Luna 17' --source {tables} --lines 5-6
lxl: observation add 'The models miss different questions' --source {tables} --lines 11-16
ok2: observation add 'All 6 cited-by greps kept the rows' --source {failures} --lines 10
j38: observation add 'Three q13 sessions never scoped the right question' --source {failures} --lines 11
aw3: observation add 'One wrong session stopped with a reply left' --source {failures} --lines 12
ad1: observation add 'Luna misses stopped with replies left' --source {failures} --lines 15
hv9: observation add 'Haiku 9 of 12 on another root' --source {tables} --lines 3-4
g03: observation add 'Two Luna q14 misses came from the output limit' --source {failures} --lines 16
x21: hypothesis add 'Haiku filters with the question words'
jr1: hypothesis add 'grep dropped the cited-by rows'
eb1: hypothesis add 'The 6-reply limit stops Haiku'
pw2: hypothesis add 'Copying the example root sends Haiku astray'
assessment add @x21 --relation supports --evidence @qu9 --evidence @v16 --reason 'Seven of eight misses'
c88: assessment add @jr1 --relation supports --evidence @ok2 --reason 'The citing question went to 8 of 8'
assessment add @eb1 --relation contradicts --evidence @aw3 --evidence @ad1 --reason 'Sessions stopped with replies left'
hypothesis dispose @eb1 --lifecycle rejected_within_scope --reason 'Sessions stopped with replies left'
ir3: conclusion add 'Haiku misses records written in other words' --support @qu9 --support @v16 --support @se2 --scope 'Part 8' --confirms @x21 --confirms @jr1 --rules-out @eb1 --keeps-open @pw2 --open-reason 'The fix is untested'{caveats} --would-change 'Haiku reads the scoped list without a filter and still misses'
conclusion request-review @ir3
"
        ),
    );
    let answer = items["ir3"].clone();
    let objecting = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &answer,
            "--verdict",
            "objects",
            "--method",
            "Recounted the misses",
            "--isolation",
            "fresh_context_unblinded",
        ],
    ));
    let raised = json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            &answer,
            "The cited counts do not support the filtering claim",
            "--scope",
            "The filtering claim",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
            "--review",
            &objecting,
        ],
    );
    let objection = created(&raised);
    let at_objection = raised["snapshot"]["sequence"].as_u64().unwrap();
    json_as(
        cwd,
        ACTOR,
        &[
            "conclusion",
            "amend",
            &answer,
            "--statement",
            "Haiku misses records written in other words: 7 of 8",
            "--reason",
            "Count every miss",
        ],
    );
    json_as(cwd, ACTOR, &["conclusion", "request-review", &answer]);
    let earlier = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &answer,
            "--verdict",
            "supports",
            "--method",
            "Recounted again",
            "--isolation",
            "fresh_context_unblinded",
            "--answers",
            &objection,
            "--caveat",
            "The part 7 gap of 4 is above the noise caveat",
        ],
    ));
    json_as(
        cwd,
        ACTOR,
        &[
            "conclusion",
            "amend",
            &answer,
            "--statement",
            "Haiku misses records written in other words; the gap of 1 is within the one observed swing",
            "--reason",
            "Correct the three faults",
        ],
    );
    json_as(cwd, ACTOR, &["conclusion", "request-review", &answer]);
    let validating = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &answer,
            "--verdict",
            "supports",
            "--method",
            "Read every cited record",
            "--isolation",
            "fresh_context_unblinded",
            "--supersedes",
            &earlier,
            "--caveat",
            "Spread rests on a single observed Luna swing (20 to 17); there is no Haiku repeat run, so spread is not estimated",
            "--caveat",
            "hyp-2x1 text names only in-thread filtering; the conclusion caveat already says search hits count too",
        ],
    ));
    batch(
        cwd,
        &format!(
            "\
conclusion validate {answer} --review {validating}
r1: retrospective record --method 'Session reading' --worked 'Reading every miss' --none-misled 'Every step held' --residual 'No Haiku repeat' --costs 'A day' --no-lesson-reason 'Nothing portable'
case close --outcome answered --answer 'Haiku filters with the question words' --reason 'The misses settle it' --retrospective-ref @r1
"
        ),
    );
    let mut ids = BTreeMap::from([
        ("case-28a", case),
        ("concl-3ir", answer),
        ("obj-ay6", objection),
        ("rev-1ob", earlier),
        ("rev-2sv", validating),
    ]);
    for (sample, label) in [
        ("hyp-1jr", "jr1"),
        ("hyp-1eb", "eb1"),
        ("hyp-2pw", "pw2"),
        ("hyp-2x1", "x21"),
        ("assess-c88", "c88"),
        ("obs-qu9", "qu9"),
        ("obs-1v6", "v16"),
        ("obs-2i5", "i25"),
        ("obs-2se", "se2"),
        ("obs-lxl", "lxl"),
        ("obs-2ok", "ok2"),
        ("obs-38j", "j38"),
        ("obs-3aw", "aw3"),
        ("obs-1ad", "ad1"),
        ("obs-9hv", "hv9"),
        ("obs-3g0", "g03"),
    ] {
        ids.insert(sample, items[label].clone());
    }
    (ids, at_objection)
}

/// query-scope.md passes: every caveat of the answer and of its validating
/// review is in the text, and the objection and an earlier review are
/// cited (its .check.txt). The ADR's first draft, checked at the snapshot
/// when the objection was open, is refused with its four problems.
#[test]
fn query_scope_sample_passes_and_the_first_draft_gives_four_problems() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let (ids, at_objection) = query_scope_case(cwd);
    write_sample(cwd, "query-scope.md", &ids);
    let (concl, case) = (&ids["concl-3ir"], &ids["case-28a"]);

    let (code, stdout, stderr) = check(cwd, "query-scope.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    for line in [
        format!("report check: pass. {case} at snapshot "),
        format!("status    Final: {case} is closed and {concl} is validated and current"),
        "quotes    2 of 2 match their source bytes".to_owned(),
        format!(
            "line 23  evidence/failures-part8.txt line 5 ({} records lines 3-8)",
            ids["obs-qu9"]
        ),
        format!(
            "line 34  evidence/tables-part8.txt lines 13-15 ({} records lines 11-16)",
            ids["obs-lxl"]
        ),
        format!(
            "line 49  {} \"Ruled out\" ({concl} rules it out)",
            ids["hyp-1eb"]
        ),
        format!(
            "line 50  {} \"Left open\" ({concl} keeps it open)",
            ids["hyp-2pw"]
        ),
        format!("caveats   4 of 4 caveats of {concl} found (lines 60, 61, 62, 63)"),
        format!(
            "2 of 2 caveats of the validating review {} found (lines 32, 63)",
            ids["rev-2sv"]
        ),
        format!(
            "history   1 of 1 objection(s) on {concl} cited ({}, resolved)",
            ids["obj-ay6"]
        ),
    ] {
        assert!(stdout.contains(&line), "missing {line:?} in\n{stdout}");
    }
    assert!(!stdout.contains("warning"), "{stdout}");
    let (code, value) = check_json(cwd, "query-scope.md", &[]);
    assert_eq!(code, 0, "{value}");
    assert_eq!(value["verdict"], "pass", "{value}");

    // The ADR's refused example: "Final." with the objection open, the
    // kept-open rival called "Ruled out", a quote with one byte changed
    // (byte 288 of source line 3), and the ruled-out rival left out.
    let source = std::fs::read_to_string(cwd.join("evidence/failures-part8.txt")).unwrap();
    let lines: Vec<&str> = source.split('\n').collect();
    let changed = format!("{}X{}", &lines[2][..287], &lines[2][288..]);
    let draft = format!(
        "# Why Haiku finds fewer records than Luna with `--under`\n\
         \n\
         **Final.** Case `{case}`. Answer `{concl}`, validated by a review in a separate session.\n\
         \n\
         ## Summary\n\
         \n\
         Haiku looks for records with the question's own words, and the scope root is not the cause.\n\
         \n\
         - **Copying the guide's example root sends Haiku into the wrong thread (`{pw2}`).** Ruled out.\n\
         \n\
         ## Findings\n\
         \n\
         One session shows the pattern:\n\
         `evidence/failures-part8.txt` lines 3\u{2013}4 (`{qu9}`):\n\
         ```text\n\
         {changed}\n\
         {line4}\n\
         ```\n",
        pw2 = ids["hyp-2pw"],
        qu9 = ids["obs-qu9"],
        line4 = lines[3],
    );
    std::fs::write(cwd.join("first-draft.md"), draft).unwrap();
    let snapshot = at_objection.to_string();
    let (code, stdout, stderr) = check(cwd, "first-draft.md", &["--snapshot", &snapshot]);
    assert_eq!(code, 5, "{stdout}\n{stderr}");
    for line in [
        format!("report check: refused, 4 problems. {case} at snapshot {snapshot} "),
        format!(
            "line 3   \"Final.\" but {concl} has an open objection ({}).",
            ids["obj-ay6"]
        ),
        format!("objection list --under {concl}"),
        format!(
            "line 9   {} is called \"ruled out\", but {concl} does not rule it out and it is still open.",
            ids["hyp-2pw"]
        ),
        format!("conclusion amend {concl} --rules-out {}", ids["hyp-2pw"]),
        "line 14  the quote is not evidence/failures-part8.txt lines 3-4: line 3 differs from byte 288 on."
            .to_owned(),
        "source read ".to_owned(),
        format!("-        {}, a rival that {concl} rules out, is not named.", ids["hyp-1eb"]),
    ] {
        assert!(stderr.contains(&line), "missing {line:?} in\n{stderr}");
    }

    // The documented example is this output, with IDs as labels.
    let mut labelled = stderr.replace(&cwd.join("casework").display().to_string(), "./casework");
    for (sample, label) in [
        ("case-28a", "<CASE>"),
        ("concl-3ir", "<C1>"),
        ("obj-ay6", "<OBJ1>"),
        ("hyp-2pw", "<H_OPEN>"),
        ("hyp-1eb", "<H_OUT>"),
        ("obs-qu9", "<O1>"),
    ] {
        labelled = labelled.replace(ids[sample].as_str(), label);
    }
    let labelled = labelled
        .split_once(" at snapshot ")
        .map(|(head, rest)| {
            let rest = rest.split_once("), ").map_or(rest, |(_, tail)| tail);
            format!("{head} at snapshot <N> (head <HASH>...), {rest}")
        })
        .unwrap();
    let labelled: String = labelled
        .lines()
        .map(|line| {
            line.split_once(" source read src-")
                .map_or(line.to_owned(), |(head, tail)| {
                    let rest = tail.split_once(' ').map_or("", |(_, rest)| rest);
                    format!("{head} source read <SRC1> {rest}")
                })
        })
        .collect::<Vec<_>>()
        .join("\n");
    println!("labelled:\n{labelled}");
    let doc = std::fs::read_to_string(repo().join("docs/schema-v1.md")).unwrap();
    let block = doc
        .split("### Checking a report the agent wrote")
        .nth(1)
        .expect("the schema document has the section")
        .split("```text\n")
        .nth(1)
        .and_then(|rest| rest.split("\n```").next())
        .expect("the section quotes report check's output");
    assert_eq!(
        block, labelled,
        "docs/schema-v1.md quotes report check as it prints"
    );

    let (code, value) = check_json(cwd, "first-draft.md", &["--snapshot", &snapshot]);
    assert_eq!(code, 5, "{value}");
    assert_eq!(value["error"]["code"], "GATE_FAILED", "{value}");
    let problems = value["error"]["actual"]["problems"].as_array().unwrap();
    let lines: Vec<Value> = problems
        .iter()
        .map(|problem| problem["line"].clone())
        .collect();
    assert_eq!(
        lines,
        [json!(3), json!(9), json!(14), Value::Null],
        "{value}"
    );
    for problem in problems {
        assert!(
            problem["fix"].as_str().is_some_and(|fix| !fix.is_empty()),
            "{problem}"
        );
    }
    assert_eq!(
        problems[0]["argv"].as_array().unwrap().last().unwrap(),
        &json!(concl),
        "{value}"
    );
}

const POOL_LOG: &str = "\
12:00:01 pool: checkout conn-7 for job 41
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
";

/// A pool case with a self-reviewed candidate answer; the labels' IDs.
fn pool_case(cwd: &Path) -> BTreeMap<String, String> {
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
            "--format",
            "json",
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let started: Value = serde_json::from_str(&stdout).unwrap();
    let source = started["items"][0]["source_id"]
        .as_str()
        .unwrap()
        .to_owned();
    let mut items = batch(
        cwd,
        &format!(
            "\
o1: observation add 'Job 41 held conn-7' --source {source} --lines 1
o2: observation add 'The pool then timed out' --source {source} --lines 2
h1: hypothesis add 'The job held the connection through its wait'
h2: hypothesis add 'The pool was too small'
assessment add @h2 --relation contradicts --evidence @o2 --reason 'One job held the only connection'
c1: conclusion add 'The job held conn-7 through its wait' --support @o1 --support @o2 --scope 'This log' --confirms @h1 --rules-out @h2 --caveat 'One log of one night'
conclusion request-review @c1
"
        ),
    );
    let review = created(&json_as(
        cwd,
        ACTOR,
        &[
            "review",
            "submit",
            &items["c1"],
            "--verdict",
            "supports",
            "--method",
            "Read the log again",
            "--isolation",
            "same_session_self_review",
        ],
    ));
    items.insert("v1".to_owned(), review);
    items.insert("case".to_owned(), created(&started));
    items
}

/// The other refusals, each at its report line: an ID that does not
/// resolve, a slot from `report draft`, a quote outside the passage its
/// observation recorded, a confirmed explanation called "ruled out", a
/// self-review called independent, "Final." on an open case with a
/// candidate answer, a record withheld from the audience, an answer left
/// uncited; and a Draft that names everything passes.
#[test]
fn each_refusal_names_its_line_and_fix() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pool_case(cwd);
    let [case, o1, o2, h1, h2, c1, v1] =
        ["case", "o1", "o2", "h1", "h2", "c1", "v1"].map(|label| ids[label].clone());

    let draft = format!(
        "# What held the connection\n\
         \n\
         **Draft.** Case `{case}`. Answer `{c1}`, with the caveat: one log of one night.\n\
         \n\
         The job held conn-7 (`{o1}`), and the pool then timed out (`{o2}`).\n\
         \n\
         `pool.log` line 1 (`{o1}`):\n\
         ```text\n\
         12:00:01 pool: checkout conn-7 for job 41\n\
         ```\n\
         \n\
         - `{h1}` is confirmed.\n\
         - `{h2}`, a pool too small, is ruled out (bn-30cw tracks the fix).\n\
         \n\
         The self-review `{v1}` read the log again.\n"
    );
    std::fs::write(cwd.join("draft.md"), &draft).unwrap();
    let (code, stdout, stderr) = check(cwd, "draft.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(stdout.starts_with("report check: pass."), "{stdout}");
    assert!(
        stdout.contains(&format!("status    Draft: {case} is ")),
        "{stdout}"
    );

    let bad = format!(
        "# What held the connection\n\
         \n\
         **Final.** Case `{case}`. Answer `{c1}`.\n\
         \n\
         The job held conn-7 (`{o1}`, `obs-zzzz9`).\n\
         \n\
         <!-- write: what the pool did -->\n\
         \n\
         `pool.log` line 3 (`{o1}`):\n\
         ```text\n\
         12:00:45 job 41: callback received, conn-7 released\n\
         ```\n\
         \n\
         - `{h1}` is ruled out.\n\
         - `{h2}` is ruled out.\n\
         \n\
         An independent review (`{v1}`) agreed.\n"
    );
    std::fs::write(cwd.join("bad.md"), &bad).unwrap();
    let (code, value) = check_json(cwd, "bad.md", &[]);
    assert_eq!(code, 5, "{value}");
    let problems = value["error"]["actual"]["problems"].as_array().unwrap();
    let by_line: Vec<(Value, String)> = problems
        .iter()
        .map(|problem| {
            (
                problem["line"].clone(),
                problem["problem"].as_str().unwrap().to_owned(),
            )
        })
        .collect();
    let expected = [
        (json!(3), format!("\"Final.\" but {c1} is ")),
        (json!(5), format!("obs-zzzz9 does not resolve in {case}.")),
        (
            json!(7),
            "a slot from report draft is still here.".to_owned(),
        ),
        (
            json!(9),
            "pool.log line 3 lies outside the passage".to_owned(),
        ),
        (
            json!(14),
            format!("{h1} is called \"ruled out\", but {c1} confirms it."),
        ),
        (
            json!(17),
            format!(
                "{v1} is a self-review in the same session. The same passage mentions \"independent\"."
            ),
        ),
    ];
    assert_eq!(by_line.len(), expected.len(), "{value}");
    for ((line, problem), (want_line, want)) in by_line.iter().zip(&expected) {
        assert_eq!(line, want_line, "{value}");
        assert!(
            problem.contains(want.as_str()),
            "{problem:?} lacks {want:?}"
        );
    }
    // "Final." on an open case is said once the answer's own problem is
    // fixed: one problem per line.
    assert!(by_line[0].1.contains("not validated"), "{value}");
    assert!(
        problems[0]["fix"].as_str().unwrap().contains("Draft."),
        "{value}"
    );

    // An answer the report leaves out is a problem of the whole report.
    std::fs::write(
        cwd.join("uncited.md"),
        format!("# Pool\n\n**Draft.** Case `{case}`.\n"),
    )
    .unwrap();
    let (code, value) = check_json(cwd, "uncited.md", &[]);
    assert_eq!(code, 5, "{value}");
    let problems = &value["error"]["actual"]["problems"];
    assert_eq!(problems.as_array().unwrap().len(), 1, "{value}");
    assert_eq!(problems[0]["line"], Value::Null, "{value}");
    assert_eq!(
        problems[0]["problem"],
        format!("{c1}, a current conclusion of {case}, is not cited."),
        "{value}"
    );
    assert_eq!(
        problems[0]["argv"].as_array().unwrap().last().unwrap(),
        &json!(c1)
    );

    // A record raised to restricted is withheld from the internal
    // audience, and shown to the restricted one.
    let command = json!({
        "schema_version": "inv.command.v1", "command_id": "raise-o2", "case_id": case,
        "actor": ACTOR, "preconditions": [], "operations": [{"op": "classification.raise",
            "payload": {"subject_ref": {"id": o2, "revision": 1}, "level": "restricted",
                "reason": "The pool log names a customer"}}]
    });
    let (code, stdout, stderr) = run(
        cwd,
        &["--workspace", "casework", "record", "--input", "-"],
        Some(&command.to_string()),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let (code, stdout, stderr) = check(cwd, "draft.md", &[]);
    assert_eq!(code, 5, "{stdout}\n{stderr}");
    assert!(
        stderr.contains(&format!(
            "line 5   {o2} is withheld from the internal audience."
        )),
        "{stderr}"
    );
    let (code, stdout, stderr) = check(cwd, "draft.md", &["--audience", "restricted"]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
}

/// A state word binds to the explanation of its own sentence (bn-384u): a
/// paragraph that confirms one explanation and, in another sentence, says a
/// rival is ruled out passes in either order; a sentence that misstates its
/// own explanation is still refused.
#[test]
fn a_state_word_binds_to_the_explanation_of_its_sentence() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pool_case(cwd);
    let [case, o1, h1, h2, c1] = ["case", "o1", "h1", "h2", "c1"].map(|label| ids[label].clone());
    let report = |name: &str, paragraph: &str| {
        let draft = format!(
            "# What held the connection\n\
             \n\
             **Draft.** Case `{case}`. Answer `{c1}`, with the caveat: one log of one night.\n\
             \n\
             `pool.log` line 1 (`{o1}`):\n\
             ```text\n\
             12:00:01 pool: checkout conn-7 for job 41\n\
             ```\n\
             \n\
             {paragraph}\n"
        );
        std::fs::write(cwd.join(name), draft).unwrap();
        check_json(cwd, name, &[])
    };
    // Two sentences, two explanations, either order.
    for (name, paragraph) in [
        (
            "confirmed-first.md",
            format!("The answer confirms `{h1}`. `{h2}` was ruled out."),
        ),
        (
            "ruled-out-first.md",
            format!("`{h2}` was ruled out. The answer confirms `{h1}`."),
        ),
        (
            "one-sentence.md",
            format!("`{h1}` is confirmed, but `{h2}` is ruled out."),
        ),
        (
            "swapped-one-sentence.md",
            format!("`{h2}` is ruled out, but `{h1}` is confirmed."),
        ),
        // A sentence that refers back to its explanation is its words.
        (
            "pronoun.md",
            format!("`{h2}` is the rival. It is ruled out. `{h1}` is confirmed."),
        ),
        (
            "pronoun-negated.md",
            format!("`{h2}` is ruled out. `{h1}` is confirmed. It was not ruled out."),
        ),
        (
            "pronoun-after-two.md",
            format!("`{h1}` is confirmed, and `{h2}` is the rival. It is ruled out."),
        ),
    ] {
        let (code, value) = report(name, &paragraph);
        assert_eq!(code, 0, "{name}: {value}");
    }
    // Real misstatements are still refused, each at the explanation it
    // belongs to.
    let wrong = |name: &str, paragraph: String, problem: String| {
        let (code, value) = report(name, &paragraph);
        assert_eq!(code, 5, "{name}: {value}");
        let problems = value["error"]["actual"]["problems"].as_array().unwrap();
        assert_eq!(problems.len(), 1, "{name}: {value}");
        let said = problems[0]["problem"].as_str().unwrap();
        assert!(
            said.contains(&problem),
            "{name}: {said:?} lacks {problem:?}"
        );
    };
    wrong(
        "confirmed-called-ruled-out.md",
        format!("`{h1}` is ruled out. `{h2}` is ruled out."),
        format!("{h1} is called \"ruled out\", but {c1} confirms it."),
    );
    wrong(
        "rival-called-open.md",
        format!("`{h1}` is confirmed. `{h2}` is open."),
        format!("{h2} is called \"open\""),
    );
    wrong(
        "rival-called-confirmed.md",
        format!("`{h2}` is confirmed, and `{h1}` is confirmed."),
        format!("{h2} is called \"confirmed\""),
    );
    wrong(
        "rival-not-ruled-out.md",
        format!("`{h1}` is confirmed. `{h2}` is not ruled out."),
        format!("{h2} is named without its state"),
    );
    wrong(
        "confirmed-then-it-is-ruled-out.md",
        format!("`{h2}` is ruled out. `{h1}` is confirmed. It is ruled out."),
        format!("{h1} is called \"ruled out\", but {c1} confirms it."),
    );
    wrong(
        "pronoun-binds-to-the-last-of-two.md",
        format!("`{h2}` is ruled out, and `{h1}` is confirmed. It is ruled out."),
        format!("{h1} is called \"ruled out\", but {c1} confirms it."),
    );
    wrong(
        "rival-state-in-another-sentence.md",
        format!("`{h2}` is a rival. The pool was ruled out. `{h1}` is confirmed."),
        format!("{h2} is named without its state"),
    );
}

/// A rival the answer rules out keeps the case's words while an open
/// objection contests the ruling: "not ruled out" is refused, and the
/// refusal shows the form that names the objection beside the state, which
/// passes (bn-pfa8).
#[test]
fn a_contested_ruling_keeps_the_state_words_and_names_the_objection() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pool_case(cwd);
    let [case, o1, h1, h2, c1] = ["case", "o1", "h1", "h2", "c1"].map(|label| ids[label].clone());
    let objecting = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &c1,
            "--verdict",
            "objects",
            "--method",
            "Read the pool size",
            "--isolation",
            "fresh_context_unblinded",
        ],
    ));
    let objection = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            &c1,
            "One timeout does not rule out a small pool",
            "--scope",
            "The ruling on the pool size",
            "--severity",
            "material",
            "--would-settle",
            "A second reading of the record.",
            "--review",
            &objecting,
        ],
    ));
    let report = |rival: &str| {
        format!(
            "# What held the connection\n\
             \n\
             **Draft.** Case `{case}`. Answer `{c1}`, with the caveat: one log of one night.\n\
             \n\
             The job held conn-7 (`{o1}`). `{h1}` is confirmed.\n\
             \n\
             - {rival}\n"
        )
    };

    std::fs::write(
        cwd.join("weakened.md"),
        report(&format!(
            "`{h2}`, a pool too small, is weakened, not ruled out."
        )),
    )
    .unwrap();
    let (code, value) = check_json(cwd, "weakened.md", &[]);
    assert_eq!(code, 5, "{value}");
    let problems = value["error"]["actual"]["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 1, "{value}");
    assert_eq!(problems[0]["line"], 7, "{value}");
    assert_eq!(
        problems[0]["problem"],
        format!(
            "{h2} is named without its state; the case says {c1} rules it out, and {objection} contests it (open)."
        ),
        "{value}"
    );
    let fix = problems[0]["fix"].as_str().unwrap();
    let form = format!("`{h2}` is ruled out by `{c1}`; `{objection}` contests this (open)");
    assert!(fix.contains(&format!("\"{form}\"")), "{fix}");
    assert!(fix.contains("change the case first"), "{fix}");
    assert_eq!(
        problems[0]["argv"].as_array().unwrap().last().unwrap(),
        &json!(c1),
        "{value}"
    );

    std::fs::write(cwd.join("contested.md"), report(&format!("{form}."))).unwrap();
    let (code, stdout, stderr) = check(cwd, "contested.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(
        stdout.contains(&format!("{h2} \"ruled out\" ({c1} rules it out)")),
        "{stdout}"
    );
}

/// Every line citation has a quote the check verified (bn-34jv): quoted
/// words in its sentence are checked like a fenced quote, with "…" for a
/// cut; a citation with no quote is refused unless a verified quote shows
/// its lines elsewhere; a plain-text fence with no citation line above it is
/// refused, and its fix names the citation; a shell block is not read.
#[test]
fn every_line_citation_has_a_quote_the_check_verified() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pool_case(cwd);
    let [case, o1, o2, h1, h2, c1, v1] =
        ["case", "o1", "o2", "h1", "h2", "c1", "v1"].map(|label| ids[label].clone());
    let report = |body: &str| {
        format!(
            "# What held the connection\n\
             \n\
             **Draft.** Case `{case}`. Answer `{c1}`, with the caveat: one log of one night.\n\
             \n\
             {body}\n\
             \n\
             - `{h1}` is confirmed.\n\
             - `{h2}`, a pool too small, is ruled out.\n\
             \n\
             The self-review `{v1}` read the log again.\n"
        )
    };

    let good = report(&format!(
        "The job took the connection: `pool.log` line 1 (`{o1}`) says \"checkout conn-7 for job 41\". \
         The pool then gave up (pool.log line 2: \u{201c}wait timeout, \u{2026} free connections\u{201d}).\n\
         \n\
         The checkout (`pool.log` line 1) came first, and the timeout followed (`{o2}`).\n\
         \n\
         ```sh\n\
         investigation source read pool.log --lines 1-2\n\
         ```"
    ));
    std::fs::write(cwd.join("good.md"), &good).unwrap();
    let (code, value) = check_json(cwd, "good.md", &[]);
    assert_eq!(code, 0, "{value}");
    assert_eq!(value["quotes"]["checked"], 2, "{value}");
    assert_eq!(value["quotes"]["match"], 2, "{value}");
    assert_eq!(
        value["quotes"]["lines"][1],
        format!("line 5  pool.log line 2, in the text ({o2} records line 2)"),
        "a quote that names no observation is read in one that recorded its lines: {value}"
    );

    let bad = report(&format!(
        "`pool.log` line 1 (`{o1}`) says \"checkout conn-9 for job 41\".\n\
         \n\
         The pool timed out (`pool.log` line 2).\n\
         \n\
         In the log:\n\
         \n\
         ```text\n\
         12:00:31 pool: wait timeout, 0 free connections\n\
         ```\n\
         \n\
         It was released at the end (`{o1}`; pool.log line 3)."
    ));
    std::fs::write(cwd.join("bad.md"), &bad).unwrap();
    let (code, value) = check_json(cwd, "bad.md", &[]);
    assert_eq!(code, 5, "{value}");
    let problems = value["error"]["actual"]["problems"].as_array().unwrap();
    let said: Vec<(u64, &str, &str)> = problems
        .iter()
        .map(|problem| {
            (
                problem["line"].as_u64().unwrap(),
                problem["problem"].as_str().unwrap(),
                problem["fix"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(said.len(), 4, "{value}");
    assert_eq!(said[0].0, 5);
    assert_eq!(
        said[0].1,
        "the quoted words are not in pool.log line 1: \"checkout conn-9 for job 41\" is not there, in this order."
    );
    assert!(said[0].2.contains("mark a cut with \"…\""), "{}", said[0].2);
    assert_eq!(said[1].0, 7);
    assert_eq!(
        said[1].1,
        "pool.log line 2 is cited with no quote, so the check cannot verify it."
    );
    assert!(
        said[1].2.contains("no blank line")
            && said[1].2.contains(&format!("cite `{o2}`"))
            && !said[1].2.contains("alone"),
        "{}",
        said[1].2
    );
    assert_eq!(said[2].0, 11);
    assert_eq!(
        said[2].1,
        "a ```text block with no citation line right above it, so the check cannot tell what it quotes."
    );
    assert_eq!(
        said[2].2,
        format!("Put its citation line right above it: `pool.log` line 2 (`{o2}`):")
    );
    assert_eq!(said[3].0, 15);
    assert_eq!(
        said[3].1,
        "pool.log line 3 is cited with no quote, so the check cannot verify it."
    );
    // The third line has no recorded passage. Merely adding a quote
    // or reusing the cited line-one observation would fail again.
    assert!(
        said[3].2.contains("observation add CLAIM --source src-"),
        "{value}"
    );
    assert!(said[3].2.ends_with("--lines 3-3"), "{value}");
    assert!(problems[3]["argv"].is_null());

    let wrong_kind = report(&format!(
        "`pool.log` line 2 (`{c1}`):\n```text\n12:00:31 pool: wait timeout, 0 free connections\n```"
    ));
    std::fs::write(cwd.join("wrong-kind.md"), wrong_kind).unwrap();
    let (code, value) = check_json(cwd, "wrong-kind.md", &[]);
    assert_eq!(code, 5, "{value}");
    assert!(
        value["error"]["actual"]["problems"][0]["fix"]
            .as_str()
            .unwrap()
            .contains(&format!("replace `{c1}` with `{o2}`")),
        "{value}"
    );
}

/// A failed line citation is repairable without dropping the comparison.
/// A short filename is a hint only; even a unique match must be verified.
#[test]
fn repair_points_to_the_recorded_passage_without_accepting_the_wrong_citation() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pool_case(cwd);
    let [case, o1, o2, h1, h2, c1, v1] =
        ["case", "o1", "o2", "h1", "h2", "c1", "v1"].map(|label| ids[label].clone());
    let add = |title: &str, text: &str, classification: &str| {
        std::fs::write(cwd.join("follow.log"), text).unwrap();
        created(&json_as(
            cwd,
            ACTOR,
            &[
                "source",
                "add",
                "follow.log",
                "--title",
                title,
                "--classification",
                classification,
            ],
        ))
    };
    let quote = "After the fix: 0 of 30; before: 5 of 30.";
    let report = |obs: &str, file: &str| {
        std::fs::write(cwd.join("report.md"), format!(
            "# Connection\n\n**Draft.** Case `{case}`. Answer `{c1}`. One log of one night.\n\n\
             `{h1}` confirmed. `{h2}` ruled out. Self-review `{v1}`.\n\n\
             `pool.log` line 2 (`{obs}`):\n```text\n12:00:31 pool: wait timeout, 0 free connections\n```\n\n\
             `{file}` line 1:\n```text\n{quote}\n```\n"
        )).unwrap();
        check_json(cwd, "report.md", &[])
    };
    let hidden = add("Private run", "Unpublished.", "restricted");
    let (code, value) = report(&o2, "follow.log");
    assert_eq!(code, 5, "{value}");
    let problem = &value["error"]["actual"]["problems"][0];
    assert!(!problem.to_string().contains("Private run"));
    assert!(!problem.to_string().contains(&hidden));

    let follow = add("Repeat run", quote, "internal");
    let obs = created(&json_as(
        cwd,
        ACTOR,
        &[
            "observation",
            "add",
            "Follow-up count",
            "--source",
            &follow,
            "--lines",
            "1",
        ],
    ));
    let (code, value) = report(&o1, "follow.log");
    assert_eq!(code, 5, "{value}");
    let problems = value["error"]["actual"]["problems"].as_array().unwrap();
    assert_eq!(problems.len(), 2, "{value}");
    for (problem, id, lines, expected) in [
        (&problems[0], &o2, "2-2", "0 free connections"),
        (&problems[1], &obs, "1-1", quote),
    ] {
        assert!(problem["fix"].as_str().unwrap().contains(id), "{problem}");
        let argv = problem["argv"].as_array().unwrap();
        assert_eq!(argv.last().unwrap(), lines);
        let args: Vec<_> = argv
            .iter()
            .skip(1)
            .map(|arg| arg.as_str().unwrap())
            .collect();
        let (code, text, err) = run(cwd, &args, None);
        assert_eq!(code, 0, "{err}");
        assert!(text.contains(expected), "{text}");
    }
    let name = "Repeat run / follow.log";
    assert!(problems[1]["fix"].as_str().unwrap().contains(name));
    let (code, value) = report(&o2, name);
    assert_eq!(code, 0, "{value}");
    assert_eq!(value["quotes"]["match"], 2);

    // Two titles for the same path: do not choose one from its filename.
    add("Another run", "After the fix: 1 of 30.", "internal");
    let (code, value) = report(&o2, "follow.log");
    assert_eq!(code, 5, "{value}");
    let problem = &value["error"]["actual"]["problems"][0];
    assert!(
        problem["fix"].as_str().unwrap().contains("source list"),
        "{problem}"
    );
    assert!(!problem["fix"].as_str().unwrap().contains(name));

    // An exact name takes precedence even when only a titled source has
    // a recorded passage.
    let exact = add("follow.log", "After the fix: 2 of 30.", "internal");
    let (code, value) = report(&o2, "follow.log");
    assert_eq!(code, 5, "{value}");
    let problem = &value["error"]["actual"]["problems"][0];
    assert!(
        problem["fix"].as_str().unwrap().contains(&exact),
        "{problem}"
    );
}

/// A source name the case recorded, in quote marks before `line N`, is not a
/// line citation, so its quote would go unread: the check refuses it, with
/// the line and the backticked form (bn-ady8). A quoted name the case did
/// not record is prose.
#[test]
fn a_source_name_in_quote_marks_before_its_lines_is_refused() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pool_case(cwd);
    let [case, h1, h2, c1, v1] = ["case", "h1", "h2", "c1", "v1"].map(|label| ids[label].clone());
    let report = |body: &str| {
        format!(
            "# What held the connection\n\
             \n\
             **Draft.** Case `{case}`. Answer `{c1}`, with the caveat: one log of one night.\n\
             \n\
             ## Evidence\n\
             \n\
             {body}\n\
             \n\
             - `{h1}` is confirmed.\n\
             - `{h2}`, a pool too small, is ruled out.\n\
             \n\
             The self-review `{v1}` read the log again.\n"
        )
    };

    let other = report("Our \"notes.txt\" line 2: \"look at the pool\".");
    std::fs::write(cwd.join("other.md"), &other).unwrap();
    let (code, value) = check_json(cwd, "other.md", &[]);
    assert_eq!(code, 0, "a name the case did not record is prose: {value}");

    let quoted = report(
        "\"pool.log\" line 1: \"checkout conn-7 for job 41\"\n\
         \n\
         The pool then gave up, \u{201c}pool.log\u{201d} lines 2\u{2013}3.",
    );
    std::fs::write(cwd.join("quoted.md"), &quoted).unwrap();
    let (code, value) = check_json(cwd, "quoted.md", &[]);
    assert_eq!(code, 5, "{value}");
    let problems = value["error"]["actual"]["problems"].as_array().unwrap();
    let said: Vec<(u64, &str, &str)> = problems
        .iter()
        .map(|problem| {
            (
                problem["line"].as_u64().unwrap(),
                problem["problem"].as_str().unwrap(),
                problem["fix"].as_str().unwrap(),
            )
        })
        .collect();
    assert_eq!(said.len(), 2, "{value}");
    assert_eq!(said[0].0, 7);
    assert_eq!(
        said[0].1,
        "\"pool.log\" line 1 gives the source's name in quote marks, so the check does not read it as a line citation and cannot verify its quote."
    );
    assert_eq!(
        said[0].2,
        "Write the name in backticks, `pool.log` line 1, with its quote in a ```text block right under its line or in the quoted words of its sentence."
    );
    assert_eq!(said[1].0, 9);
    assert!(
        said[1].2.contains("`pool.log` lines 2\u{2013}3,"),
        "{}",
        said[1].2
    );
}

/// A rival or answer written without backticks is not a citation, and the
/// refusal says so, with the line and the backticked form (bn-3vso).
#[test]
fn an_id_written_without_backticks_is_named_in_the_fix() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pool_case(cwd);
    let [case, o1, h1, h2, c1] = ["case", "o1", "h1", "h2", "c1"].map(|label| ids[label].clone());
    let report = |answer: &str| {
        format!(
            "# What held the connection\n\
             \n\
             **Draft.** Case `{case}`. Answer {answer}, with the caveat: one log of one night.\n\
             \n\
             The job held conn-7 (`{o1}`). `{h1}` is confirmed.\n\
             \n\
             - {h2}, a pool too small, is ruled out.\n"
        )
    };
    let fixes_of = |name: &str, text: String| -> Vec<(String, String)> {
        std::fs::write(cwd.join(name), text).unwrap();
        let (code, value) = check_json(cwd, name, &[]);
        assert_eq!(code, 5, "{value}");
        value["error"]["actual"]["problems"]
            .as_array()
            .unwrap()
            .iter()
            .map(|problem| {
                (
                    problem["problem"].as_str().unwrap().to_owned(),
                    problem["fix"].as_str().unwrap().to_owned(),
                )
            })
            .collect()
    };
    let fixes = fixes_of("bare.md", report(&c1));
    assert_eq!(
        fixes,
        [(
            format!("{c1}, a current conclusion of {case}, is not cited."),
            format!(
                "Line 3 writes it without backticks: write it as `{c1}`, in backticks, so the check can find it."
            )
        )]
    );
    // Once the answer is cited, its rival is asked for.
    let fixes = fixes_of("bare-rival.md", report(&format!("`{c1}`")));
    assert!(
        fixes.iter().any(|(problem, fix)| problem.starts_with(&format!("{h2}, "))
            && *fix
                == format!(
                    "Name it with \"ruled out\". Line 7 writes it without backticks: write it as `{h2}`, in backticks, so the check can find it."
                )),
        "{fixes:?}"
    );
}

/// A file that is not there is invalid input, before any case is read.
#[test]
fn a_missing_file_is_invalid_input() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    pool_case(cwd);
    let (code, value) = check_json(cwd, "nothing.md", &[]);
    assert_eq!(code, 2, "{value}");
    assert_eq!(value["error"]["code"], "INVALID_INPUT", "{value}");
}

// ---------------------------------------------------------------- report draft (bn-2u2h)

/// `text` with each `~~~material` block of `report draft` taken out whole
/// (`keep` false), or with only its fence lines taken out (`keep` true).
fn material_blocks(text: &str, keep: bool) -> String {
    let mut out = Vec::new();
    let mut fence: Option<String> = None;
    for line in text.split('\n') {
        if let Some(close) = &fence {
            if line == close {
                fence = None;
            } else if keep {
                out.push(line);
            }
            continue;
        }
        let tildes = line.chars().take_while(|c| *c == '~').count();
        if tildes >= 3 && &line[tildes..] == "material" {
            fence = Some("~".repeat(tildes));
            continue;
        }
        out.push(line);
    }
    out.join("\n")
}

/// `report draft` as JSON: the draft text, its number of slots and its
/// status.
fn draft(cwd: &Path, extra: &[&str]) -> (String, u64, String) {
    let args = [
        &[
            "--workspace",
            "casework",
            "--format",
            "json",
            "report",
            "draft",
        ],
        extra,
    ]
    .concat();
    let (code, stdout, stderr) = run(cwd, &args, None);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let value: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(value["result"], "report_draft", "{value}");
    (
        value["draft"].as_str().unwrap().to_owned(),
        value["slots"].as_u64().unwrap(),
        value["status"].as_str().unwrap().to_owned(),
    )
}

/// Write the draft to `name` and check it: it is refused, at a line only
/// for its slots and material blocks, one problem per slot line and per
/// block (bn-313r). Then check it with the blocks' fences taken out and their
/// notes kept: the notes are correct material, so it is refused only for
/// its slots, with no warning.
fn refused_only_for_slots(cwd: &Path, name: &str, extra: &[&str]) -> String {
    let (text, slots, status) = draft(cwd, extra);
    assert!(slots >= 5, "{text}");
    assert_eq!(text.matches("<!-- write:").count() as u64, slots, "{text}");
    let blocks = text.matches("~~~material\n").count();
    assert!(blocks >= 2, "{text}");
    std::fs::write(cwd.join(name), &text).unwrap();
    let (code, value) = check_json(cwd, name, extra);
    assert_eq!(code, 5, "{value}");
    // Problems of the whole report (a rival not named) follow from the
    // notes being fenced; each problem at a line is a slot or a block.
    let problems: Vec<&Value> = value["error"]["actual"]["problems"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|problem| !problem["line"].is_null())
        .collect();
    assert_eq!(problems.len(), slots as usize + blocks, "{value}\n{text}");
    for problem in problems {
        let said = problem["problem"].as_str().unwrap();
        assert!(
            said == "a slot from report draft is still here."
                || said.starts_with("a block of material from report draft is still here (lines "),
            "an unedited draft is refused only for its slots and material: {problem}\n{text}"
        );
    }
    let unfenced = material_blocks(&text, true);
    let unfenced_name = format!("unfenced-{name}");
    std::fs::write(cwd.join(&unfenced_name), &unfenced).unwrap();
    let (code, value) = check_json(cwd, &unfenced_name, extra);
    assert_eq!(code, 5, "{value}");
    let problems = value["error"]["actual"]["problems"].as_array().unwrap();
    assert_eq!(problems.len() as u64, slots, "{value}\n{unfenced}");
    for problem in problems {
        assert_eq!(
            problem["problem"], "a slot from report draft is still here.",
            "the material is check-clean once unfenced: {problem}\n{unfenced}"
        );
    }
    assert!(
        value["error"]["actual"]["warnings"]
            .as_array()
            .unwrap()
            .is_empty(),
        "the draft says every caveat and names every objection: {value}"
    );
    status
}

/// An unedited draft of each fixture case is refused only for its slots:
/// pkg-cost (closed, a rival ruled out and one unaddressed), query-scope now
/// and at the snapshot when its objection was open, and the pool case
/// (open, a candidate answer, a self-review).
#[test]
fn an_unedited_draft_is_refused_only_for_its_slots() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    assert_eq!(refused_only_for_slots(cwd, "draft.md", &[]), "final");
    let text = std::fs::read_to_string(cwd.join("draft.md")).unwrap();
    let (concl, rev, case) = (&ids["concl-3a4"], &ids["rev-146"], &ids["case-2tz"]);
    for line in [
        format!("**Final.** Case `{case}`, closed "),
        format!(
            "Answer `{concl}`, validated by a review in a separate session (`{rev}`). Full case: `case/index.html`."
        ),
        "## Summary".to_owned(),
        "**What to do:** <!-- write:".to_owned(),
        format!(
            "- `{}` \"The test ran the old binary\": Ruled out: {concl} rules it out.",
            ids["hyp-7p6"]
        ),
        format!(
            "- `{}` \"More model calls cancelled the saving\": Open: {concl} does not address it.",
            ids["hyp-3f4"]
        ),
        format!(
            "`evidence/run-spread.txt` lines 4\u{2013}9 (`{}`):",
            ids["obs-ies"]
        ),
        "- From the review: depth-full-lines.txt is pooled".to_owned(),
        "Terms: <!-- write:".to_owned(),
    ] {
        assert!(text.contains(&line), "missing {line:?} in\n{text}");
    }
    assert!(!text.contains("## How the answer changed"), "{text}");

    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let (ids, at_objection) = query_scope_case(cwd);
    assert_eq!(refused_only_for_slots(cwd, "draft.md", &[]), "final");
    let text = std::fs::read_to_string(cwd.join("draft.md")).unwrap();
    let concl = &ids["concl-3ir"];
    for line in [
        "## How the answer changed".to_owned(),
        format!(
            "- `{concl}` version 1 (revisions 1\u{2013}2 of the record): \"Haiku misses records written in other words\". Changed: Count every miss."
        ),
        format!(
            "- `{}` \"The cited counts do not support the filtering claim\": resolved",
            ids["obj-ay6"]
        ),
        format!(
            "- `{}` \"Copying the example root sends Haiku astray\": Open: {concl} keeps it open. Why: The fix is untested.",
            ids["hyp-2pw"]
        ),
    ] {
        assert!(text.contains(&line), "missing {line:?} in\n{text}");
    }
    // The objecting review is not cited by the sample, so it has no sample ID.
    assert!(
        text.contains(", a review in a separate session: objects."),
        "{text}"
    );
    let snapshot = at_objection.to_string();
    assert_eq!(
        refused_only_for_slots(cwd, "early.md", &["--snapshot", &snapshot]),
        "draft"
    );
    let early = std::fs::read_to_string(cwd.join("early.md")).unwrap();
    assert!(
        early.contains(&format!(
            "Not final: `{concl}` has an open objection (`{}`); the case is ",
            ids["obj-ay6"]
        )),
        "{early}"
    );

    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let pool = pool_case(cwd);
    assert_eq!(refused_only_for_slots(cwd, "draft.md", &[]), "draft");
    let text = std::fs::read_to_string(cwd.join("draft.md")).unwrap();
    assert!(
        text.contains(&format!("(`{}`)", pool["o1"]))
            || text.contains(&format!("`{}`", pool["o1"])),
        "{text}"
    );
    assert!(
        !text.contains("separate session"),
        "a self-review is not called separate: {text}"
    );
}

#[test]
fn the_draft_shows_which_question_each_finding_addresses_without_guessing() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let pool = pool_case(cwd);
    let ids = batch(
        cwd,
        &format!(
            "q2: question add 'Did the pool time out?'\n\
             c2: conclusion add 'The pool timed out' --support {} --scope 'This log' --caveat 'Timeout seen on one node' --would-change 'An independent trace'\n",
            pool["o2"]
        ),
    );
    let (text, _, _) = draft(cwd, &[]);
    assert!(text.contains("one line per workload"), "{text}");
    assert!(text.contains("Linked question `q-"), "{text}");
    assert!(text.contains("What held the connection?"), "{text}");
    let missing = format!("No visible question link for `{}`", ids["c2"]);
    assert!(text.contains(&missing), "{text}");
    assert_eq!(
        text.matches("No visible question link").count(),
        1,
        "{text}"
    );
    assert!(text.contains(&format!("--evidence {}", ids["c2"])));
    json_as(
        cwd,
        ACTOR,
        &[
            "question",
            "resolve",
            &ids["q2"],
            "--answer",
            "Yes",
            "--evidence",
            &ids["c2"],
        ],
    );
    let (resolved, _, _) = draft(cwd, &[]);
    assert!(!resolved.contains(&missing), "{resolved}");
    assert!(
        resolved.contains(&format!(
            "Linked question `{}`: \"Did the pool time out?\"",
            ids["q2"]
        )),
        "{resolved}"
    );
    let (starter, _, _) = draft(cwd, &["--starter"]);
    assert!(starter.contains("Timeout seen on one node"), "{starter}");
    assert!(starter.contains("An independent trace"), "{starter}");
    let editable = material_blocks(&starter, false);
    assert!(editable.contains("### 2. "), "{editable}");
    assert!(!editable.contains("Timeout seen on one node"), "{editable}");
    assert!(!editable.contains("An independent trace"), "{editable}");
    let (public_starter, _, _) = draft(cwd, &["--starter", "--audience", "public"]);
    assert!(
        !public_starter.contains("An independent trace"),
        "{public_starter}"
    );
    let (public, _, _) = draft(cwd, &["--audience", "public"]);
    assert!(!public.contains(&ids["q2"]), "{public}");
    assert!(!public.contains("Did the pool time out?"), "{public}");
}

/// A draft printed in a directory whose one child is the workspace names
/// that workspace on stderr, so `report draft > report.md` holds only the
/// report; a report whose first line is that notice is refused at line 1,
/// and the refusal names the line and says stderr is not part of the
/// report (bn-1fmq).
#[test]
fn the_report_opens_with_its_title_and_the_workspace_notice_is_not_part_of_it() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    pkg_cost_case(cwd);
    let (code, stdout, stderr) = run(cwd, &["report", "draft"], None);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(stdout.starts_with("# "), "{stdout}");
    assert!(
        stderr.contains("Workspace: ./casework (found in the working directory)"),
        "{stderr}"
    );

    let notice = "Workspace: ./casework (found in the working directory)";
    std::fs::write(cwd.join("both.md"), format!("{notice}\n{stdout}")).unwrap();
    let (code, value) = check_json(cwd, "both.md", &[]);
    assert_eq!(code, 5, "{value}");
    let problems = value["error"]["actual"]["problems"].as_array().unwrap();
    let first = &problems[0];
    assert_eq!(first["line"], 1, "{value}");
    assert_eq!(
        first["problem"],
        format!("the report must open with its \"# \" title, but its first line is \"{notice}\"."),
        "{value}"
    );
    let fix = first["fix"].as_str().unwrap();
    assert!(fix.contains("is not part of the report"), "{fix}");
    assert!(fix.contains("without 2>&1"), "{fix}");

    std::fs::write(cwd.join("empty.md"), "\n\n").unwrap();
    let (code, value) = check_json(cwd, "empty.md", &[]);
    assert_eq!(code, 5, "{value}");
    assert!(
        value["error"]["actual"]["problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|problem| problem["problem"] == "the report is empty."),
        "{value}"
    );
}

/// The pkg-cost draft with each slot filled from the sample's prose passes
/// `report check`.
#[test]
fn the_pkg_cost_draft_filled_with_the_sample_prose_passes() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    let sample = std::fs::read_to_string(cwd.join("pkg-cost.md")).unwrap();
    let lines: Vec<&str> = sample.lines().collect();
    // One-based, inclusive line ranges of the sample.
    let take = |from: usize, to: usize| lines[from - 1..to].join("\n");
    let after = |line: usize, label: &str| lines[line - 1].split_once(label).unwrap().1.to_owned();
    let (text, slots, _) = draft(cwd, &[]);
    // The writer moves the quote that makes finding 1's point out of the
    // material as it is, trims the other to the lines it needs (as the
    // sample does), and deletes the material blocks.
    let citation = format!(
        "`evidence/run-spread.txt` lines 4\u{2013}9 (`{}`):",
        ids["obs-ies"]
    );
    let at = text.find(&citation).expect("the draft quotes obs-ies");
    let close = at + text[at..].find("\n```\n").unwrap() + 4;
    let moved = &text[at..close];
    assert_eq!(moved, take(24, 32), "the draft's quote is the sample's");
    let findings = [take(22, 22), moved.to_owned(), take(34, 52)].join("\n\n");
    let fills = [
        take(7, 14),
        after(16, "**What to do:** "),
        after(20, "### 1. "),
        findings,
        take(56, 56),
        take(60, 62),
        take(66, 67),
        after(70, "Terms: "),
    ];
    assert_eq!(slots as usize, fills.len(), "{text}");
    let mut filled = material_blocks(&text, false);
    for fill in &fills {
        let start = filled.find("<!-- write:").unwrap();
        let end = start + filled[start..].find("-->").unwrap() + 3;
        filled.replace_range(start..end, fill);
    }
    std::fs::write(cwd.join("report.md"), &filled).unwrap();
    let (code, stdout, stderr) = check(cwd, "report.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}\n{filled}");
    assert!(stdout.starts_with("report check: pass"), "{stdout}");
}

#[test]
fn the_starter_reuses_quotes_and_limits_through_check_and_submit() {
    let (temp, ids) = pkg_cost_case_without_clashes();
    let cwd = temp.path();
    write_sample(cwd, "pkg-cost.md", &ids);
    let sample = std::fs::read_to_string(cwd.join("pkg-cost.md")).unwrap();
    let lines: Vec<&str> = sample.lines().collect();
    let take = |from: usize, to: usize| lines[from - 1..to].join("\n");
    let after = |line: usize, label: &str| lines[line - 1].split_once(label).unwrap().1;
    let (original, _, status) = draft(cwd, &[]);
    let (text, slots, starter_status) = draft(cwd, &["--starter"]);
    assert_eq!(status, starter_status);
    assert!(
        text.contains("backticked hypothesis ID and its state"),
        "{text}"
    );
    assert_eq!(original.lines().nth(2), text.lines().nth(2));
    assert!(text.len() < original.len(), "{original}\n{text}");
    assert_eq!(text.matches("<!-- write:").count() as u64, slots);
    std::fs::write(cwd.join("starter.md"), &text).unwrap();
    let (code, result) = check_json(cwd, "starter.md", &[]);
    assert_eq!(code, 5, "{result}");
    assert!(
        result["error"]["actual"]["problems"]
            .as_array()
            .unwrap()
            .iter()
            .any(|problem| problem["problem"] == "a slot from report draft is still here."),
        "{result}"
    );

    let mut filled = material_blocks(&text, false);
    let (findings, rest) = filled.split_once("## What else we considered").unwrap();
    assert_eq!(quoted_in_order(findings), quoted_in_order(&original)[..4]);
    assert!(findings.contains(&take(24, 32)), "{findings}");
    assert!(
        rest.contains("- From the review: depth-full-lines.txt is pooled"),
        "{rest}"
    );
    assert!(
        rest.contains("- A repeat with several runs per family"),
        "{rest}"
    );

    let fills = [
        take(7, 14),
        after(16, "**What to do:** ").to_owned(),
        after(20, "### 1. ").to_owned(),
        take(22, 22),
        format!(
            "{}\n- More model calls cancelled the saving (`{}`). Open.",
            take(56, 56),
            ids["hyp-3f4"]
        ),
        String::new(),
        String::new(),
        after(70, "Terms: ").to_owned(),
    ];
    assert_eq!(slots as usize, fills.len(), "{text}");
    for fill in fills {
        let start = filled.find("<!-- write:").unwrap();
        let end = start + filled[start..].find("-->").unwrap() + 3;
        filled.replace_range(start..end, &fill);
    }
    std::fs::write(cwd.join("edited.md"), &filled).unwrap();
    let (code, result) = check_json(cwd, "edited.md", &[]);
    assert_eq!(code, 0, "{result}\n{filled}");
    assert!(
        !result["warnings"]
            .to_string()
            .contains("a caveat of the validating review"),
        "{result}"
    );
    let (code, stdout, stderr) = submit(cwd, "edited.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}\n{filled}");
}

/// query-scope.md written from its draft: each slot filled with the
/// sample's prose, which quotes fewer lines than the observations recorded,
/// and the material blocks deleted, passes `report check` (bn-313r). The
/// draft names the answer's explanations in its own words, not
/// "Confirmed:", and gives each version its record revisions.
#[test]
fn the_query_scope_draft_filled_with_the_sample_prose_passes() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let (ids, _) = query_scope_case(cwd);
    write_sample(cwd, "query-scope.md", &ids);
    let sample = std::fs::read_to_string(cwd.join("query-scope.md")).unwrap();
    let lines: Vec<&str> = sample.lines().collect();
    let take = |from: usize, to: usize| lines[from - 1..to].join("\n");
    let after = |line: usize, label: &str| lines[line - 1].split_once(label).unwrap().1.to_owned();
    let (text, slots, _) = draft(cwd, &[]);
    let concl = &ids["concl-3ir"];
    assert!(
        text.contains(&format!(
            "Answer `{concl}` names `{}`: \"Haiku filters with the question words\".",
            ids["hyp-2x1"]
        )),
        "{text}"
    );
    assert!(!text.contains("Confirmed:"), "{text}");
    assert!(!text.contains("Because"), "{text}");
    assert!(!text.contains("Rests on"), "{text}");
    assert!(
        text.contains(&format!(
            "- `{concl}` version 3 (revisions 5\u{2013}7 of the record): "
        )),
        "{text}"
    );
    let fills = [
        take(7, 13),
        after(15, "**What to do:** "),
        after(19, "### 1. "),
        take(21, 45),
        take(49, 50),
        take(54, 56),
        take(60, 64),
        take(68, 69),
        after(72, "Terms: "),
    ];
    assert_eq!(slots as usize, fills.len(), "{text}");
    let mut filled = material_blocks(&text, false);
    for fill in &fills {
        let start = filled.find("<!-- write:").unwrap();
        let end = start + filled[start..].find("-->").unwrap() + 3;
        filled.replace_range(start..end, fill);
    }
    std::fs::write(cwd.join("report.md"), &filled).unwrap();
    let (code, stdout, stderr) = check(cwd, "report.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}\n{filled}");
    assert!(stdout.starts_with("report check: pass"), "{stdout}");
}

/// The observations a draft quotes, in the order it offers them.
fn quoted_in_order(text: &str) -> Vec<String> {
    text.lines()
        .filter(|line| line.starts_with('`') && line.ends_with("`):"))
        .filter_map(|line| line.rsplit_once("(`"))
        .map(|(_, id)| id.trim_end_matches("`):").to_owned())
        .collect()
}

/// The draft offers first the quotes that decide (bn-1810): the evidence
/// of the assessments that support each named explanation, in the order
/// they cite it, then what rules out a rival, then the rest, shortest
/// first. On query-scope that is `obs-qu9`, the quote the sample keeps,
/// though two others are shorter. Its passage (lines 3–8) is over the
/// quote limit, so the draft offers the leading lines that fit, and a
/// quote moved out as it is passes the check.
#[test]
fn the_draft_offers_the_deciding_quotes_first() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let (ids, _) = query_scope_case(cwd);
    let (text, _, _) = draft(cwd, &[]);
    if let Some(path) = std::env::var_os("INVESTIGATION_DRAFT_OUT") {
        std::fs::write(path, &text).unwrap();
    }
    let quoted = quoted_in_order(&text);
    let expected: Vec<String> = ["obs-qu9", "obs-1v6", "obs-2ok", "obs-3aw"]
        .iter()
        .map(|sample| ids[sample].clone())
        .collect();
    assert_eq!(quoted, expected, "{text}");
    let citation = format!(
        "`evidence/failures-part8.txt` lines 3\u{2013}5 (`{}`):",
        ids["obs-qu9"]
    );
    let at = text
        .find(&citation)
        .expect("the draft quotes obs-qu9's leading lines");
    let block: Vec<&str> = text[at..].lines().take(6).collect();
    assert_eq!(block[1], "```text", "{text}");
    assert_eq!(block[5], "```", "{text}");
    // Moved out as it is, into a report that is otherwise the sample, it
    // passes the check.
    write_sample(cwd, "query-scope.md", &ids);
    let sample = std::fs::read_to_string(cwd.join("query-scope.md")).unwrap();
    let moved = sample.replacen(
        "One session shows the pattern:\n",
        &format!("One session shows the pattern:\n\n{}\n", block.join("\n")),
        1,
    );
    assert_ne!(moved, sample);
    std::fs::write(cwd.join("moved.md"), &moved).unwrap();
    let (code, stdout, stderr) = check(cwd, "moved.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}\n{moved}");
}

/// `report submit FILE` in the case workspace with `extra` flags.
fn submit(cwd: &Path, file: &str, extra: &[&str]) -> (i32, String, String) {
    let excused = excused(cwd, file, extra);
    let extra: Vec<&str> = extra
        .iter()
        .copied()
        .chain(excused.iter().map(String::as_str))
        .collect();
    let args = [
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "report",
            "submit",
            file,
        ],
        &extra[..],
    ]
    .concat();
    run(cwd, &args, None)
}

/// `show ID --depth full` as JSON.
fn show(cwd: &Path, id: &str) -> Value {
    json_as(cwd, ACTOR, &["show", id, "--depth", "full"])
}

/// The record's freshness label as `show` reports it.
fn freshness(record: &Value) -> String {
    record["freshness"]["effective"]
        .as_str()
        .unwrap_or_else(|| panic!("no freshness in {record}"))
        .to_owned()
}

/// bn-2gmb: the pkg-cost sample is submitted on the closed case and read
/// back byte for byte, with what the check found; the case stays closed.
/// A second submit is a new revision of the same record.
#[test]
fn a_submitted_report_reads_back_and_a_second_submit_is_a_revision() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    let case = &ids["case-2tz"];
    let text = std::fs::read_to_string(cwd.join("pkg-cost.md")).unwrap();

    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(
        stdout.contains("report submit: recorded rpt-") && stdout.contains("revision 1."),
        "{stdout}"
    );
    assert!(
        stdout.contains("audience internal, pass with 4 warnings"),
        "{stdout}"
    );
    assert!(stdout.contains("Final, 13 records cited"), "{stdout}");
    assert!(
        stdout.contains(&format!(
            "Readback verified: {}, exact checked bytes.",
            investigation_core::report_ops::text_digest(&text)
        )),
        "{stdout}"
    );
    assert!(stdout.contains("report request-review rpt-"), "{stdout}");
    let report = stdout
        .split_whitespace()
        .find(|word| word.starts_with("rpt-"))
        .unwrap()
        .to_owned();

    let shown = show(cwd, &report);
    let body = &shown["record"]["body"];
    assert_eq!(body["text"], json!(text), "{shown}");
    assert_eq!(body["bytes"], json!(text.len()), "{shown}");
    assert_eq!(body["audience"], "internal", "{shown}");
    assert_eq!(body["stance"], "final", "{shown}");
    assert_eq!(body["verdict"], "pass_with_warnings", "{shown}");
    assert_eq!(body["status"], "submitted", "{shown}");
    assert_eq!(body["warnings"].as_array().unwrap().len(), 4, "{shown}");
    assert_eq!(body["cited_refs"].as_array().unwrap().len(), 13, "{shown}");
    assert!(
        body["digest"].as_str().unwrap().starts_with("sha256:"),
        "{shown}"
    );
    assert_eq!(freshness(&shown), "current", "{shown}");

    // Submitting did not reopen the case or make its answer need review.
    let closed = show(cwd, case);
    assert_eq!(closed["record"]["body"]["lifecycle"], "closed", "{closed}");
    let answer = show(cwd, &ids["concl-3a4"]);
    assert_eq!(freshness(&answer), "current", "{answer}");

    // The list read path shows it.
    let listed = json_as(cwd, ACTOR, &["report", "list"]);
    assert!(listed.to_string().contains(&report), "{listed}");

    assert!(!stdout.contains("reading guide"));
    std::fs::write(cwd.join("casework/local/reading-guide.enabled"), "").unwrap();
    // A new submit is a new revision of the same record.
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &["--reason", "Resubmitted unchanged"]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(
        stdout.contains(&format!("recorded {report} revision 2."))
            && stdout.contains("reading guide"),
        "{stdout}"
    );
    let shown = show(cwd, &report);
    assert_eq!(
        shown["record"]["body"]["change_reason"], "Resubmitted unchanged",
        "{shown}"
    );

    // Withheld from an audience that may not see it.
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--format",
            "json",
            "report",
            "list",
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &["--audience", "public"]);
    assert_eq!(
        code, 5,
        "a public report citing internal records is refused\n{stdout}\n{stderr}"
    );
}

#[test]
fn report_publish_reads_back_the_exact_revision_and_is_a_write_alias() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    // Check and readback must preserve the original line endings.
    let file = cwd.join("pkg-cost.md");
    let text = std::fs::read_to_string(&file)
        .unwrap()
        .replace('\n', "\r\n");
    std::fs::write(&file, &text).unwrap();

    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--read-only",
            "--format",
            "json",
            "report",
            "publish",
            "pkg-cost.md",
        ],
        None,
    );
    assert_ne!(code, 0, "{stdout}\n{stderr}");
    let refused: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(
        refused["error"]["actual"]["command"], "report submit",
        "{refused}"
    );
    assert!(
        refused["error"]["message"]
            .as_str()
            .unwrap()
            .contains("READ_ONLY_REFUSED")
    );
    assert!(
        !json_as(cwd, ACTOR, &["report", "list"])
            .to_string()
            .contains("rpt-")
    );

    let published = json_as(cwd, ACTOR, &["report", "publish", "pkg-cost.md"]);
    assert_eq!(published["result"], "report_submitted", "{published}");
    assert_eq!(published["report"]["revision"], 1, "{published}");
    assert_eq!(
        published["verification"]["status"], "verified",
        "{published}"
    );
    assert_eq!(
        published["current_report"], published["report"],
        "{published}"
    );
    assert_eq!(
        published["digest"],
        investigation_core::report_ops::text_digest(&text)
    );
    let id = published["report"]["id"].as_str().unwrap();
    let at = json_as(cwd, ACTOR, &["show", id, "--at", "1", "--depth", "full"]);
    let body = &at["record"]["body"];
    assert_eq!(body["text"].as_str().unwrap().as_bytes(), text.as_bytes());
    assert_eq!(published["digest"], body["digest"]);
    assert_eq!(published["bytes"], body["bytes"]);
    assert_eq!(show(cwd, id)["record"]["header"]["revision"], 1);
}

#[test]
fn report_publish_reports_question_link_issues_without_refusing_a_draft() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let pool = pool_case(cwd);
    let items = batch(
        cwd,
        &format!(
            "question: question add 'Did the pool time out?'\n\
             finding: conclusion add 'The pool timed out' --support {} --scope 'This log' --caveat 'Timeout seen on one node'\n",
            pool["o2"],
        ),
    );
    let question = &items["question"];
    let evidence = &pool["o2"];
    json_as(
        cwd,
        ACTOR,
        &[
            "question",
            "resolve",
            question,
            "--answer",
            "Yes",
            "--evidence",
            evidence,
        ],
    );
    let correction = json_as(
        cwd,
        ACTOR,
        &[
            "observation",
            "correct",
            evidence,
            "The pool logged a timeout",
            "--reason",
            "Specify what the log shows",
        ],
    );
    let finding = &items["finding"];
    let text = format!(
        "# What held the connection\n\n\
         **Draft.** Case `{case}`. Answers `{c1}` and `{finding}`.\n\n\
         The job held conn-7, and the log showed a timeout. One log of one night. \
         Timeout seen on one node.\n\n\
         - `{h1}` is confirmed.\n\
         - `{h2}`, a pool too small, is ruled out.\n",
        case = pool["case"],
        c1 = pool["c1"],
        h1 = pool["h1"],
        h2 = pool["h2"],
    );
    std::fs::write(cwd.join("draft.md"), text).unwrap();
    let mut args = vec!["report", "publish", "draft.md"];
    let reasons = excused(cwd, "draft.md", &["--actor", ACTOR]);
    args.extend(reasons.iter().map(String::as_str));
    let published = json_as(cwd, ACTOR, &args);
    assert_eq!(published["verification"]["status"], "verified");
    assert_eq!(published["stance"], "draft");
    let links = &published["question_links"];
    assert_eq!(
        links["findings_without_visible_question_links"],
        json!([{"id": finding, "revision": 1}]),
        "{links}"
    );
    let stale = &links["stale_evidence_links"][0];
    assert_eq!(stale["question_ref"]["id"], question.as_str(), "{stale}");
    assert_eq!(
        stale["cited_evidence_ref"],
        json!({"id": evidence, "revision": 1})
    );
    assert_eq!(
        stale["current_evidence_ref"]["revision"],
        correction["updated"][0]["revision"]
    );
    assert_eq!(stale["trigger"]["kind"], "material_revision");

    let raise = json!({
        "schema_version": "inv.command.v1",
        "command_id": "restrict-stale-question",
        "case_id": pool["case"],
        "actor": ACTOR,
        "preconditions": [],
        "operations": [{"op": "classification.raise", "payload": {
            "subject_ref": stale["question_ref"],
            "level": "restricted",
            "reason": "Contains a private resolution"
        }}]
    });
    let (code, stdout, stderr) = run(
        cwd,
        &["--workspace", "casework", "record", "--input", "-"],
        Some(&raise.to_string()),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let mut args = vec!["report", "publish", "draft.md"];
    let reasons = excused(cwd, "draft.md", &["--actor", ACTOR]);
    args.extend(reasons.iter().map(String::as_str));
    let republished = json_as(cwd, ACTOR, &args);
    assert_eq!(republished["report"]["revision"], 2, "{republished}");
    assert_eq!(
        republished["question_links"]["stale_evidence_links"],
        json!([]),
        "{republished}"
    );
    assert!(
        !republished["question_links"]
            .to_string()
            .contains(question.as_str())
    );
}

/// A report the check refuses is not recorded, with the check's exit code.
#[test]
fn submit_refuses_exactly_when_the_check_refuses() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    let text = std::fs::read_to_string(cwd.join("pkg-cost.md")).unwrap();
    std::fs::write(
        cwd.join("bad.md"),
        text.replacen("**Final.**", "**Final.** See `obs-zzzzzz`.", 1),
    )
    .unwrap();
    let (check_code, check_out, _) = check(cwd, "bad.md", &[]);
    assert_eq!(check_code, 5, "{check_out}");
    let (code, stdout, stderr) = submit(cwd, "bad.md", &[]);
    assert_eq!(code, 5, "{stdout}\n{stderr}");
    let all = format!("{stdout}{stderr}");
    assert!(all.contains("nothing recorded"), "{all}");
    assert!(all.contains("obs-zzzzzz does not resolve"), "{all}");
    let listed = json_as(cwd, ACTOR, &["report", "list"]);
    assert!(!listed.to_string().contains("rpt-"), "{listed}");
}

/// Freshness rule 13: a later correction of a cited observation makes the
/// report need review, and so does a change to any conclusion or hypothesis;
/// a new record that changes neither does not.
#[test]
fn a_report_needs_review_when_a_cited_record_changes_and_not_for_unrelated_records() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let report = stdout
        .split_whitespace()
        .find(|word| word.starts_with("rpt-"))
        .unwrap()
        .to_owned();

    // An unrelated record: a note on the case.
    json_as(
        cwd,
        ACTOR,
        &[
            "note",
            "add",
            "Shared the report with the team.",
            "--on",
            &ids["case-2tz"],
        ],
    );
    let shown = show(cwd, &report);
    assert_eq!(freshness(&shown), "current", "{shown}");

    // A new hypothesis, which the report does not cite: the account of the
    // rivals no longer matches the case (rules version 13). The case is
    // closed, so it is reopened first (bn-3n76).
    json_as(
        cwd,
        ACTOR,
        &[
            "case",
            "reopen",
            "--reason",
            "A cold cache may explain the first trial",
        ],
    );
    let added = json_as(
        cwd,
        ACTOR,
        &["hypothesis", "add", "The cache was cold in the first trial"],
    );
    let hypothesis = added["created"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(|change| change["id"].as_str())
        .find(|id| id.starts_with("hyp-"))
        .unwrap()
        .to_owned();
    let shown = show(cwd, &report);
    assert_eq!(freshness(&shown), "needs_review", "{shown}");
    let reasons = shown["freshness"]["reasons"].to_string();
    assert!(
        reasons.contains("changed_after_report") && reasons.contains(&hypothesis),
        "{hypothesis}: {reasons}"
    );

    // A correction of a cited observation.
    let observation = &ids["obs-1uh"];
    json_as(
        cwd,
        ACTOR,
        &[
            "observation",
            "correct",
            observation,
            "Input per call fell by 8.6%, mixing phases",
            "--reason",
            "Name the size and the mixing",
        ],
    );
    let shown = show(cwd, &report);
    assert_eq!(freshness(&shown), "needs_review", "{shown}");
    let reasons = shown["freshness"]["reasons"].to_string();
    assert!(
        reasons.contains("material_revision") && reasons.contains(observation.as_str()),
        "the reason names the observation\n{reasons}"
    );
    let (updated, _, _) = draft(cwd, &[]);
    assert!(
        updated.contains(&format!("The submitted report {report} needs review")),
        "{updated}"
    );
    assert!(
        updated.contains("submit a new revision for the same audience"),
        "{updated}"
    );
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "report",
            "request-review",
            &report,
        ],
        None,
    );
    assert_eq!(
        code, 5,
        "a stale report is not sent to review\n{stdout}\n{stderr}"
    );
}

/// bn-3n76: on a closed case, `hypothesis add` silently opened a new
/// question, and the report, which does not name the new hypothesis,
/// passed. Now `hypothesis add` on a closed case is refused with the
/// reopen command; after `case reopen` (here in one batch with the add) the
/// hypothesis lands under a new question, and the check warns that the
/// answer does not address it until the report names it.
#[test]
fn a_closed_case_refuses_a_new_hypothesis_and_the_check_warns_on_one_outside_the_answer() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    let case = &ids["case-2tz"];

    // Refused on the closed case, with the route to reopen it.
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "hypothesis",
            "add",
            "The cache was cold in the first trial",
        ],
        None,
    );
    assert_eq!(code, 5, "{stdout}\n{stderr}");
    assert!(
        stderr.contains(&format!(
            "{case} is closed; a new hypothesis would open a question"
        )) && stderr.contains("case reopen --reason TEXT"),
        "{stderr}"
    );
    let (code, stdout, _) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "hypothesis",
            "add",
            "The cache was cold in the first trial",
        ],
        None,
    );
    assert_eq!(code, 5, "{stdout}");
    let refusal: Value = serde_json::from_str(&stdout).unwrap();
    assert_eq!(refusal["error"]["code"], "GATE_FAILED", "{refusal}");
    let argv: Vec<&str> = refusal["error"]["repair"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .map(|part| part.as_str().unwrap())
        .collect();
    assert!(
        argv.ends_with(&["--case", case, "case", "reopen", "--reason", "TEXT"]),
        "{argv:?}"
    );
    let questions = |cwd: &Path| {
        json_as(cwd, ACTOR, &["question", "list"])
            .to_string()
            .matches("\"q-")
            .count()
    };
    let before = questions(cwd);

    // A batch that reopens the case first adds it.
    let items = batch(
        cwd,
        "case reopen --reason 'A cold cache may explain the first trial'\n\
         cold: hypothesis add 'The cache was cold in the first trial'\n",
    );
    let cold = items["cold"].clone();
    assert!(questions(cwd) > before, "the add opened a new question");

    // The report, a Draft now that the case is open, does not name it:
    // a warning, not a refusal.
    write_sample(cwd, "pkg-cost.md", &ids);
    let text = std::fs::read_to_string(cwd.join("pkg-cost.md"))
        .unwrap()
        .replacen("**Final.**", "**Draft.**", 1);
    std::fs::write(cwd.join("pkg-cost.md"), &text).unwrap();
    let (code, value) = check_json(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{value}");
    assert_eq!(value["verdict"], "pass_with_warnings", "{value}");
    let warnings: Vec<&str> = value["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning["warning"].as_str().unwrap())
        .collect();
    assert_eq!(warnings.len(), 5, "{warnings:#?}");
    let outside: Vec<&&str> = warnings
        .iter()
        .filter(|warning| warning.starts_with(&format!("{cold} (")))
        .collect();
    assert_eq!(outside.len(), 1, "{warnings:#?}");
    assert!(
        outside[0]
            .contains("\"The cache was cold in the first trial\"), a live explanation under q-")
            && outside[0].contains("is not named. The answer does not address it:"),
        "{}",
        outside[0]
    );
    // The rival rule of the answered question is unchanged: the two named
    // rivals are still the only ones asked for.
    assert_eq!(value["rivals"]["count"], 2, "{value}");

    // Named, the warning goes.
    std::fs::write(
        cwd.join("pkg-cost.md"),
        text.replacen(
            "## Summary\n",
            &format!(
                "## Summary\n\nA later explanation, `{cold}`, is open: the answer does not address it.\n"
            ),
            1,
        ),
    )
    .unwrap();
    let (code, value) = check_json(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{value}");
    assert_eq!(value["warnings"].as_array().unwrap().len(), 4, "{value}");
}

/// A review of the report: request-review, an objection, a new submit that
/// answers it, and a supporting review that resolves it.
#[test]
fn a_report_is_reviewed_and_an_objection_is_answered_by_a_new_submit() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let report = stdout
        .split_whitespace()
        .find(|word| word.starts_with("rpt-"))
        .unwrap()
        .to_owned();
    let requested = json_as(cwd, ACTOR, &["report", "request-review", &report]);
    assert_eq!(
        requested["result"], "report_review_requested",
        "{requested}"
    );
    assert_eq!(
        show(cwd, &report)["record"]["body"]["status"],
        "review_ready"
    );

    let objection = created(&json_as(
        cwd,
        REVIEWER,
        &[
            "objection",
            "raise",
            &report,
            "Finding 1 says the test cannot tell without naming the interval",
            "--scope",
            "Finding 1",
            "--severity",
            "material",
            "--would-settle",
            "The interval named in finding 1",
        ],
    ));
    // A supporting review that does not answer the objection is refused.
    let review = |answers: bool| {
        let mut args = vec![
            "--workspace",
            "casework",
            "--actor",
            REVIEWER,
            "review",
            "submit",
            report.as_str(),
            "--verdict",
            "supports",
            "--method",
            "Read each sentence against the records it cites",
            "--isolation",
            "fresh_context_unblinded",
        ];
        if answers {
            args.extend(["--answers", objection.as_str()]);
        }
        run(cwd, &args, None)
    };
    let (code, stdout, stderr) = review(false);
    assert_ne!(code, 0, "{stdout}\n{stderr}");

    // The new submit answers it; the supporting review resolves it.
    let text = std::fs::read_to_string(cwd.join("pkg-cost.md")).unwrap();
    std::fs::write(
        cwd.join("pkg-cost.md"),
        format!("{text}\nThe interval is -39% to +70%.\n"),
    )
    .unwrap();
    let (code, stdout, stderr) = submit(
        cwd,
        "pkg-cost.md",
        &[
            "--reason",
            &format!("Answers {objection}: the interval is named"),
        ],
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(
        stdout.contains(&format!("open objection on {report}: {objection}")),
        "{stdout}"
    );
    let (code, stdout, stderr) = review(true);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let settled = show(cwd, &objection);
    assert_eq!(settled["record"]["body"]["status"], "resolved", "{settled}");
    let shown = show(cwd, &report);
    assert_eq!(freshness(&shown), "current", "{shown}");
}

/// `next` on a closed case with no current report gives the report step:
/// draft, check, submit, then the web export (bn-3jki). A submitted report
/// ends it.
#[test]
fn next_after_close_gives_the_report_step_until_a_report_is_submitted() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    let next = |cwd: &Path| {
        let (code, stdout, stderr) = run(cwd, &["--workspace", "casework", "next"], None);
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        stdout
    };
    let before = next(cwd);
    assert!(
        before.contains("Report: The case is closed and has no written report."),
        "{before}"
    );
    for words in [
        "report draft",
        "report check report.md",
        "report submit report.md",
        "export --kind web --audience internal",
    ] {
        assert!(before.contains(words), "missing {words:?} in\n{before}");
    }
    let value = json_as(cwd, ACTOR, &["next"]);
    let steps = value["report_step"]["steps"].as_array().unwrap();
    assert_eq!(
        steps
            .iter()
            .map(|step| step["step"].clone())
            .collect::<Vec<_>>(),
        vec![
            json!("draft"),
            json!("check"),
            json!("submit"),
            json!("export")
        ],
        "{value}"
    );

    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let after = next(cwd);
    assert!(!after.contains("Report:"), "{after}");
}

/// `export --kind web --audience A --out DIR` in the case workspace, as
/// JSON; asserts exit 0 and returns the receipt.
fn export_web(cwd: &Path, audience: &str, out: &str) -> Value {
    json_as(
        cwd,
        ACTOR,
        &[
            "export",
            "--kind",
            "web",
            "--audience",
            audience,
            "--out",
            out,
        ],
    )
}

/// Every file under `dir` by its relative path, with its bytes.
fn tree(dir: &Path) -> BTreeMap<String, Vec<u8>> {
    let mut files = BTreeMap::new();
    let mut pending = vec![dir.to_path_buf()];
    while let Some(next) = pending.pop() {
        for entry in std::fs::read_dir(&next).unwrap() {
            let path = entry.unwrap().path();
            if path.is_dir() {
                pending.push(path);
            } else {
                let name = path
                    .strip_prefix(dir)
                    .unwrap()
                    .to_string_lossy()
                    .into_owned();
                files.insert(name, std::fs::read(&path).unwrap());
            }
        }
    }
    files
}

/// Nothing in an HTML page loads or runs anything: no script, stylesheet
/// link, image, frame, object, form, font or `url(`, no plain-HTTP
/// address, and an https address only as the target of a link.
fn assert_inert(name: &str, html: &str) {
    let lower = html.to_ascii_lowercase();
    for term in [
        "<script",
        "<link",
        "<img",
        "<iframe",
        "<object",
        "<embed",
        "<form",
        "<audio",
        "<video",
        "<source",
        "src=",
        "srcset",
        "url(",
        "@import",
        "http://",
        "fetch(",
        "xmlhttprequest",
        "javascript:",
        " on",
    ] {
        let found = if term == " on" {
            // An event handler attribute: ` onclick=`, ` onload=`.
            lower.match_indices(" on").any(|(at, _)| {
                lower[at + 3..]
                    .split(|c: char| !c.is_ascii_alphabetic())
                    .next()
                    .is_some_and(|word| !word.is_empty())
                    && lower[at + 3..]
                        .trim_start_matches(|c: char| c.is_ascii_alphabetic())
                        .starts_with('=')
            })
        } else {
            lower.contains(term)
        };
        assert!(!found, "{name} holds {term:?}");
    }
    for (at, _) in lower.match_indices("https://") {
        assert!(
            lower[..at].ends_with("href=\""),
            "{name}: an https address outside a link at byte {at}"
        );
    }
}

/// Every `href` of a page names a file of the bundle (and, with a
/// fragment, an `id` in it), or an https address.
fn assert_links_resolve(name: &str, html: &str, files: &BTreeMap<String, Vec<u8>>) {
    let base = Path::new(name).parent().unwrap();
    for link in html.split("href=\"").skip(1) {
        let target = &link[..link.find('"').unwrap()];
        if target.starts_with("https://") {
            continue;
        }
        let (path, fragment) = target.split_once('#').unwrap_or((target, ""));
        let file = if path.is_empty() {
            name.to_owned()
        } else {
            let mut parts: Vec<&str> = base
                .to_str()
                .unwrap()
                .split('/')
                .filter(|part| !part.is_empty())
                .collect();
            for part in path.split('/') {
                if part == ".." {
                    parts.pop();
                } else {
                    parts.push(part);
                }
            }
            parts.join("/")
        };
        let held = files
            .get(&file)
            .unwrap_or_else(|| panic!("{name}: {target} names no file of the bundle"));
        if !fragment.is_empty() {
            let text = String::from_utf8_lossy(held);
            let id = target.rsplit_once('#').unwrap().1;
            assert!(
                text.contains(&format!("id=\"{id}\"")),
                "{name}: {target} names no id in {file}"
            );
        }
    }
}

/// `text` with the fixture's record IDs named by the sample IDs they stand
/// for, every other record ID of the case (`case`) numbered in order of
/// appearance, and every
/// SHA-256 digest elided, so a golden holds no generated value.
fn normalized(text: &str, ids: &BTreeMap<&str, String>, case: &BTreeSet<String>) -> String {
    let named: BTreeMap<&str, &str> = ids
        .iter()
        .map(|(sample, fixture)| (fixture.as_str(), *sample))
        .collect();
    let mut numbered: BTreeMap<String, String> = BTreeMap::new();
    let mut out = String::new();
    let mut word = String::new();
    let mut flush = |word: &mut String, out: &mut String| {
        let id_like = case.contains(word.as_str());
        if let Some(sample) = named.get(word.as_str()) {
            out.push_str(sample);
        } else if id_like {
            let prefix = word.split('-').next().unwrap().to_owned();
            let next = numbered.len() + 1;
            let shown = numbered
                .entry(word.clone())
                .or_insert_with(|| format!("{prefix}-n{next}"));
            out.push_str(shown);
        } else {
            out.push_str(word);
        }
        word.clear();
    };
    for c in text.chars() {
        if c.is_ascii_alphanumeric() || (c == '-' && !word.is_empty() && !word.ends_with('-')) {
            word.push(c);
        } else {
            flush(&mut word, &mut out);
            out.push(c);
        }
    }
    flush(&mut word, &mut out);
    let mut elided = String::new();
    let mut rest = out.as_str();
    while let Some(at) = rest.find("sha256:") {
        let (before, after) = rest.split_at(at + 7);
        elided.push_str(before);
        let hex = after.bytes().take_while(u8::is_ascii_hexdigit).count();
        elided.push_str(if hex == 64 { "<digest>" } else { "" });
        rest = &after[if hex == 64 { 64 } else { 0 }..];
    }
    elided.push_str(rest);
    elided
}

/// The golden at `fixtures/development/web-export/NAME`, rewritten when
/// `INVESTIGATION_BLESS_WEB` is set.
fn assert_golden(name: &str, actual: &str) {
    let path = repo().join("fixtures/development/web-export").join(name);
    if std::env::var_os("INVESTIGATION_BLESS_WEB").is_some() {
        std::fs::create_dir_all(path.parent().unwrap()).unwrap();
        std::fs::write(&path, actual).unwrap();
    }
    let expected = std::fs::read_to_string(&path).unwrap_or_else(|error| {
        panic!(
            "{}: {error}; bless with INVESTIGATION_BLESS_WEB=1",
            path.display()
        )
    });
    // The first differing line, so a failure under load is diagnosable from a log that kept
    // only the end of the output (bn-2nny).
    let first_difference = actual
        .lines()
        .zip(expected.lines())
        .enumerate()
        .find(|(_, (got, want))| got != want)
        .map(|(line, (got, want))| format!("line {}:\n  got:  {got}\n  want: {want}", line + 1))
        .unwrap_or_else(|| "one is a prefix of the other".to_owned());
    assert_eq!(
        actual, expected,
        "{name} changed; bless with INVESTIGATION_BLESS_WEB=1\nfirst difference at {first_difference}"
    );
}

/// bn-3jki: the web export of the pkg-cost case with its submitted report
/// opens with the report under its banner, links every cited ID to its
/// record, shows the sources as numbered lines, carries the generated
/// report byte for byte, loads nothing, and is the same bytes for the same
/// snapshot. The banner follows the report's review and freshness.
#[test]
fn the_web_export_shows_the_report_first_and_links_each_cited_record() {
    let (temp, ids) = pkg_cost_case_without_clashes();
    let cwd = temp.path();
    write_sample(cwd, "pkg-cost.md", &ids);
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let report = stdout
        .split_whitespace()
        .find(|word| word.starts_with("rpt-"))
        .unwrap()
        .to_owned();
    assert!(
        stdout.contains("export --kind web --audience internal"),
        "{stdout}"
    );

    let receipt = export_web(cwd, "internal", "web-1");
    assert_eq!(receipt["result"], "exported", "{receipt}");
    let files = tree(&cwd.join("web-1"));
    let text = |name: &str| {
        String::from_utf8(
            files
                .get(name)
                .unwrap_or_else(|| panic!("no {name} in {:?}", files.keys()))
                .clone(),
        )
        .unwrap()
    };
    let index = text("index.html");
    let records = text("case/index.html");
    assert!(
        index.contains("Report checked at snapshot") && index.contains("(pass, 4 warnings)"),
        "{index}"
    );
    assert!(index.contains("Not reviewed."), "{index}");
    assert!(
        index.contains("<a href=\"#warnings\">The warnings</a>"),
        "{index}"
    );
    assert!(
        index.contains("Final report for internal, check passed with 4 warnings"),
        "{index}"
    );
    // Every record the report cites is a link to its section.
    let cited: Vec<String> = show(cwd, &report)["record"]["body"]["cited_refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|reference| reference["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(cited.len() > 5, "{cited:?}");
    for id in &cited {
        assert!(
            index.contains(&format!(
                "<a href=\"case/index.html#{id}\"><code>{id}</code></a>"
            )),
            "{id} is not a link in index.html"
        );
        assert!(
            records.contains(&format!("<section id=\"{id}\">")),
            "{id} has no section"
        );
    }
    // obs-ies links the lines it quotes in a source page with an anchor per
    // line.
    let link = "#L4\">evidence/run-spread.txt lines 4\u{2013}9</a>";
    let at = records.find(link).unwrap_or_else(|| panic!("no {link}"));
    let spread = records[..at]
        .rsplit("href=\"../")
        .next()
        .unwrap()
        .to_owned();
    assert!(spread.starts_with("sources/art-"), "{spread}");
    let page = text(&spread);
    assert!(page.contains("<span id=\"L4\">"), "{page}");
    assert!(
        page.contains("<h1>evidence/run-spread.txt (derivative)</h1>"),
        "{page}"
    );
    // The generated report is the case-report export's, byte for byte.
    json_as(
        cwd,
        ACTOR,
        &[
            "export",
            "--kind",
            "case-report",
            "--audience",
            "internal",
            "--out",
            "report-1",
        ],
    );
    assert_eq!(
        files["case-report.md"],
        std::fs::read(cwd.join("report-1/case-report.md")).unwrap()
    );
    for (name, bytes) in &files {
        if name.ends_with(".html") {
            let html = String::from_utf8(bytes.clone()).unwrap();
            assert_inert(name, &html);
            assert_links_resolve(name, &html, &files);
        }
    }
    // The same snapshot gives the same bytes.
    export_web(cwd, "internal", "web-2");
    assert_eq!(files, tree(&cwd.join("web-2")));
    // A public export is remapped: the internal report is not its report,
    // and its links still resolve.
    let public = export_web(cwd, "public", "web-public");
    assert_eq!(public["identifiers"], "remapped", "{public}");
    let shared = tree(&cwd.join("web-public"));
    for (name, bytes) in &shared {
        assert!(
            !String::from_utf8_lossy(bytes).contains(&report),
            "{name} names {report}"
        );
        if name.ends_with(".html") {
            let html = String::from_utf8(bytes.clone()).unwrap();
            assert_inert(name, &html);
            assert_links_resolve(name, &html, &shared);
        }
    }
    let first = String::from_utf8(shared["index.html"].clone()).unwrap();
    assert!(
        first.contains("This export holds no written report for the <code>public</code> audience."),
        "{first}"
    );
    let mut ids = ids;
    ids.insert("rpt-report", report.clone());
    // The case's record IDs: each has a section on the page of records.
    let case_ids: BTreeSet<String> = records
        .split("<section id=\"")
        .skip(1)
        .map(|rest| rest[..rest.find('"').unwrap()].to_owned())
        .collect();
    assert_golden("pkg-cost-index.html", &normalized(&index, &ids, &case_ids));
    assert_golden(
        "pkg-cost-run-spread.html",
        &normalized(&page, &ids, &case_ids),
    );

    // A review shows in the banner; a new hypothesis makes it need review.
    let review = json_as(
        cwd,
        REVIEWER,
        &[
            "review",
            "submit",
            &report,
            "--verdict",
            "supports",
            "--method",
            "Read each sentence against the records it cites",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    let rev = created(&review);
    export_web(cwd, "internal", "web-3");
    let index = std::fs::read_to_string(cwd.join("web-3/index.html")).unwrap();
    assert!(
        index.contains(&format!(
            "Reviewed: <a href=\"case/index.html#{rev}\"><code>{rev}</code></a> supports it."
        )),
        "{index}"
    );
    // The case is closed: reopened first (bn-3n76).
    batch(
        cwd,
        "case reopen --reason 'Family size may matter'\nhypothesis add 'The families differ in size'\n",
    );
    export_web(cwd, "internal", "web-4");
    let index = std::fs::read_to_string(cwd.join("web-4/index.html")).unwrap();
    assert!(index.contains("Needs review:"), "{index}");
}

/// bn-3jki, ADR 0035 item 9: a report that cites a record withheld from
/// the audience is not shown, and the withheld record appears nowhere; the
/// publisher's receipt names the report as withheld for that reason.
#[test]
fn a_web_export_leaves_out_a_report_that_cites_a_withheld_record() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pkg_cost_case(cwd);
    write_sample(cwd, "pkg-cost.md", &ids);
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let report = stdout
        .split_whitespace()
        .find(|word| word.starts_with("rpt-"))
        .unwrap()
        .to_owned();
    let observation = &ids["obs-3m2"];
    let current = show(cwd, observation)["record"]["header"]["revision"].clone();
    let command = json!({
        "schema_version": "inv.command.v1",
        "command_id": "raise-obs-3m2",
        "case_id": ids["case-2tz"],
        "actor": ACTOR,
        "preconditions": [],
        "operations": [{"op": "classification.raise", "payload": {
            "subject_ref": {"id": observation, "revision": current},
            "level": "restricted",
            "reason": "Names a private binary"
        }}]
    });
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--format",
            "json",
            "record",
            "--input",
            "-",
        ],
        Some(&command.to_string()),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");

    let receipt = export_web(cwd, "internal", "web-internal");
    let withheld = receipt["publisher_receipt"]["exclusions"]
        .as_array()
        .unwrap_or_else(|| panic!("no exclusions in {receipt:#}"));
    assert!(
        withheld
            .iter()
            .any(|exclusion| exclusion["id"] == json!(report)
                && exclusion["reason"] == "cites_withheld"),
        "{receipt:#}"
    );
    let files = tree(&cwd.join("web-internal"));
    let index = String::from_utf8(files["index.html"].clone()).unwrap();
    assert!(
        index.contains(
            "This export holds no written report for the <code>internal</code> audience."
        ),
        "{index}"
    );
    for (name, bytes) in &files {
        let text = String::from_utf8_lossy(bytes);
        assert!(
            !text.contains(observation.as_str()),
            "{name} names {observation}"
        );
        assert!(!text.contains(report.as_str()), "{name} names {report}");
        if name.ends_with(".html") {
            assert_inert(name, &text);
        }
    }
    let manifest: Value = serde_json::from_slice(&files["export-manifest.json"]).unwrap();
    assert_eq!(manifest["completeness"], "incomplete", "{manifest:#}");
}

/// bn-1s06: closers wrote the right answer but opened it with its review
/// status ("Leading answer, not yet validated"), which the status line
/// already gives. Review-status words in the Summary or Answer section warn,
/// naming the line and showing the sentence; the report still passes. The
/// same words under Findings or Limits, and hedges such as "likely" in the
/// answer, do not warn.
#[test]
fn review_status_words_in_the_answer_warn_and_point_to_limits() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let ids = pool_case(cwd);
    let [case, o1, o2, h1, h2, c1, v1] =
        ["case", "o1", "o2", "h1", "h2", "c1", "v1"].map(|label| ids[label].clone());
    let report = |answer_heading: &str, answer: &str| {
        format!(
            "# What held the connection\n\
             \n\
             **Draft.** Case `{case}`. Answer `{c1}`, not yet validated.\n\
             \n\
             ## {answer_heading}\n\
             \n\
             {answer}\n\
             \n\
             ## Findings\n\
             \n\
             The job held conn-7 (`{o1}`), and the pool then timed out (`{o2}`). This reading is provisional.\n\
             \n\
             - `{h1}` is confirmed.\n\
             - `{h2}`, a pool too small, is ruled out.\n\
             \n\
             The self-review `{v1}` read the log again.\n\
             \n\
             ## Limits\n\
             \n\
             One log of one night; the answer is provisional beyond it.\n"
        )
    };
    let status_warnings = |value: &Value| -> Vec<Value> {
        value["warnings"]
            .as_array()
            .unwrap()
            .iter()
            .filter(|warning| {
                warning["warning"]
                    .as_str()
                    .unwrap()
                    .contains("The status line gives the review status")
            })
            .cloned()
            .collect()
    };

    // A firm answer, with "likely" in it: no warning.
    std::fs::write(
        cwd.join("firm.md"),
        report(
            "Summary",
            &format!("The job most likely held conn-7 through its wait (`{c1}`)."),
        ),
    )
    .unwrap();
    let (code, value) = check_json(cwd, "firm.md", &[]);
    assert_eq!(code, 0, "{value}");
    assert_eq!(value["verdict"], "pass", "{value}");

    // The status in the Summary: one warning per sentence, at its line.
    std::fs::write(
        cwd.join("hedged.md"),
        report(
            "Summary",
            &format!(
                "Leading answer, not yet validated: the job held conn-7 through its wait (`{c1}`). The pool size is ruled out. The cause is provisional, pending review."
            ),
        ),
    )
    .unwrap();
    let (code, value) = check_json(cwd, "hedged.md", &[]);
    assert_eq!(code, 0, "a warning never refuses: {value}");
    assert_eq!(value["verdict"], "pass_with_warnings", "{value}");
    let found = status_warnings(&value);
    assert_eq!(found.len(), 2, "{value}");
    assert_eq!(found[0]["line"], 7, "{value}");
    assert_eq!(
        found[0]["warning"],
        format!(
            "the Summary says \"leading answer\" and \"not yet validated\": \"Leading answer, not yet validated: the job held conn-7 through its wait (`{c1}`).\" The status line gives the review status. State the answer the evidence supports; put limits and caveats under Limits."
        ),
        "{value}"
    );
    assert_eq!(
        found[1]["warning"],
        "the Summary says \"provisional\" and \"pending review\": \"The cause is provisional, pending review.\" The status line gives the review status. State the answer the evidence supports; put limits and caveats under Limits.",
        "{value}"
    );
    // The text output shows it under warnings.
    let (code, stdout, stderr) = check(cwd, "hedged.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(stdout.contains("line 7"), "{stdout}");

    // An "Answer" heading is read the same way.
    std::fs::write(
        cwd.join("answer.md"),
        report(
            "Answer",
            &format!("- Provisionally, the job held conn-7 (`{c1}`)."),
        ),
    )
    .unwrap();
    let (code, value) = check_json(cwd, "answer.md", &[]);
    assert_eq!(code, 0, "{value}");
    let found = status_warnings(&value);
    assert_eq!(found.len(), 1, "{value}");
    assert!(
        found[0]["warning"]
            .as_str()
            .unwrap()
            .starts_with("the Answer says \"provisionally\": \"Provisionally, the job held"),
        "{value}"
    );
}

// ---- the live viewer's Report screen (bn-25cg) -----------------------------

/// `investigation web` on the case workspace, stopped when dropped.
struct Viewer {
    child: std::process::Child,
    port: u16,
    cookie: String,
}

impl Viewer {
    fn start(cwd: &Path) -> Self {
        let (mut viewer, token) = Self::spawn(cwd);
        let (status, head, _) = viewer.fetch(&format!("/?token={token}"));
        assert_eq!(status, 303, "{head}");
        viewer.cookie = head
            .lines()
            .find_map(|line| {
                line.to_ascii_lowercase()
                    .starts_with("set-cookie:")
                    .then(|| line.split_once(':').unwrap().1.trim().to_owned())
            })
            .unwrap()
            .split(';')
            .next()
            .unwrap()
            .to_owned();
        viewer
    }

    /// The server, with its one-time token still unspent.
    fn spawn(cwd: &Path) -> (Self, String) {
        use std::io::BufRead as _;
        let mut child = Command::new(env!("CARGO_BIN_EXE_investigation"))
            .env_remove("AGENT")
            .env_remove("INVESTIGATION_SESSION")
            .arg("--workspace")
            .arg(cwd.join("casework"))
            .args(["web", "--no-open", "--format", "json"])
            .stdout(Stdio::piped())
            .stderr(Stdio::inherit())
            .spawn()
            .unwrap();
        let mut line = String::new();
        std::io::BufReader::new(child.stdout.take().unwrap())
            .read_line(&mut line)
            .unwrap();
        let start: Value = serde_json::from_str(&line).unwrap();
        let token = start["url"]
            .as_str()
            .unwrap()
            .split_once("token=")
            .unwrap()
            .1
            .to_owned();
        let port = u16::try_from(start["port"].as_u64().unwrap()).unwrap();
        (
            Self {
                child,
                port,
                cookie: String::new(),
            },
            token,
        )
    }

    /// One GET: the status, the head and the body bytes.
    fn fetch(&self, path: &str) -> (u16, String, Vec<u8>) {
        use std::io::{Read as _, Write as _};
        let mut stream = std::net::TcpStream::connect(("127.0.0.1", self.port)).unwrap();
        let cookie = if self.cookie.is_empty() {
            String::new()
        } else {
            format!("Cookie: {}\r\n", self.cookie)
        };
        write!(
            stream,
            "GET {path} HTTP/1.1\r\nHost: 127.0.0.1:{}\r\n{cookie}Connection: close\r\n\r\n",
            self.port
        )
        .unwrap();
        let mut bytes = Vec::new();
        stream.read_to_end(&mut bytes).unwrap();
        let end = bytes.windows(4).position(|w| w == b"\r\n\r\n").unwrap();
        let head = String::from_utf8_lossy(&bytes[..end]).into_owned();
        let status = head.split(' ').nth(1).unwrap().parse().unwrap();
        (status, head, bytes[end + 4..].to_vec())
    }

    /// The case's `view.json` report object, once `until` accepts it.
    fn report_until(&self, case: &str, until: impl Fn(&Value) -> bool) -> Value {
        for _ in 0..100 {
            let (status, _, body) = self.fetch(&format!("/case/{case}/view.json"));
            assert_eq!(status, 200);
            let view: Value = serde_json::from_slice(&body).unwrap();
            if until(&view["report"]) {
                return view["report"].clone();
            }
            std::thread::sleep(std::time::Duration::from_millis(200));
        }
        panic!("the report never reached the viewer");
    }
}

impl Drop for Viewer {
    fn drop(&mut self) {
        let _ = self.child.kill();
        let _ = self.child.wait();
    }
}

/// Before a submit the Report screen says there is none and what is lacking; the
/// submit reaches the open viewer without a reload; the screen then carries the
/// check line, the status, the cited records as links to their screens and the
/// exact submitted bytes at `report.md`.
#[test]
fn the_viewer_shows_the_submitted_report_and_says_so_when_there_is_none() {
    let (temp, ids) = pkg_cost_case_without_clashes();
    let cwd = temp.path();
    let case = ids["case-2tz"].clone();
    let viewer = Viewer::start(cwd);

    let none = viewer.report_until(&case, |report| report["present"] == false);
    assert_eq!(none["audience"], "internal", "{none}");
    assert!(none.get("html").is_none(), "{none}");
    let (status, _, _) = viewer.fetch(&format!("/case/{case}/report.md"));
    assert_eq!(status, 404);

    write_sample(cwd, "pkg-cost.md", &ids);
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let report_id = stdout
        .split_whitespace()
        .find(|word| word.starts_with("rpt-"))
        .unwrap()
        .to_owned();

    let report = viewer.report_until(&case, |report| report["present"] == true);
    assert_eq!(report["id"], report_id.as_str(), "{report}");
    assert_eq!(report["stance"], "final", "{report}");
    let check = report["check"].as_str().unwrap();
    assert!(
        check.starts_with("Report checked at snapshot ") && check.ends_with("(pass, 4 warnings)"),
        "{check}"
    );
    assert_eq!(report["warnings"].as_array().unwrap().len(), 4, "{report}");
    let html = report["html"].as_str().unwrap();
    let cited: Vec<String> = show(cwd, &report_id)["record"]["body"]["cited_refs"]
        .as_array()
        .unwrap()
        .iter()
        .map(|reference| reference["id"].as_str().unwrap().to_owned())
        .collect();
    assert!(cited.len() > 5, "{cited:?}");
    for id in &cited {
        assert!(
            html.contains(&format!("<a href=\"#{id}\""))
                && html.contains(&format!("<code>{id}</code></a>")),
            "{id} is not a link to its screen"
        );
    }
    // The exact submitted bytes.
    let (status, head, body) = viewer.fetch(&format!("/case/{case}/report.md"));
    assert_eq!(status, 200, "{head}");
    assert!(
        head.to_ascii_lowercase()
            .contains("content-type: text/markdown"),
        "{head}"
    );
    assert_eq!(body, std::fs::read(cwd.join("pkg-cost.md")).unwrap());
    // The page is the viewer's own: its script loads from itself only.
    let (_, _, app) = viewer.fetch("/app.js");
    assert!(String::from_utf8(app).unwrap().contains("report.md"));
}

/// Report text is untrusted: markup in it reaches the viewer as text.
#[test]
fn a_report_with_script_and_markup_renders_inert_in_the_viewer() {
    let (temp, ids) = pkg_cost_case_without_clashes();
    let cwd = temp.path();
    let case = ids["case-2tz"].clone();
    write_sample(cwd, "pkg-cost.md", &ids);
    let mut text = std::fs::read_to_string(cwd.join("pkg-cost.md")).unwrap();
    text.push_str(
        "\n<script>alert(1)</script>\n\n<img src=x onerror=alert(2)> [bad](javascript:alert(3))\n",
    );
    std::fs::write(cwd.join("pkg-cost.md"), &text).unwrap();
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let viewer = Viewer::start(cwd);
    let report = viewer.report_until(&case, |report| report["present"] == true);
    let html = report["html"].as_str().unwrap();
    assert!(
        html.contains("&lt;script&gt;alert(1)&lt;/script&gt;"),
        "{html}"
    );
    for live in ["<script", "<img", "javascript:", "onerror=alert(2)>"] {
        assert!(!html.contains(live), "{live} reached the page: {html}");
    }
    let (_, _, raw) = viewer.fetch(&format!("/case/{case}/report.md"));
    assert_eq!(raw, text.as_bytes());
}

use crate::support::browser;

/// Exercise the actual DOM. A correct view.json alone missed the non-advancing
/// clone loop that left every submitted report blank.
#[test]
fn a_browser_reads_a_report_once_follows_citations_and_receives_revisions() {
    use std::time::Duration;
    let Some(chrome) = browser::chromium() else {
        eprintln!("skipped: set INVESTIGATION_TEST_CHROME to run the browser tests");
        return;
    };
    let (temp, ids) = pkg_cost_case_without_clashes();
    let cwd = temp.path();
    write_sample(cwd, "pkg-cost.md", &ids);
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let (viewer, token) = Viewer::spawn(cwd);
    let mut page = browser::Browser::launch(&chrome, &cwd.join("profile"), 1024, 600);
    page.open(&format!("http://127.0.0.1:{}/?token={token}", viewer.port));
    let timeout = Duration::from_secs(20);
    assert!(page.wait(
        "document.querySelector('#report-text a[href^=\"#\"]')",
        timeout
    ));
    let check = r#"(async () => {
        const data = await (await fetch('view.json')).json();
        const expected = new DOMParser().parseFromString(data.report.html, 'text/html').body;
        const art = document.querySelector('#report-text');
        const title = expected.querySelector('h2');
        title.setAttribute('tabindex', '-1');
        if (title.textContent.trim() === data.meta.title.trim()) title.classList.add('sr');
        const original = art.cloneNode(true);
        original.querySelectorAll('.report-passage').forEach(panel => panel.remove());
        const anchors = [...expected.querySelectorAll('a[data-report-cite]')];
        original.querySelectorAll('button.report-cite').forEach((button, i) => {
            if (button.querySelector('code').textContent === anchors[i].querySelector('code').textContent) {
                button.replaceWith(anchors[i].cloneNode(true));
            }
        });
        return expected.querySelectorAll('p').length > 1 &&
            original.innerHTML === expected.innerHTML;
    })()"#;
    assert_eq!(page.eval(check), true);
    page.eval("document.querySelector('.jump-warnings').click()");
    assert!(page.wait("document.activeElement.id === 'report-warnings'", timeout));
    let direct = "document.querySelector('#report-text a[href^=\"#\"]')";
    let direct_position = page.eval(&format!(
        "(() => {{ const link = {direct}; link.scrollIntoView({{block:'center'}}); return scrollY; }})()"
    ));
    page.eval(&format!("{direct}.click()"));
    assert!(page.wait("document.querySelector('main .record')", timeout));
    page.eval("history.back()");
    assert!(page.wait("document.querySelector('#report-text')", timeout));
    assert_eq!(
        page.eval(&format!(
            "document.activeElement === {direct} && scrollY === {direct_position}"
        )),
        true
    );
    let (code, stdout, stderr) = submit(cwd, "pkg-cost.md", &["--reason", "Check live refresh"]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert!(page.wait(
        "document.querySelector('.banner-box')?.textContent.includes('revision 2')",
        timeout
    ));
    assert_eq!(page.eval(check), true);
}

#[test]
fn report_citation_context_pages_keep_whole_lines_at_the_byte_limit() {
    const LIMIT: usize = 32 * 1024;
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let exact = "τ".repeat((LIMIT - 2) / 2);
    let overlong = "x".repeat(LIMIT);
    let short = (2..=10)
        .map(|n| format!("Source line {n}\n"))
        .collect::<String>();
    let retained = format!("{overlong}\n{short}{overlong}\n{exact}!\r\n{exact}\r\nLast line");
    let mut observation = String::new();
    let mut ending = String::new();
    let ids = pkg_cost_with(cwd, || {
        let file = "context-page-boundaries.txt";
        std::fs::write(cwd.join(file), &retained).unwrap();
        let source = json_as(cwd, ACTOR, &["source", "add", file]);
        let source_id = source["items"][0]["source_id"].as_str().unwrap();
        let observations = batch(
            cwd,
            &format!(
                "lines: observation add 'Cited short lines' --source {source_id} --lines 9:10\n\
                 ending: observation add 'Last line' --source {source_id} --lines 14\n"
            ),
        );
        observation = observations["lines"].clone();
        ending = observations["ending"].clone();
    });
    let file = "pkg-cost.md";
    write_sample(cwd, file, &ids);
    let path = cwd.join(file);
    let sample = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        format!("{sample}\nContext (`{observation}`). Ending (`{ending}`).\n"),
    )
    .unwrap();
    let (code, stdout, stderr) = submit(cwd, file, &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");

    let viewer = Viewer::start(cwd);
    let case = &ids["case-2tz"];
    let report = viewer.report_until(case, |report| report["present"] == true);
    let report_id = report["id"].as_str().unwrap();
    let route = format!("/case/{case}/report-evidence/{report_id}@1/{observation}@1/context/0");
    let read = |query: &str| -> Value {
        let (status, _, body) = viewer.fetch(&format!("{route}{query}"));
        assert_eq!(status, 200, "{query}: {}", String::from_utf8_lossy(&body));
        serde_json::from_slice(&body).unwrap()
    };

    let around = read("");
    assert_eq!(around["lines"], json!({"start": 2, "end": 10}));
    assert_eq!(around["skipped"], json!({"start": 1, "end": 1}));
    assert_eq!(around["earlier"], Value::Null);
    assert_eq!(around["later"], 11);
    assert_eq!(
        around["numbered"],
        (2..=10)
            .map(|n| format!("  {n:>2} | Source line {n}"))
            .collect::<Vec<_>>()
            .join("\n")
    );

    let forward = read("?from=11");
    assert_eq!(forward["lines"], json!({"start": 13, "end": 13}));
    assert_eq!(forward["skipped"], json!({"start": 11, "end": 12}));
    assert_eq!(forward["numbered"], format!("  13 | {exact}\r"));
    assert_eq!(forward["earlier"], 13);
    assert_eq!(forward["later"], 14);
    let last = read("?from=14");
    assert_eq!(last["numbered"], "  14 | Last line");
    assert_eq!(last["earlier"], 14);
    assert_eq!(last["later"], Value::Null);
    let (status, _, body) = viewer.fetch(&format!(
        "/case/{case}/report-evidence/{report_id}@1/{ending}@1/context/0"
    ));
    assert_eq!(status, 200);
    // Line 13 fits on its own, but cannot take the space of the cited line.
    assert_eq!(serde_json::from_slice::<Value>(&body).unwrap(), last);
    let exact_backwards = read("?before=14");
    assert_eq!(exact_backwards["lines"], forward["lines"]);
    assert_eq!(exact_backwards["numbered"], forward["numbered"]);
    assert_eq!(exact_backwards["skipped"], Value::Null);
    let backward = read("?before=13");
    assert_eq!(backward["numbered"], around["numbered"]);
    assert_eq!(backward["skipped"], forward["skipped"]);
    assert_eq!(backward["later"], 11);

    let first = read("?before=2");
    assert_eq!(first["lines"], Value::Null);
    assert_eq!(first["numbered"], Value::Null);
    assert_eq!(first["skipped"], around["skipped"]);
    assert_eq!(first["earlier"], Value::Null);
    assert_eq!(first["later"], 2);
    assert_eq!(read("?from=1")["numbered"], around["numbered"]);
    for invalid in [
        "?before=1",
        "?from=15",
        "?from=0",
        "?from=99999999999999999999999",
    ] {
        assert_eq!(
            viewer.fetch(&format!("{route}{invalid}")).0,
            404,
            "{invalid}"
        );
    }
}

#[test]
fn report_citation_browser_restores_the_exact_occurrence_at_390px() {
    report_citation_browser_return(390, 844);
}

#[test]
fn report_citation_browser_restores_the_exact_occurrence_on_desktop() {
    report_citation_browser_return(1024, 640);
}

fn report_citation_browser_return(width: u32, height: u32) {
    use std::time::Duration;
    let Some(chrome) = browser::chromium() else {
        eprintln!("skipped: set INVESTIGATION_TEST_CHROME to run the browser tests");
        return;
    };
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let file = "browser-restricted-canary.txt";
    let statement = "The original observation statement";
    let excerpt = format!(
        "<img alt=\"inert browser fixture\"><script>/* source data */</script> τ {}",
        "W".repeat(1700)
    );
    let mut source = Value::Null;
    let mut observation = String::new();
    let overlong = "Too long to display ".repeat(2000);
    let mut retained = format!("{excerpt}\r\nCorrected excerpt\r\n");
    for n in 3..=55 {
        if matches!(n, 49 | 50) {
            retained.push_str(&overlong);
            retained.push('\n');
        } else {
            retained.push_str(&format!("Source line {n}\n"));
        }
    }
    retained.push_str(&overlong);
    let ids = pkg_cost_with(cwd, || {
        std::fs::write(cwd.join(file), &retained).unwrap();
        source = json_as(cwd, ACTOR, &["source", "add", file])["items"][0].clone();
        let mut command = json_as(
            cwd,
            ACTOR,
            &[
                "observation",
                "add",
                statement,
                "--source",
                source["source_id"].as_str().unwrap(),
                "--lines",
                "1",
                "--validity",
                "invalid",
                "--caveat",
                "Held on one host only",
                "--print-envelope",
            ],
        );
        // Pin the original explicitly; line reads must go through its
        // checked text derivative rather than a later revision of it.
        command["operations"][0]["payload"]["basis"]["artifact_ref"] =
            json!({"id":source["artifact_id"],"revision":1});
        let (code, stdout, stderr) = run(
            cwd,
            &[
                "--workspace",
                "casework",
                "--format",
                "json",
                "record",
                "--input",
                "-",
            ],
            Some(&command.to_string()),
        );
        assert_eq!(code, 0, "{stdout}\n{stderr}");
        observation = created(&serde_json::from_str(&stdout).unwrap());
    });
    let case = &ids["case-2tz"];
    let name = "pkg-cost.md";
    write_sample(cwd, name, &ids);
    let path = cwd.join(name);
    let original = std::fs::read_to_string(&path).unwrap();
    let authored = format!(
        "{original}\n### Browser checks\n\nFirst τ occurrence (`{observation}`).\n\n\
         A later paragraph repeats it (`{observation}`). Leave [@{observation}] literal.\n"
    )
    .replace('\n', "\r\n");
    std::fs::write(&path, &authored).unwrap();
    let before = show(cwd, &observation);
    let blob_digest = before["record"]["body"]["basis"]["selector"]["artifact_digest"]
        .as_str()
        .unwrap();
    let hex = blob_digest.strip_prefix("sha256:").unwrap();
    let (code, stdout, stderr) = submit(cwd, name, &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");

    let (viewer, token) = Viewer::spawn(cwd);
    let mut page = browser::Browser::launch(&chrome, &cwd.join("profile"), width, height);
    page.call(
        "Emulation.setDeviceMetricsOverride",
        json!({"width": width, "height": height, "deviceScaleFactor": 1, "mobile": width == 390}),
    );
    page.open(&format!("http://127.0.0.1:{}/?token={token}", viewer.port));
    let timeout = Duration::from_secs(30);
    assert!(page.wait(
        "document.querySelector('#report-text .report-cite')",
        timeout
    ));
    let candidates = format!(
        r#"Array.from(document.querySelectorAll('button.report-cite')).filter(b => b.querySelector('code').textContent === '{observation}')"#
    );
    assert_eq!(page.eval(&format!("{candidates}.length")), 2);
    let first = page.eval(&format!("{candidates}[0].id"));
    let second = page.eval(&format!("{candidates}[1].id"));
    let history_length = page.eval("history.length");
    assert_ne!(first, second);
    let cite = "document.activeElement";
    page.eval(&format!("{candidates}[1].focus()"));
    let ax = page.call("Accessibility.getFullAXTree", json!({}));
    assert!(ax["nodes"].as_array().unwrap().iter().any(|node| {
        node["role"]["value"] == "button"
            && node["name"]["value"].as_str().is_some_and(|name| {
                name.starts_with(&format!("Inspect evidence for {observation}"))
            })
            && node["properties"]
                .as_array()
                .unwrap()
                .iter()
                .any(|property| {
                    property["name"] == "expanded" && property["value"]["value"] == false
                })
    }));
    let key = |page: &mut browser::Browser, key: &str, code: &str, virtual_code: u32| {
        for kind in ["keyDown", "keyUp"] {
            let mut event = json!({
                "type": kind, "key": key, "code": code, "windowsVirtualKeyCode": virtual_code,
            });
            if kind == "keyDown" && key == "Enter" {
                event["text"] = json!("\r");
                event["unmodifiedText"] = json!("\r");
            }
            page.call("Input.dispatchKeyEvent", event);
        }
    };
    key(&mut page, " ", "Space", 32);
    let panel_id = page.eval(&format!("{candidates}[1].getAttribute('aria-controls')"));
    let panel = format!("document.getElementById({panel_id})");
    assert!(page.wait(&format!("{panel}?.querySelector('pre')"), timeout));
    assert_eq!(
        page.eval(&format!("{panel}.querySelector('pre').textContent")),
        excerpt
    );
    assert_eq!(
        page.eval(&format!("{panel}.querySelector('img, script') === null")),
        true
    );
    assert_eq!(page.eval(&format!("{panel} === {cite}")), true);
    let words = page.eval(&format!("{panel}.innerText"));
    for text in [
        statement,
        file,
        "line 1",
        "validity: invalid",
        "matches the retained source",
        "Held on one host only",
    ] {
        assert!(words.as_str().unwrap().contains(text), "{text}: {words}");
    }
    assert_eq!(
        page.eval(&format!(
            "innerWidth === {width} && document.documentElement.scrollWidth <= innerWidth"
        )),
        true
    );
    let expanded = format!("{candidates}.map(b => b.getAttribute('aria-expanded'))");
    assert_eq!(page.eval(&expanded), json!(["false", "true"]));
    assert_eq!(page.eval("history.length"), history_length);
    key(&mut page, "Escape", "Escape", 27);
    assert_eq!(page.eval(&format!("{cite}.id")), second);
    assert_eq!(page.eval(&expanded), json!(["false", "false"]));

    let second_button = format!("{candidates}[1]");
    let top = format!("{second_button}.getBoundingClientRect().top");
    page.eval(&format!(
        "{second_button}.scrollIntoView({{block:'center'}})"
    ));
    let position = page.eval(&format!("[scrollY, {top}]"));
    key(&mut page, " ", "Space", 32);
    let full = format!("{panel}?.querySelector('.evidence-links a')");
    assert!(page.wait(&full, timeout));
    let route = page.eval(&format!("{full}.hash"));
    let context = format!("{panel}.querySelector('.source-context')");
    let summary = format!("{context}.querySelector('summary')");
    let context_text = format!("{context}.querySelector('pre')");
    let context_notice = format!("{context}.querySelector('[role=status]')");
    let context_route = format!(
        "{}/context/0",
        route.as_str().unwrap().trim_start_matches('#')
    );
    let context_status = |page: &mut browser::Browser| {
        page.eval(&format!(
            "(async () => (await fetch('{context_route}')).status)()"
        ))
    };
    assert_eq!(page.eval(&format!("{context_text}.textContent")), "");
    key(&mut page, "Tab", "Tab", 9);
    key(&mut page, "Tab", "Tab", 9);
    assert_eq!(page.eval(&format!("{cite} === {summary}")), true);
    key(&mut page, "Enter", "Enter", 13);
    assert!(page.wait(
        &format!("{context_text}.textContent.includes('48 | Source line 48')"),
        timeout
    ));
    assert_eq!(page.eval(&format!("{cite} === {summary}")), true);
    assert_eq!(page.eval(&format!("{panel}.querySelector('figcaption').textContent.includes('matches the retained source')")), true);
    let context_words = page.eval(&format!("{context_notice}.textContent"));
    for expected in [
        format!("{} rev 1", source["artifact_id"].as_str().unwrap()),
        format!("via {} rev 1", source["derivative_id"].as_str().unwrap()),
        "Only the excerpt above carries its recorded verification.".into(),
    ] {
        assert!(
            context_words.as_str().unwrap().contains(&expected),
            "{context_words}"
        );
    }
    assert_eq!(page.eval(&expanded), json!(["false", "true"]));
    assert_eq!(page.eval("history.length"), history_length);
    assert_eq!(
        page.eval("document.documentElement.scrollWidth <= innerWidth"),
        true
    );
    // Earlier is the first control; it remains focusable and announces that
    // it is unavailable at the start of the source.
    key(&mut page, "Tab", "Tab", 9);
    assert_eq!(
        page.eval(&format!("{cite}.getAttribute('aria-disabled')")),
        "true"
    );
    key(&mut page, "Tab", "Tab", 9);
    assert_eq!(page.eval(&format!("{cite}.textContent")), "Later lines");
    key(&mut page, " ", "Space", 32);
    let after_seam = format!(
        "{context_text}.textContent.startsWith('  51 |') && {context_text}.textContent.includes('55 | Source line 55')"
    );
    assert!(page.wait(&after_seam, timeout));
    assert_eq!(page.eval(&format!("{cite}.textContent")), "Later lines");
    let notice = format!(
        "{context_notice}.textContent.includes('Skipped lines 49–50 (over 32 KiB per line).')"
    );
    assert_eq!(page.eval(&notice), true);
    assert_eq!(
        page.eval(&format!(
            "{context_text}.textContent.includes('Too long to display')"
        )),
        false
    );

    let earlier = format!("{context}.querySelector('.context-pages button:first-child')");
    let later = format!("{context}.querySelector('.context-pages button:last-child')");
    page.eval(&format!("{earlier}.focus()"));
    key(&mut page, " ", "Space", 32);
    assert!(page.wait(
        &format!("{context_text}.textContent.includes('48 | Source line 48') && ({notice})"),
        timeout
    ));
    assert_eq!(page.eval(&format!("{cite} === {earlier}")), true);
    page.eval(&format!("{later}.click()"));
    assert!(page.wait(&after_seam, timeout));
    page.eval(&format!("{later}.click()"));
    assert!(page.wait(
        &format!("{context_text}.hidden && {context_text}.textContent === '' && {context_notice}.textContent.includes('Skipped line 56 (over 32 KiB per line).')"),
        timeout,
    ));
    assert_eq!(
        page.eval(&format!(
            "[{earlier}, {later}].map(b => b.getAttribute('aria-disabled'))"
        )),
        json!(["false", "true"])
    );
    page.eval(&format!("{earlier}.click()"));
    assert!(page.wait(&after_seam, timeout));
    page.eval(&format!("{summary}.focus()"));
    key(&mut page, " ", "Space", 32);
    assert!(page.wait(
        &format!("!{context}.open && {context_text}.textContent === ''"),
        timeout
    ));
    key(&mut page, "Tab", "Tab", 9);
    assert_eq!(page.eval(&format!("{cite} === {full}")), true);
    page.eval(&format!("{full}.scrollIntoView({{block:'center'}})"));
    assert!(page.eval(&top).as_f64().unwrap() < 0.0);
    key(&mut page, "Enter", "Enter", 13);
    assert!(page.wait("document.querySelector('.record pre')", timeout));
    assert_eq!(
        page.eval("document.querySelector('.record pre').textContent"),
        excerpt
    );
    // Keep the returned panel loading so focus and placement cannot depend on
    // the record link appearing or the fetched evidence making the page taller.
    page.eval(&format!(
        r#"(() => {{
            const original = window.fetch;
            const pending = new Promise(resolve => {{
                window.releaseEvidence = () => {{ window.fetch = original; resolve(); }};
            }});
            window.fetch = (url, options) => url === ({}).slice(1)
                ? pending.then(() => original(url, options)) : original(url, options);
        }})()"#,
        route
    ));
    page.eval("history.back()");
    assert!(page.wait(&format!("{panel} && !{panel}.hidden"), timeout));
    let restored = format!(
        "{cite}.id === {second} && scrollY === {} && Math.abs({top} - {}) <= 1",
        position[0], position[1]
    );
    assert_eq!(
        page.eval(&format!("!({full}) && ({restored})")),
        true,
        "expected focus on {second} and position {position}; got {}",
        page.eval(&format!("[{cite}.id, scrollY, {top}]"))
    );
    assert_eq!(page.eval(&expanded), json!(["false", "true"]));
    key(&mut page, "Tab", "Tab", 9);
    assert_eq!(
        page.eval(&format!("{cite} === {panel}.querySelector('button')")),
        true
    );
    let reading_position = page.eval("scrollBy(0, 80); scrollY");
    page.eval("window.releaseEvidence()");
    assert!(page.wait(&full, timeout));
    page.eval(
        "new Promise(resolve => requestAnimationFrame(() => requestAnimationFrame(resolve)))",
    );
    assert_eq!(page.eval("scrollY"), reading_position);
    assert_eq!(
        page.eval(&format!("{cite} === {panel}.querySelector('button')")),
        true
    );

    page.eval("history.forward()");
    assert!(page.wait("document.querySelector('.record pre')", timeout));
    assert_eq!(page.eval("location.hash"), route);
    page.eval("history.back()");
    assert!(page.wait(&full, timeout));
    assert_eq!(page.eval(&restored), true);

    json_as(
        cwd,
        ACTOR,
        &[
            "case",
            "reopen",
            "--reason",
            "Check the browser fixture correction",
        ],
    );
    json_as(
        cwd,
        ACTOR,
        &[
            "observation",
            "correct",
            &observation,
            "Revised statement",
            "--lines",
            "2",
            "--reason",
            "Use the next line",
        ],
    );
    assert!(page.wait(
        &format!("{panel}.textContent.includes('Current update: Open revision 2')"),
        timeout
    ));
    assert_eq!(
        page.eval(&format!("{panel}.querySelector('pre').textContent")),
        excerpt
    );
    assert_eq!(page.eval(&format!("{full}.hash")), route);
    assert_eq!(context_status(&mut page), 200);
    assert_eq!(
        page.eval("(async () => (await (await fetch(document.querySelector('a[href^=\"report.md?\"]').href)).text()))()"),
        authored
    );

    // Leave the viewer and journal head unchanged: a new expansion checks
    // the actual blob again and cannot use the previous excerpt.
    let blob = cwd.join(format!("casework/state/blobs/sha256/{}/{hex}", &hex[..2]));
    std::fs::remove_file(&blob).unwrap();
    // Reopen only context, leaving the old verified excerpt on-screen. A
    // new context request must fail even when the previous panel still exists.
    page.eval(&format!("{summary}.click()"));
    assert!(page.wait(
        &format!("{context}.textContent.includes('Source context unavailable.')"),
        timeout
    ));
    assert_eq!(page.eval(&format!("{context_text}.textContent")), "");
    page.eval(&format!("{panel}.querySelector('button').click()"));
    page.eval(&format!("{candidates}[1].click()"));
    assert!(page.wait(
        &format!("{panel}.textContent.includes('Source bytes are unavailable.')"),
        timeout
    ));
    assert_eq!(
        page.eval(&format!("{panel}.querySelector('pre') === null")),
        true
    );
    assert_eq!(context_status(&mut page), 404);
    assert_eq!(
        page.eval(&format!(
            "(async () => (await fetch('{context_route}?from=56')).status)()"
        )),
        404
    );
    // A same-size replacement cannot be used, even if it is valid UTF-8.
    std::fs::write(&blob, "x".repeat(retained.len())).unwrap();
    assert_eq!(context_status(&mut page), 404);
    std::fs::write(&blob, &retained).unwrap();
    assert_eq!(context_status(&mut page), 200);

    let command = json!({
        "schema_version": "inv.command.v1", "command_id": "withdraw-browser-source-lines",
        "case_id": case, "actor": ACTOR, "preconditions": [], "operations": [{"op": "artifact.withdraw",
            "payload": {"artifact_ref": {"id":source["derivative_id"],"revision":1}, "reason":"collection_error",
                "scope":{"extent":"partial","statement":"The context on line 55"},
                "rationale":"The last line was appended erroneously.","evidence_refs":[]}}]
    });
    let (code, stdout, stderr) = run(
        cwd,
        &["--workspace", "casework", "record", "--input", "-"],
        Some(&command.to_string()),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert_eq!(context_status(&mut page), 404);
    let command = json!({
        "schema_version": "inv.command.v1", "command_id": "raise-browser-source", "case_id": case,
        "actor": ACTOR, "preconditions": [], "operations": [{"op": "classification.raise",
            "payload": {"subject_ref": {"id": source["source_id"], "revision": 1}, "level": "restricted",
                "reason": "The test source is private"}}]
    });
    let (code, stdout, stderr) = run(
        cwd,
        &["--workspace", "casework", "record", "--input", "-"],
        Some(&command.to_string()),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let route = route.as_str().unwrap().trim_start_matches('#');
    let unavailable = page.eval(&format!(r#"(async () => {{
        const read = await fetch('{route}'), missing = await fetch('report-evidence/rpt-zzz@1/obs-zzz@1');
        const context = await fetch('{context_route}'), unknown = await fetch('report-evidence/rpt-zzz@1/obs-zzz@1/context/0');
        return [read.status, missing.status, await read.text() === await missing.text(),
          context.status, unknown.status, await context.text() === await unknown.text()];
    }})()"#));
    assert_eq!(unavailable, json!([404, 404, true, 404, 404, true]));
    assert!(page.wait("!document.querySelector('#report-text')", timeout));
    let payload = page.eval("(async () => await (await fetch('view.json')).text())()");
    for protected in [
        file,
        statement,
        blob_digest,
        "Corrected excerpt",
        "inert browser fixture",
    ] {
        assert!(
            !payload.as_str().unwrap().contains(protected),
            "{protected} leaked"
        );
    }
    assert_eq!(
        page.eval("(async () => (await fetch('report.md')).status)()"),
        404
    );
}

#[test]
fn verification_artifacts_in_live_and_offline_report_evidence_use_the_checked_revision() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let mut archive = Value::Null;
    let mut observation = String::new();
    let ids = pkg_cost_with(cwd, || {
        std::fs::write(cwd.join("raw-run.bin"), [0xff; 1024]).unwrap();
        archive = json_as(cwd, ACTOR, &["source", "add", "raw-run.bin"])["items"][0].clone();
        std::fs::write(cwd.join("run-summary.txt"), "50 rounds completed.\n").unwrap();
        let summary = json_as(cwd, ACTOR, &["source", "add", "run-summary.txt"]);
        observation = created(&json_as(
            cwd,
            ACTOR,
            &[
                "observation",
                "add",
                "50 rounds completed.",
                "--source",
                summary["items"][0]["source_id"].as_str().unwrap(),
                "--lines",
                "1",
            ],
        ));
        let case = show(cwd, &observation)["case_id"].clone();
        let command = json!({
            "schema_version":"inv.command.v1","command_id":"judge-fixture-run","case_id":case,
            "actor":ACTOR,"preconditions":[],"operations":[{"op":"measurement.assess","payload":{
                "observation_ref":{"id":observation,"revision":1},"channel":null,"validity":"valid",
                "verification":[{"kind":"equivalent","justification":"Counted the archived rounds.",
                    "evidence_refs":[{"id":archive["artifact_id"],"revision":1}]}],
                "rationale":"Assessed the summary against the archive.",
                "limits":["Only one environment was recorded."]
            }}]
        });
        let (code, stdout, stderr) = run(
            cwd,
            &["--workspace", "casework", "record", "--input", "-"],
            Some(&command.to_string()),
        );
        assert_eq!(code, 0, "{stdout}\n{stderr}");
    });
    let case = &ids["case-2tz"];
    let name = "pkg-cost.md";
    write_sample(cwd, name, &ids);
    let path = cwd.join(name);
    let sample = std::fs::read_to_string(&path).unwrap();
    std::fs::write(
        &path,
        format!("{sample}\nThe summary recorded completed runs (`{observation}`).\n"),
    )
    .unwrap();
    let (code, stdout, stderr) = submit(cwd, name, &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let viewer = Viewer::start(cwd);
    let report = viewer.report_until(case, |report| report["present"] == true);
    let route = format!(
        "/case/{case}/report-evidence/{}@1/{observation}",
        report["id"].as_str().unwrap()
    );
    let fetch = || {
        let (status, _, bytes) = viewer.fetch(&format!("{route}@2"));
        assert_eq!(status, 200);
        serde_json::from_slice::<Value>(&bytes).unwrap()
    };
    let evidence = fetch();
    let linked = &evidence["verification_artifacts"][0];
    assert_eq!(linked["path"], json!([{"id":observation,"revision":2}]));
    assert_eq!(
        linked["artifact"],
        json!({"id":archive["artifact_id"],"revision":1})
    );
    assert_eq!(linked["digest"], archive["digest"]);
    assert_eq!(linked["qualification"], "assessor_justified");
    assert_eq!(linked["first_range"], json!({"start":0,"end":1024}));
    assert!(!linked["has_text_basis"].as_bool().unwrap());
    assert!(linked.get("passages").is_none());
    assert_eq!(viewer.fetch(&format!("{route}@1")).0, 404);

    let export = |out: &str| {
        json_as(
            cwd,
            ACTOR,
            &[
                "export",
                "--kind",
                "web",
                "--audience",
                "internal",
                "--out",
                out,
            ],
        );
        std::fs::read_to_string(cwd.join(out).join("index.html")).unwrap()
    };
    let digest = archive["digest"].as_str().unwrap();
    let artifact = archive["artifact_id"].as_str().unwrap();
    let offline = export("offline");
    assert!(offline.contains(&format!("href=\"#verification-{observation}\"")));
    assert!(offline.contains(&format!("{artifact}@1")));
    assert!(offline.contains(digest) && offline.contains("--bytes 0:1024"));
    assert!(offline.contains("Only one environment was recorded."));

    let hex = digest.strip_prefix("sha256:").unwrap();
    std::fs::remove_file(cwd.join(format!("casework/state/blobs/sha256/{}/{hex}", &hex[..2])))
        .unwrap();
    let missing = fetch();
    assert_eq!(
        missing["verification_artifacts"][0]["bytes_state"],
        "unavailable"
    );
    assert!(missing["verification_artifacts"][0]["command"].is_null());
    let offline = export("missing");
    assert!(offline.contains("No digest-checked bytes for this archive"));
    assert!(!offline.contains("--bytes 0:1024"));

    let command = json!({
        "schema_version":"inv.command.v1","command_id":"restrict-run","case_id":case,
        "actor":ACTOR,"preconditions":[],"operations":[{"op":"classification.raise","payload":{
            "subject_ref":{"id":archive["source_id"],"revision":1},"level":"restricted",
            "reason":"Raw trace is private."
        }}]
    });
    let (code, stdout, stderr) = run(
        cwd,
        &["--workspace", "casework", "record", "--input", "-"],
        Some(&command.to_string()),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let evidence = fetch();
    assert_eq!(evidence["verification_artifacts"], json!([]));
    let offline = export("restricted");
    assert!(!offline.contains(artifact) && !offline.contains(digest));
}

#[path = "support/report_archive_limits.rs"]
mod report_archive_limits;

#[test]
fn report_citation_routes_withhold_legacy_manual_quotes_after_source_restriction() {
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let mut source = String::new();
    let ids = pkg_cost_with(cwd, || {
        std::fs::write(cwd.join("manual.txt"), "legacy quotation canary\n").unwrap();
        source = json_as(cwd, ACTOR, &["source", "add", "manual.txt"])["items"][0]["source_id"]
            .as_str()
            .unwrap()
            .to_owned();
        json_as(
            cwd,
            ACTOR,
            &[
                "observation",
                "add",
                "A private fixture",
                "--source",
                &source,
                "--lines",
                "1",
            ],
        );
    });
    let case = &ids["case-2tz"];
    let name = "pkg-cost.md";
    write_sample(cwd, name, &ids);
    let path = cwd.join(name);
    let text = std::fs::read_to_string(&path).unwrap()
        + "\nThe log (`manual.txt` line 1) reports \"legacy quotation canary\".\n";
    std::fs::write(&path, &text).unwrap();
    let (code, stdout, stderr) = submit(cwd, name, &[]);
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let viewer = Viewer::start(cwd);
    let report = viewer.report_until(case, |report| report["present"] == true);
    let route = format!(
        "/case/{case}/report.md?at={}@1",
        report["id"].as_str().unwrap()
    );
    assert_eq!(viewer.fetch(&route).2, text.as_bytes());
    let command = json!({
        "schema_version": "inv.command.v1", "command_id": "raise-manual-source", "case_id": case,
        "actor": ACTOR, "preconditions": [], "operations": [{"op": "classification.raise",
            "payload": {"subject_ref": {"id": source, "revision": 1}, "level": "restricted",
                "reason": "The test source is private"}}]
    });
    let (code, stdout, stderr) = run(
        cwd,
        &["--workspace", "casework", "record", "--input", "-"],
        Some(&command.to_string()),
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    assert_eq!(viewer.fetch(&route).0, 404);
    let unavailable = viewer.report_until(case, |report| report["present"] == false);
    assert!(unavailable.get("html").is_none(), "{unavailable}");
    assert_eq!(viewer.fetch(&format!("/case/{case}/report.md")).0, 404);
}

#[test]
fn chart_report_checks_sources_and_renders_in_viewer_and_offline() {
    let temp = tempfile::tempdir().unwrap();
    let cwd = temp.path();
    let mut src = String::new();
    let mut readings = BTreeMap::new();
    let ids = pkg_cost_with(cwd, || {
        std::fs::write(cwd.join("reads.csv"), "View,Reads\nWhole,87\nShort,20\n").unwrap();
        src = json_as(cwd, ACTOR, &["source", "add", "reads.csv"])["items"][0]["source_id"]
            .as_str()
            .unwrap()
            .to_owned();
        std::fs::write(
            cwd.join("latency.csv"),
            "workload,before_ms,after_ms\nlookup,27,15\n",
        )
        .unwrap();
        let csv = json_as(cwd, ACTOR, &["source", "add", "latency.csv"])["items"][0]["source_id"]
            .as_str()
            .unwrap()
            .to_owned();
        readings = batch(
            cwd,
            &format!(
                "latency: observation add 'Lookup timing' --source {csv} --lines 2\nwhole: observation add 'Whole reads' --source {src} --lines 2 --value 87 --unit reads --validity valid\nshort: observation add 'Short reads' --source {src} --lines 3 --value 20 --unit reads --validity valid\n"
            ),
        );
    });
    let name = "pkg-cost.md";
    write_sample(cwd, name, &ids);
    let file = cwd.join(name);
    let original = std::fs::read_to_string(&file).unwrap();
    let write = |block: &str| {
        std::fs::write(
            &file,
            original.replace("## Limits", &format!("{block}\n\n## Limits")),
        )
        .unwrap()
    };
    let whole = &readings["whole"];
    let short = &readings["short"];
    let latency = &readings["latency"];
    for bad in [
        format!("title: Reads\nunit: ms\ndata:\n  Whole: {whole}\n  Short: {short}"),
        format!("title: Reads\nsource: {src}\nx: View\ny: Missing"),
        format!("title: Reads\ndata:\n  Whole: {whole}\n  Short: obs-missing"),
        "title: Broken\ndata:\n  A: NaN\n  B: 2".into(),
    ] {
        write(&format!("~~~chart\n{bad}\n~~~"));
        let (code, v) = check_json(cwd, name, &[]);
        assert_eq!(code, 5, "{bad} {v}");
        let problems = v["error"]["actual"]["problems"].as_array().unwrap();
        assert!(
            problems.iter().any(|p| p["line"].is_number()
                && p["problem"].as_str().unwrap().contains("Chart:")),
            "{v}"
        );
    }
    write(&format!(
        "~~~chart\ntitle: Views read by agents\nsource: {src}\nx: View\ny: Reads\nunit: reads\n~~~\n\n~~~chart\ntitle: Reading <script>\nWhole: {whole}\nShort: {short}\n~~~\n\n~~~chart\ntitle: Lookup time\nsource: {latency}\nunit: ms\ndata:\n  Before: 27\n  After: 15\n~~~"
    ));
    let (code, out, err) = submit(cwd, name, &[]);
    assert_eq!(code, 0, "{out} {err}");
    let viewer = Viewer::start(cwd);
    let report = viewer.report_until(&ids["case-2tz"], |p| p["present"] == true);
    let live = report["html"].as_str().unwrap();
    json_as(
        cwd,
        ACTOR,
        &[
            "export",
            "--kind",
            "web",
            "--audience",
            "internal",
            "--out",
            "site",
        ],
    );
    let export = std::fs::read_to_string(cwd.join("site/index.html")).unwrap();
    for html in [live, export.as_str()] {
        assert_eq!(
            html.matches("<figure class=\"ig-figure\">").count(),
            3,
            "{html}"
        );
        assert!(html.contains("Reading &lt;script&gt;") && !html.contains("<script>"));
        assert!(html.contains(&format!("#{whole}\"")) && html.contains(&format!("#{src}\"")));
        assert!(html.contains(">87</strong>") && html.contains(">20</strong>"));
        assert!(html.contains("Reported in") && html.contains(&format!("#{latency}\"")));
        assert!(html.contains(">27</strong>") && html.contains(">15</strong>"));
    }
    assert_eq!(
        viewer
            .fetch(&format!("/case/{}/report.md", ids["case-2tz"]))
            .2,
        std::fs::read(file).unwrap()
    );

    // A correction must not silently change what a submitted figure says.
    json_as(
        cwd,
        ACTOR,
        &["case", "reopen", "--reason", "Check the whole view count"],
    );
    json_as(
        cwd,
        ACTOR,
        &[
            "observation",
            "correct",
            whole,
            "Whole reads, including retries",
            "--lines",
            "2",
            "--reason",
            "Clarify what was counted",
        ],
    );
    json_as(
        cwd,
        ACTOR,
        &[
            "observation",
            "correct",
            latency,
            "Revised lookup",
            "--lines",
            "2",
            "--reason",
            "Changed the scope",
        ],
    );
    let updated = viewer.report_until(&ids["case-2tz"], |p| {
        p["html"]
            .as_str()
            .is_some_and(|s| s.matches("Figure unavailable").count() == 2)
    });
    export_web(cwd, "internal", "updated");
    let exported = std::fs::read_to_string(cwd.join("updated/index.html")).unwrap();
    for html in [updated["html"].as_str().unwrap(), exported.as_str()] {
        assert_eq!(html.matches("<figure class=\"ig-figure\">").count(), 1);
        assert!(html.contains("the cited record changed"));
        assert!(html.contains("Views read by agents"));
    }
}

#[test]
fn draft_suggests_an_optional_checked_comparison_only_for_matching_readings() {
    for (workload, statistic, unit, present) in [
        ("lookup", "mean", "ms", true),
        ("import", "mean", "ms", false),
        ("lookup", "maximum", "ms", false),
        ("lookup", "mean", "s", false),
    ] {
        let temp = tempfile::tempdir().unwrap();
        let cwd = temp.path();
        std::fs::write(
            cwd.join("rows.txt"),
            format!("Scan | 85 ms\nIndex | 22 {unit}\n"),
        )
        .unwrap();
        std::fs::write(cwd.join("context.txt"), "One host only.\n").unwrap();
        let (_, source, _) = start(
            cwd,
            "Which approach took less time?",
            "./rows.txt",
            "./context.txt",
        );
        let meta = |work: &str, stat: &str| {
            serde_json::json!({
                "workload":{"state":"known","value":work},
                "statistic":{"state":"known","value":{"kind":stat}}
            })
        };
        let first = meta("lookup", "mean");
        let second = meta(workload, statistic);
        let ids = batch(
            cwd,
            &format!(
                "a: observation add Scan --source {source} --lines 1 --value 85 --unit ms --validity valid --measurement '{first}'\n\
            b: observation add Index --source {source} --lines 2 --value 22 --unit {unit} --validity valid --measurement '{second}'\n\
            ans: conclusion add 'The two readings differ' --support @a --support @b --scope 'Recorded runs' --caveat 'One host only' --would-change 'A matched repeat'\n"
            ),
        );
        let (text, _, _) = draft(cwd, &[]);
        assert_eq!(text.contains("~~~chart"), present, "{text}");
        if !present {
            continue;
        }
        let (a, b) = (&ids["a"], &ids["b"]);
        assert!(
            text.contains(&format!(
                "~~~chart\ntitle: Mean · lookup\ndata:\n  Scan: {a}\n  Index: {b}\n~~~\n~~~~\n"
            )),
            "{text}"
        );
        assert!(!material_blocks(&text, false).contains("~~~chart"));
        assert!(!text.contains("lower-is-better"));
        refused_only_for_slots(cwd, "original.md", &[]);
        assert!(!draft(cwd, &["--audience", "public"]).0.contains("~~~chart"));
        json_as(
            cwd,
            ACTOR,
            &[
                "observation",
                "correct",
                a,
                "Corrected scan",
                "--lines",
                "1",
                "--reason",
                "Correct the label",
            ],
        );
        assert!(!draft(cwd, &[]).0.contains("~~~chart"));
    }
}

#[test]
fn reported_comparison_survives_drafting_only_while_its_evidence_still_matches() {
    let tmp = tempfile::tempdir().unwrap();
    let cwd = tmp.path();
    std::fs::write(
        cwd.join("bench.csv"),
        "workload,before_ms,after_ms\nscan,11,7\nwrite,4,6\nuncited,90,12\n",
    )
    .unwrap();
    std::fs::write(cwd.join("note.txt"), "The median fell from 13 to 5 ms.\n").unwrap();
    let (_, table, note) = start(cwd, "What changed?", "./bench.csv", "./note.txt");
    let ids = batch(
        cwd,
        &format!(
            "rows: observation add 'The two workloads moved in opposite directions' --source {table} --lines 2-3\n\
        text: observation add 'The median fell from 13 to 5 ms.' --source {note} --lines 1\n\
        a: conclusion add 'Scan improved while writes slowed' --support @rows --scope 'Two rows' --caveat 'One host' --would-change 'A repeat'\n\
        b: conclusion add 'Median decreased' --support @text --scope 'Index' --caveat 'One host' --would-change 'A repeat'\n"
        ),
    );
    let (doc, _, _) = draft(cwd, &[]);
    let rows = &ids["rows"];
    let text = &ids["text"];
    assert!(doc.contains(&format!("source: {rows}\nunit: ms\ntype: heatmap\nseries: Before, After\ndata:\n  scan: 11, 7\n  write: 4, 6")),"{doc}");
    assert!(!doc.contains("uncited"));
    assert!(
        doc.contains(&format!(
            "source: {text}\nunit: ms\ndata:\n  Before: 13\n  After: 5"
        )),
        "{doc}"
    );
    assert!(!draft(cwd, &["--audience", "public"]).0.contains("~~~chart"));
    // Two unanswered findings and their finishing steps can trigger a length
    // warning. All check problems must still be ordinary unfilled slots.
    let unfenced = material_blocks(&doc, true);
    std::fs::write(cwd.join("offered.md"), &unfenced).unwrap();
    let (_, result) = check_json(cwd, "offered.md", &[]);
    let problems = result["error"]["actual"]["problems"].as_array().unwrap();
    assert!(
        problems
            .iter()
            .all(|p| p["problem"] == "a slot from report draft is still here."),
        "{problems:?}"
    );
    for bad in [
        unfenced.replace("scan: 11, 7", "scan: 7, 11"),
        unfenced.replace("After: 5", "After: 6"),
        unfenced.replace("unit: ms", "unit: ns"),
        unfenced.replace("write: 4, 6", "read: 4, 6"),
    ] {
        std::fs::write(cwd.join("bad.md"), bad).unwrap();
        let (_, v) = check_json(cwd, "bad.md", &[]);
        assert!(
            v["error"]["actual"]["problems"]
                .to_string()
                .contains("Chart:"),
            "{v}"
        );
    }
    json_as(
        cwd,
        ACTOR,
        &[
            "observation",
            "correct",
            rows,
            "Revised timing",
            "--lines",
            "2",
            "--reason",
            "Only one workload applies",
        ],
    );
    let stale = draft(cwd, &[]).0;
    assert!(!stale.contains(&format!("source: {rows}")));
    assert!(stale.contains(&format!("source: {text}")));
}
