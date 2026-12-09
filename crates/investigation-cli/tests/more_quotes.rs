//! bn-uoo5, ADR 0034: one observation cites several line ranges of one
//! source. `--lines` repeats; each range is its own verified passage of the
//! same artifact, in the order given, and every read surface prints one cite
//! per range with its own quote.
//!
//! - Two ranges and three ranges, through `observation add`, a batch line
//!   and `observation correct`.
//! - Refusals that write nothing: overlapping ranges, a range out of bounds,
//!   a `--quote` within no range, and the same through a raw request.
//! - Reader coverage: a second passage whose quote is ambiguous while the
//!   first is verified. Every reader that would wrongly take the first
//!   passage for all of them sees it: the ADR 0027 default, the receipt,
//!   `show`, the brief, `explain` and the diagnostic gate.
//! - A fixture report (`fixtures/report-goldens/more-quotes/`) shows the
//!   before/after observation with both quotes, each under its own cite.
//!   `INVESTIGATION_BLESS_REPORT_GOLDENS=1` rewrites it.

use std::{
    fs,
    io::Write,
    path::{Path, PathBuf},
    process::{Command, Stdio},
};

use serde_json::{Value, json};

const ACTOR: &str = "agent:more-quotes";
const BLESS: &str = "INVESTIGATION_BLESS_REPORT_GOLDENS";

const POOL: &str = "12:00:01 pool: checkout conn-7 for job 41\n\
                    12:00:01 job 41: awaiting callback\n\
                    12:00:31 pool: wait timeout, 0 free connections\n\
                    12:00:45 job 41: callback received, conn-7 released\n";

const BENCH: &str = "# checkout latency, 1000 requests\n\
                     before: p99 840 ms with the pool at 4\n\
                     pool raised from 4 to 16\n\
                     rerun with the same 1000 requests\n\
                     after: p99 210 ms with the pool at 16\n";

fn invoke(cwd: &Path, args: &[&str], stdin: Option<&[u8]>) -> (bool, String, String) {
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
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// A case in a fresh directory, with `pool.log` and `bench.log` added as
/// sources, whose workspace is `./casework`.
struct Case {
    _dir: tempfile::TempDir,
    root: PathBuf,
    pool: String,
    bench: String,
}

impl Case {
    fn start() -> Self {
        let dir = tempfile::tempdir().unwrap();
        let root = dir.path().to_path_buf();
        fs::write(root.join("pool.log"), POOL).unwrap();
        fs::write(root.join("bench.log"), BENCH).unwrap();
        let (success, out, err) = invoke(
            &root,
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
        assert!(success, "{out}{err}");
        let mut case = Self {
            _dir: dir,
            root,
            pool: String::new(),
            bench: String::new(),
        };
        case.run(&["source", "add", "./bench.log"]);
        let sources = case.json(&["source", "list"]);
        let named = |name: &str| {
            sources["sources"]
                .as_array()
                .unwrap()
                .iter()
                .find(|source| source["title"].as_str() == Some(name))
                .and_then(|source| source["id"].as_str())
                .unwrap_or_else(|| panic!("{name} in {sources}"))
                .to_owned()
        };
        case.pool = named("pool.log");
        case.bench = named("bench.log");
        case
    }

    fn args<'a>(&'a self, tail: &[&'a str]) -> Vec<&'a str> {
        let mut argv = vec!["--workspace", "casework", "--actor", ACTOR];
        argv.extend(tail);
        argv
    }

    fn try_run(&self, tail: &[&str], stdin: Option<&[u8]>) -> (bool, String, String) {
        invoke(&self.root, &self.args(tail), stdin)
    }

    fn run(&self, tail: &[&str]) -> String {
        let (success, out, err) = self.try_run(tail, None);
        assert!(success, "{tail:?}\n{out}{err}");
        out
    }

    fn json(&self, tail: &[&str]) -> Value {
        let mut argv = tail.to_vec();
        argv.extend(["--format", "json"]);
        serde_json::from_str(&self.run(&argv)).unwrap()
    }

    fn observations(&self) -> usize {
        self.json(&["observation", "list"])["records"]
            .as_array()
            .map_or(0, Vec::len)
    }

    /// The ID of the one record a write created whose ID starts `prefix`.
    fn created(receipt: &Value, prefix: &str) -> String {
        receipt["created"]
            .as_array()
            .unwrap()
            .iter()
            .filter_map(|change| change["id"].as_str())
            .find(|id| id.starts_with(prefix))
            .unwrap_or_else(|| panic!("{prefix} in {receipt}"))
            .to_owned()
    }

    fn body(&self, id: &str) -> Value {
        self.json(&["show", id, "--depth", "full"])["record"]["body"].clone()
    }
}

fn exact(passage: &Value) -> &str {
    passage["text_quote"]["exact"].as_str().unwrap()
}

fn lines(passage: &Value) -> (u64, u64) {
    let selector = &passage["selector"]["selector"];
    assert_eq!(selector["type"], "text_lines", "{passage}");
    (
        selector["start_line"].as_u64().unwrap(),
        selector["end_line"].as_u64().unwrap(),
    )
}

#[test]
fn two_ranges_are_two_verified_passages_of_one_artifact_in_order() {
    let case = Case::start();
    let receipt = case.json(&[
        "observation",
        "add",
        "Job 41 held conn-7 from checkout until the callback released it",
        "--source",
        &case.pool,
        "--lines",
        "4",
        "--lines",
        "1",
    ]);
    let obs = Case::created(&receipt, "obs-");
    let body = case.body(&obs);
    let basis = &body["basis"];
    // In the order given, not sorted: line 4 first.
    assert_eq!(lines(basis), (4, 4));
    assert_eq!(
        exact(basis),
        "12:00:45 job 41: callback received, conn-7 released"
    );
    let more = basis["more_quotes"].as_array().unwrap();
    assert_eq!(more.len(), 1, "{basis}");
    assert_eq!(lines(&more[0]), (1, 1));
    assert_eq!(exact(&more[0]), "12:00:01 pool: checkout conn-7 for job 41");
    assert_eq!(more[0]["text_quote"]["state"], "verified");
    assert_eq!(more[0]["selector"]["validation"], "verified");
    assert_eq!(
        more[0]["selector"]["artifact_digest"],
        basis["selector"]["artifact_digest"]
    );
    // Every passage verified: the ADR 0027 default applies.
    assert_eq!(body["validity"], "valid", "{body}");
    assert_eq!(body["validity_default"], "quoted");
    // The receipt reports each passage's checks.
    let checks = &receipt["observation_checks"][0];
    assert_eq!(checks["quote_state"], "verified", "{receipt}");
    assert_eq!(
        checks["more_quotes"],
        json!([{"selector_validation": "verified", "quote_state": "verified"}])
    );
}

#[test]
fn three_ranges_each_take_their_own_quote() {
    let case = Case::start();
    let receipt = case.json(&[
        "observation",
        "add",
        "Checkout, timeout and release",
        "--source",
        &case.pool,
        "--lines",
        "1",
        "--lines",
        "3",
        "--lines",
        "4",
        "--quote",
        "checkout conn-7",
        "--quote",
        "wait timeout",
        "--quote",
        "conn-7 released",
    ]);
    let obs = Case::created(&receipt, "obs-");
    let basis = case.body(&obs)["basis"].clone();
    let passages: Vec<((u64, u64), &str)> = std::iter::once(&basis)
        .chain(basis["more_quotes"].as_array().unwrap())
        .map(|passage| (lines(passage), exact(passage)))
        .collect();
    assert_eq!(
        passages,
        [
            ((1, 1), "checkout conn-7"),
            ((3, 3), "wait timeout"),
            ((4, 4), "conn-7 released")
        ]
    );
    // One --quote within exactly one of several ranges quotes that range;
    // the others quote their whole lines.
    let receipt = case.json(&[
        "observation",
        "add",
        "The timeout came between checkout and release",
        "--source",
        &case.pool,
        "--lines",
        "1",
        "--lines",
        "3",
        "--quote",
        "wait timeout",
    ]);
    let basis = case.body(&Case::created(&receipt, "obs-"))["basis"].clone();
    assert_eq!(exact(&basis), "12:00:01 pool: checkout conn-7 for job 41");
    assert_eq!(exact(&basis["more_quotes"][0]), "wait timeout");
}

#[test]
fn refused_ranges_write_nothing() {
    let case = Case::start();
    let before = case.observations();
    let refused = |tail: &[&str], at: &str, says: &str| {
        let mut argv = vec!["observation", "add", "A reading", "--source", &case.pool];
        argv.extend(tail);
        let (success, out, err) = case.try_run(&argv, None);
        assert!(!success, "{tail:?} was accepted:\n{out}");
        let text = format!("{out}{err}");
        assert!(text.contains(at), "{tail:?}: no {at}:\n{text}");
        assert!(text.contains(says), "{tail:?}: no {says:?}:\n{text}");
    };
    // Overlapping ranges, with the repair.
    refused(
        &["--lines", "1-2", "--lines", "2-3"],
        "--lines",
        "overlap: give each line once. Merge them into one range (--lines 1-3)",
    );
    refused(&["--lines", "3", "--lines", "3"], "--lines", "overlap");
    // One range out of bounds.
    refused(
        &["--lines", "1", "--lines", "9"],
        "--lines",
        "line 9 is past the end: the source has 4 lines (in source",
    );
    refused(&["--lines", "1,9"], "--lines", "line 9 is past the end");
    // A quote in none of the ranges, and several quotes that do not pair.
    refused(
        &["--lines", "1", "--lines", "3", "--quote", "released"],
        "--quote",
        "not within any of the --lines",
    );
    refused(
        &[
            "--lines", "1", "--lines", "3", "--lines", "4", "--quote", "pool", "--quote", "job",
        ],
        "--quote",
        "2 --quote for 3 --lines",
    );
    refused(
        &["--quote", "pool", "--quote", "job"],
        "--quote",
        "Several --quote need --lines",
    );
    // A comma list is accepted (see the equivalence test); a malformed
    // element is refused.
    refused(&["--lines", "1,,4"], "--lines", "empty element");
    refused(&["--lines", "1,"], "--lines", "empty element");
    refused(&["--lines", "1,x"], "--lines", "got \"x\"");
    refused(&["--lines", "1,4-2"], "--lines", "reversed");
    assert_eq!(case.observations(), before);
}

/// The raw request: the core refuses an overlap and an unverifiable entry
/// by its index, and writes nothing.
#[test]
fn raw_requests_are_refused_by_entry() {
    let case = Case::start();
    let envelope: Value = serde_json::from_str(&case.run(&[
        "observation",
        "add",
        "Checkout",
        "--source",
        &case.pool,
        "--lines",
        "1",
        "--print-envelope",
    ]))
    .unwrap();
    let operation = envelope["operations"][0].clone();
    assert_eq!(operation["op"], "observation.add", "{envelope}");
    let basis = &operation["payload"]["basis"];
    let digest = basis["selector"]["artifact_digest"].clone();
    let selector = basis["selector"]["selector"].clone();
    let entry = |start: u64, end: u64, quote: &str| {
        let mut lines = selector.clone();
        lines["start_line"] = json!(start);
        lines["end_line"] = json!(end);
        json!({
            "selector": {"schema_version": "inv.selector.v1", "artifact_digest": digest, "selector": lines},
            "text_quote": {"exact": quote, "prefix": null, "suffix": null},
        })
    };
    let before = case.observations();
    let send = |more: Value| {
        let mut envelope = envelope.clone();
        envelope["command_id"] = json!(format!("more-quotes-{}", more.to_string().len()));
        envelope["operations"][0]["payload"]["basis"]["more_quotes"] = more;
        let bytes = serde_json::to_vec(&envelope).unwrap();
        let (success, out, err) = case.try_run(
            &["record", "--input", "-", "--format", "json"],
            Some(&bytes),
        );
        assert!(!success, "accepted:\n{out}");
        format!("{out}{err}")
    };
    let overlap = send(json!([entry(1, 2, "job 41")]));
    assert!(overlap.contains("OBSERVATION_QUOTES_OVERLAP"), "{overlap}");
    assert!(overlap.contains("/basis/more_quotes/0"), "{overlap}");
    let missing = send(json!([
        entry(3, 3, "wait timeout"),
        entry(4, 4, "no such text")
    ]));
    assert!(
        missing.contains("OBSERVATION_TEXT_QUOTE_NOT_FOUND"),
        "{missing}"
    );
    assert!(
        missing.contains("/basis/more_quotes/1/text_quote"),
        "{missing}"
    );
    // The hint reads that passage's own lines, not the first passage's.
    assert!(missing.contains("lines 4-4"), "{missing}");
    assert!(!missing.contains("lines 1-1"), "{missing}");
    let outside = send(json!([entry(9, 9, "x")]));
    assert!(outside.contains("/basis/more_quotes/0"), "{outside}");
    assert_eq!(case.observations(), before);
}

#[test]
fn a_batch_line_and_a_correction_keep_every_range() {
    let case = Case::start();
    let batch = format!(
        "o1: observation add 'Job 41 held conn-7 from checkout until release' --source {} --lines 1 --lines 4\n",
        case.pool
    );
    let (success, out, err) =
        case.try_run(&["batch", "-", "--format", "json"], Some(batch.as_bytes()));
    assert!(success, "{out}{err}");
    let receipt: Value = serde_json::from_str(&out).unwrap();
    let obs = Case::created(&receipt, "obs-");
    let basis = case.body(&obs)["basis"].clone();
    assert_eq!(lines(&basis), (1, 1));
    assert_eq!(lines(&basis["more_quotes"][0]), (4, 4));
    // A correction without --lines keeps both passages.
    case.run(&[
        "observation",
        "correct",
        &obs,
        "Job 41 held conn-7 until the callback",
        "--reason",
        "Shorter",
    ]);
    let kept = case.body(&obs)["basis"].clone();
    assert_eq!(lines(&kept), (1, 1));
    assert_eq!(lines(&kept["more_quotes"][0]), (4, 4));
    assert_eq!(kept["more_quotes"][0]["text_quote"]["state"], "verified");
    // A new quote without --lines would drop a passage: refused.
    let (success, out, err) = case.try_run(
        &[
            "observation",
            "correct",
            &obs,
            "--quote",
            "conn-7",
            "--reason",
            "r",
        ],
        None,
    );
    assert!(!success, "{out}");
    assert!(
        format!("{out}{err}").contains("quotes 2 passages"),
        "{out}{err}"
    );
    // --lines replaces the passages, in order.
    case.run(&[
        "observation",
        "correct",
        &obs,
        "--lines",
        "2",
        "--lines",
        "4",
        "--quote",
        "awaiting callback",
        "--quote",
        "conn-7 released",
        "--reason",
        "Await, then release",
    ]);
    let corrected = case.body(&obs)["basis"].clone();
    assert_eq!(
        (lines(&corrected), exact(&corrected)),
        ((2, 2), "awaiting callback")
    );
    assert_eq!(exact(&corrected["more_quotes"][0]), "conn-7 released");
}

/// The case of the read-surface tests: a two-range observation and a
/// one-range one, both supporting a conclusion.
fn cited(case: &Case) -> (String, String) {
    let batch = format!(
        "o1: observation add 'Job 41 held conn-7 from checkout until the callback released it' --source {pool} --lines 1 --lines 4\n\
         o2: observation add 'The pool then ran out of connections' --source {pool} --lines 3\n\
         h1: hypothesis add 'The callback wait held the only connection' --falsifier 'A free connection during the wait'\n\
         assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --reason 'The timeout falls inside the held checkout'\n\
         c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 --confirms @h1 --scope 'This log' --caveat 'One job in one log'\n",
        pool = case.pool
    );
    let (success, out, err) =
        case.try_run(&["batch", "-", "--format", "json"], Some(batch.as_bytes()));
    assert!(success, "{out}{err}");
    let receipt: Value = serde_json::from_str(&out).unwrap();
    let label = |name: &str| {
        receipt["items"][name]
            .as_str()
            .map(str::to_owned)
            .unwrap_or_else(|| panic!("{name} in {receipt}"))
    };
    (label("o1"), label("c1"))
}

const LINE_1: &str = "12:00:01 pool: checkout conn-7 for job 41";
const LINE_4: &str = "12:00:45 job 41: callback received, conn-7 released";

#[test]
fn show_explain_brief_and_report_cite_each_range_with_its_quote() {
    let case = Case::start();
    let (obs, conclusion) = cited(&case);
    // show: one cite and one read per range, in order.
    let shown = case.run(&["show", &obs]);
    let first = shown.find("cites \"pool.log\" line 1 (quote verified)");
    let second = shown.find("cites \"pool.log\" line 4 (quote verified)");
    assert!(first.is_some() && second > first, "{shown}");
    assert!(
        shown.contains(&format!("source read {} --lines 4", case.pool)),
        "{shown}"
    );
    let view = case.json(&["show", &obs]);
    assert_eq!(
        view["citation"]["lines"],
        json!({"start": 1, "end": 1}),
        "{view}"
    );
    assert_eq!(view["citation"]["quote"], LINE_1);
    assert_eq!(
        view["more_citations"][0]["lines"],
        json!({"start": 4, "end": 4})
    );
    assert_eq!(view["more_citations"][0]["quote"], LINE_4);
    // explain: each cite under the observation, each with its read.
    let explained = case.run(&["explain", &conclusion]);
    let first = explained.find("cites \"pool.log\" line 1 (quote verified)");
    let second = explained.find("cites \"pool.log\" line 4 (quote verified)");
    assert!(first.is_some() && second > first, "{explained}");
    let explained = case.json(&["explain", &conclusion]);
    let node = explained["nodes"]
        .as_array()
        .unwrap()
        .iter()
        .find(|node| node["id"].as_str() == Some(obs.as_str()))
        .unwrap_or_else(|| panic!("{obs} in {explained}"));
    assert_eq!(
        node["evidence"]["more_cites"][0]["cite"],
        "\"pool.log\" line 4 (quote verified)"
    );
    assert_eq!(
        node["evidence"]["more_passages"][0]["selector"]["selector"]["start_line"],
        4
    );
    // The brief: one cite line per range, and both quotes on the item.
    let brief = case.json(&["brief", "--level", "standard"]);
    let cites: Vec<&str> = brief["citations"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|entry| entry["observation"].as_str() == Some(obs.as_str()))
        .filter_map(|entry| entry["cite"].as_str())
        .collect();
    assert_eq!(
        cites,
        [
            format!("\"pool.log\" line 1 \"{LINE_1}\""),
            format!("\"pool.log\" line 4 \"{LINE_4}\"")
        ],
        "{brief}"
    );
    let text = case.run(&["brief"]);
    assert!(
        text.contains(&format!("\"pool.log\" line 4 \"{LINE_4}\"")),
        "{text}"
    );
    // The report: each range by file and line, then its own quote.
    let report = case.run(&["report"]);
    let evidence = report
        .split("## Evidence")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap_or_else(|| panic!("{report}"));
    let first = evidence.find("`pool.log` line 1, quote verified:");
    let quote_1 = evidence.find(LINE_1);
    let second = evidence.find("And `pool.log` line 4, quote verified:");
    let quote_4 = evidence.find(LINE_4);
    assert!(
        first.is_some() && quote_1 > first && second > quote_1 && quote_4 > second,
        "{evidence}"
    );
}

/// Reader coverage (ADR 0034): the first passage is verified, the second
/// is not. A reader that took the first passage for all of them would
/// apply the default, report a clean receipt, cite one verified quote, or
/// let the observation support a hypothesis.
#[test]
fn every_reader_sees_a_weaker_second_passage() {
    let case = Case::start();
    // "o" is in line 3 more than once: the quote is ambiguous there.
    let receipt = case.json(&[
        "observation",
        "add",
        "Checkout, then a timeout",
        "--source",
        &case.pool,
        "--lines",
        "1",
        "--lines",
        "3",
        "--quote",
        "checkout conn-7",
        "--quote",
        "o",
    ]);
    let obs = Case::created(&receipt, "obs-");
    let checks = &receipt["observation_checks"][0];
    assert_eq!(checks["quote_state"], "verified", "{receipt}");
    assert_eq!(checks["more_quotes"][0]["quote_state"], "ambiguous");
    // The ADR 0027 default needs every passage verified.
    let body = case.body(&obs);
    assert_eq!(body["validity"], "unknown", "{body}");
    assert!(body.get("validity_default").is_none(), "{body}");
    // show and the brief cite the second passage in its own state.
    let view = case.json(&["show", &obs]);
    assert_eq!(view["citation"]["quote_state"], "verified");
    assert_eq!(
        view["more_citations"][0]["quote_state"], "ambiguous",
        "{view}"
    );
    let shown = case.run(&["show", &obs]);
    assert!(shown.contains("found more than once"), "{shown}");
    // Judged valid by hand, it still has no diagnostic force: the gate
    // reads every passage.
    case.run(&[
        "observation",
        "correct",
        &obs,
        "--validity",
        "valid",
        "--reason",
        "Checked by hand",
    ]);
    let hypothesis = Case::created(
        &case.json(&[
            "hypothesis",
            "add",
            "The callback wait held the only connection",
            "--falsifier",
            "A free connection during the wait",
        ]),
        "hyp-",
    );
    let (success, out, err) = case.try_run(
        &[
            "assessment",
            "add",
            &hypothesis,
            "--relation",
            "supports",
            "--evidence",
            &obs,
            "--reason",
            "The timeout falls inside the checkout",
        ],
        None,
    );
    assert!(!success, "{out}");
    assert!(
        format!("{out}{err}").contains("its text quote is not verified"),
        "{out}{err}"
    );
}

/// The fixture report: a before/after observation cites line 2 and line 5
/// of `bench.log`, each with its quote.
#[test]
fn fixture_report_shows_the_before_and_after_quotes() {
    let case = Case::start();
    let batch = format!(
        "o1: observation add 'p99 fell from 840 ms to 210 ms when the pool grew from 4 to 16' --source {bench} --lines 2 --lines 5 --quote 'before: p99 840 ms' --quote 'after: p99 210 ms'\n\
         h1: hypothesis add 'A pool of 4 queued the checkouts' --falsifier 'No change in p99 with a larger pool'\n\
         assessment add @h1 --relation supports --evidence @o1 --reason 'p99 fell by three quarters with only the pool changed'\n\
         c1: conclusion add 'The small pool queued the checkouts' --support @o1 --confirms @h1 --scope 'This benchmark' --caveat 'One run each'\n",
        bench = case.bench
    );
    let (success, out, err) = case.try_run(&["batch", "-"], Some(batch.as_bytes()));
    assert!(success, "{out}{err}");
    let report = case.run(&["report"]);
    let evidence = report
        .split("## Evidence")
        .nth(1)
        .and_then(|rest| rest.split("\n## ").next())
        .unwrap_or_else(|| panic!("{report}"));
    let evidence = format!("## Evidence{evidence}\n");
    let golden = PathBuf::from(env!("CARGO_MANIFEST_DIR"))
        .join("../../fixtures/report-goldens/more-quotes/evidence.md");
    if std::env::var_os(BLESS).is_some() {
        fs::create_dir_all(golden.parent().unwrap()).unwrap();
        fs::write(&golden, &evidence).unwrap();
    }
    let expected = fs::read_to_string(&golden).unwrap_or_default();
    assert_eq!(
        evidence, expected,
        "the before/after evidence changed; check it, then rerun with {BLESS}=1"
    );
    assert!(
        evidence.contains("`bench.log` line 2, quote verified:"),
        "{evidence}"
    );
    assert!(evidence.contains("before: p99 840 ms"), "{evidence}");
    assert!(
        evidence.contains("And `bench.log` line 5, quote verified:"),
        "{evidence}"
    );
    assert!(evidence.contains("after: p99 210 ms"), "{evidence}");
}

/// bn-306e: the event schema pins every quote of an observation to one
/// source (a `more_quotes` entry has no artifact of its own), so a second
/// `--source` is refused with the split as the repair, by the single command
/// and by a batch line, and writes nothing. The two-observation split the
/// repair names is accepted.
#[test]
fn a_second_source_is_refused_with_the_split_and_writes_nothing() {
    let case = Case::start();
    let before = case.observations();
    let (success, out, err) = case.try_run(
        &[
            "observation",
            "add",
            "Pool timed out, then p99 fell",
            "--source",
            &case.pool,
            "--lines",
            "3",
            "--source",
            &case.bench,
            "--lines",
            "5",
        ],
        None,
    );
    assert!(!success, "{out}");
    let text = format!("{out}{err}");
    assert!(text.contains("--source was given 2 times"), "{text}");
    assert!(text.contains("one observation per source"), "{text}");
    assert!(!text.contains("cannot be used multiple times"), "{text}");
    let batch = format!(
        "o1: observation add 'Pool timed out, then p99 fell' --source {} --lines 3 --source {} --lines 5\n",
        case.pool, case.bench
    );
    let (success, out, err) =
        case.try_run(&["batch", "-", "--format", "json"], Some(batch.as_bytes()));
    assert!(!success, "{out}");
    let text = format!("{out}{err}");
    assert!(text.contains("--source was given 2 times"), "{text}");
    assert_eq!(case.observations(), before);
    // The repair: one observation per source.
    let split = format!(
        "o1: observation add 'The pool timed out' --source {} --lines 3\n\
         o2: observation add 'p99 fell to 210 ms' --source {} --lines 5\n",
        case.pool, case.bench
    );
    let (success, out, err) =
        case.try_run(&["batch", "-", "--format", "json"], Some(split.as_bytes()));
    assert!(success, "{out}{err}");
    assert_eq!(case.observations(), before + 2);
}

/// bn-jps1: `--lines 1,4` and `--lines 2-3,4` are sugar for repeating the
/// flag: the recorded passages are the same, for the command and a batch line.
#[test]
fn a_comma_list_of_lines_records_what_the_repeated_flag_records() {
    let case = Case::start();
    let record = |tail: &[&str]| -> Value {
        let mut argv = vec!["observation", "add", "A reading", "--source", &case.pool];
        argv.extend(tail);
        let receipt = case.json(&argv);
        case.body(&Case::created(&receipt, "obs-"))["basis"].clone()
    };
    let quotes = |basis: &Value| -> Vec<((u64, u64), String)> {
        std::iter::once(basis)
            .chain(basis["more_quotes"].as_array().unwrap())
            .map(|passage| (lines(passage), exact(passage).to_owned()))
            .collect()
    };
    for (list, repeated) in [
        ("4,1", vec!["--lines", "4", "--lines", "1"]),
        ("1-2,4", vec!["--lines", "1-2", "--lines", "4"]),
        (
            "1, 3,4",
            vec!["--lines", "1", "--lines", "3", "--lines", "4"],
        ),
    ] {
        let comma = quotes(&record(&["--lines", list]));
        assert_eq!(comma, quotes(&record(&repeated)), "{list}");
        assert!(comma.len() > 1, "{list}");
    }
    // A batch line takes the same list.
    let batch = format!(
        "o1: observation add 'A reading' --source {} --lines 1-2,4\n",
        case.pool
    );
    let (success, out, err) =
        case.try_run(&["batch", "-", "--format", "json"], Some(batch.as_bytes()));
    assert!(success, "{out}{err}");
    let receipt: Value = serde_json::from_str(&out).unwrap();
    let basis = case.body(&Case::created(&receipt, "obs-"))["basis"].clone();
    assert_eq!(
        quotes(&basis),
        quotes(&record(&["--lines", "1-2", "--lines", "4"]))
    );
}
