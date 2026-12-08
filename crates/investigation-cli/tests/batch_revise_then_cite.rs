//! bn-12ia: in a `batch`, a line after one that revises a record must bind
//! that record at the revision the revising line writes, not the revision it
//! had before the batch. Three bugs of one class: bn-7u50 (a note), bn-1eqd
//! (case close, pause, reopen) and bn-1bqk (measurement assess).
//!
//! The table below runs, for every operation that revises an existing
//! record, one batch: the revising line, then lines that cite or bind that
//! record. The batch must commit and each citing record must read `current`
//! afterwards. A guard test fails when an operation that revises a record is
//! missing from the table.

use std::{
    collections::BTreeSet,
    io::Write as _,
    path::Path,
    process::{Command, Stdio},
};

use serde_json::Value;

const ACTOR: &str = "agent:investigator";

const LOG: &str = "\
latency 30 ms
latency 31 ms
pool timed out
";

/// One revising operation and what follows it in one batch.
struct Row {
    /// The catalog operation the `revise` line writes.
    op: &'static str,
    /// Lines of a batch that commit before the test batch, for records the
    /// row needs beyond the base case.
    setup: &'static str,
    /// The line that revises an existing record.
    revise: &'static str,
    /// Lines after it that cite or bind the record it revised. Each is
    /// labelled `xN:`; the record it creates must read `current`.
    cites: &'static str,
}

/// Placeholders in a row: `{src}` the Source, `{case}` the case, `{q}` the
/// case's question.
const ROWS: &[Row] = &[
    Row {
        op: "observation.correct",
        setup: "",
        revise: "observation correct @o1 'Latency was 30 ms at p50' --reason 'Name the percentile'",
        cites: "\
x1: assessment add @h2 --relation supports --evidence @o1 --reason 'Reads were slow' --rival-expectation @h1:not_assessed:'No cache data'
x2: note add 'Corrected before it was cited' --on @o1
x3: conclusion add 'Latency was 30 ms at p50' --support @o1 --scope 'This run only'
",
    },
    Row {
        op: "observation.retract",
        setup: "",
        revise: "observation retract @o2 --reason 'The line is from another run'",
        cites: "x1: note add 'Retracted in this batch' --on @o2\n",
    },
    Row {
        op: "measurement.assess",
        setup: "",
        revise: "measurement assess @o2 --validity valid --reason 'Recorder is calibrated' --check 'Compared with the wall clock'",
        cites: "\
x1: assessment add @h2 --relation supports --evidence @o2 --reason 'Reads were slow' --rival-expectation @h1:not_assessed:'No cache data'
x2: conclusion add 'Latency was 31 ms' --support @o2 --scope 'This run only'
x3: note add 'Assessed in this batch' --on @o2
",
    },
    Row {
        op: "hypothesis.amend",
        setup: "",
        revise: "hypothesis amend @h2 --reason 'Narrow it' --statement 'The disk is slow under load'",
        cites: "\
x1: assessment add @h2 --relation supports --evidence @o2 --reason 'Reads were slow' --rival-expectation @h1:not_assessed:'No cache data'
x2: note add 'Amended in this batch' --on @h2
",
    },
    Row {
        op: "hypothesis.disposition",
        setup: "",
        revise: "hypothesis dispose @h2 --lifecycle rejected_within_scope --reason 'Reads were slow on a warm disk too' --evidence @o2",
        cites: "x1: note add 'Disposed in this batch' --on @h2\n",
    },
    Row {
        op: "option.amend",
        setup: "",
        revise: "option amend @p2 --reason 'Say what it costs' --description 'Option B, larger'",
        cites: "\
x1: option compare @p2 --criterion @k1 --outcome meets --reason 'Fast enough' --evidence @o1
x2: note add 'Amended in this batch' --on @p2
",
    },
    Row {
        op: "option.disposition",
        setup: "",
        revise: "option dispose @p2 --lifecycle eligible --reason 'Meets the criterion'",
        cites: "\
x1: option compare @p2 --criterion @k1 --outcome meets --reason 'Fast enough' --evidence @o1
x2: note add 'Disposed in this batch' --on @p2
",
    },
    Row {
        op: "assessment.retract",
        setup: "",
        revise: "assessment retract @a1 --reason 'It weighed the wrong line'",
        cites: "x1: note add 'Retracted in this batch' --on @a1\n",
    },
    Row {
        op: "assessment.supersede",
        setup: "",
        revise: "assessment supersede @a1 --relation supports --evidence @o2 --reason 'The second line shows it' --rival-expectation @h2:not_assessed:'No disk data'",
        cites: "x1: note add 'Superseded in this batch' --on @a1\n",
    },
    Row {
        op: "conclusion.amend",
        setup: "",
        revise: "conclusion amend @c1 --reason 'Narrow it' --statement 'The cache is cold on first read'",
        cites: "\
x1: note add 'Amended in this batch' --on @c1
x2: objection raise @c1 'Only one run' --scope 'Scope' --severity material --would-settle 'A second run'
",
    },
    Row {
        op: "comparison.revise",
        setup: "",
        revise: "comparison revise @cmp1 --reason 'It misses' --outcome fails",
        cites: "x1: note add 'Revised in this batch' --on @cmp1\n",
    },
    Row {
        op: "conclusion.request_review",
        setup: "",
        revise: "conclusion request-review @c1",
        cites: "\
x1: note add 'Sent for review in this batch' --on @c1
",
    },
    Row {
        op: "conclusion.validate",
        setup: "\
conclusion request-review @c1
v1: review submit @c1 --verdict supports --method 'Re-read the log' --isolation same_session_self_review
",
        revise: "conclusion validate @c1 --review @v1",
        cites: "x1: note add 'Validated in this batch' --on @c1\n",
    },
    Row {
        op: "conclusion.disposition",
        setup: "",
        revise: "conclusion retract @c1 --reason 'Nothing supports it'",
        cites: "x1: note add 'Retracted in this batch' --on @c1\n",
    },
    Row {
        op: "conclusion.disposition",
        setup: "c2: conclusion add 'The disk is slow' --support @o2 --scope 'This run only'\n",
        revise: "conclusion supersede @c1 --by @c2 --reason 'The later answer names the disk'",
        cites: "x1: note add 'Superseded in this batch' --on @c1\n",
    },
    Row {
        op: "decision.accept",
        setup: "\
option dispose @p1 --lifecycle eligible --reason 'Meets the criterion'
comparison revise @cmp1 --reason 'Pin the eligible option' --outcome meets
d1: decision propose @p1 --consequence 'Use A' --reopen-trigger 'A is slow' --alternative @p2
v1: review submit @d1 --verdict supports --method 'Re-read the comparison' --isolation same_session_self_review
",
        revise: "decision accept @d1 --review @v1",
        cites: "x1: note add 'Accepted in this batch' --on @d1\n",
    },
    Row {
        op: "source.withdraw",
        setup: "",
        revise: "source withdraw {src} --category other --reason 'Wrong run'",
        cites: "x1: note add 'Withdrawn in this batch' --on {src}\n",
    },
    Row {
        op: "question.resolve",
        setup: "",
        revise: "question resolve {q} --answer 'The cache is cold' --evidence @c1",
        cites: "x1: note add 'Resolved in this batch' --on {q}\n",
    },
    Row {
        op: "objection.resolve",
        setup: "b1: objection raise @c1 'Only one run' --scope 'Scope' --severity material --would-settle 'A second run'\n",
        revise: "objection resolve @b1 --reason 'A second run agrees' --evidence @o2",
        cites: "x1: note add 'Resolved in this batch' --on @b1\n",
    },
    Row {
        op: "objection.withdraw",
        setup: "b1: objection raise @c1 'Only one run' --scope 'Scope' --severity material --would-settle 'A second run'\n",
        revise: "objection withdraw @b1 --reason 'It no longer applies'",
        cites: "x1: note add 'Withdrawn in this batch' --on @b1\n",
    },
    Row {
        op: "case.pause",
        setup: "",
        revise: "case pause --reason 'Waiting for a log'",
        cites: "x1: note add 'Paused in this batch' --on {case}\n",
    },
    Row {
        op: "case.reopen",
        setup: "case pause --reason 'Waiting for a log'\n",
        revise: "case reopen --reason 'The log arrived'",
        cites: "x1: note add 'Reopened in this batch' --on {case}\n",
    },
    Row {
        op: "case.close",
        setup: "",
        revise: "case close --outcome inconclusive --reason 'No more evidence' --retrospective-waived 'One-file case'",
        cites: "x1: note add 'Closed in this batch' --on {case}\n",
    },
    Row {
        op: "case.close",
        setup: "\
conclusion request-review @c1
v1: review submit @c1 --verdict supports --method 'Re-read the log' --isolation same_session_self_review
conclusion validate @c1 --review @v1
r1: retrospective record --method 'Log tracing' --worked 'Read the log' --none-misled 'Every step held' --costs 'One hour' --no-lesson-reason 'Nothing transfers'
",
        revise: "case close --outcome answered --answer 'The cache is cold' --reason 'Answered' --retrospective-ref @r1",
        cites: "x1: note add 'Resolved in this batch' --on {q}\n",
    },
    Row {
        op: "review.submit",
        setup: "\
conclusion request-review @c1
v1: review submit @c1 --verdict supports --method 'Re-read the log' --isolation same_session_self_review
",
        revise: "v2: review submit @c1 --verdict supports --method 'Re-read it again' --isolation same_session_self_review --supersedes @v1",
        cites: "x1: note add 'Superseded in this batch' --on @v1\n",
    },
];

/// A second change to the case in one batch is refused by design: the
/// transaction pins the case at one revision (bn-1eqd).
const SECOND_CASE_CHANGE: &[(&str, &str, &str)] = &[
    (
        "case.reopen",
        "case pause --reason 'Waiting for a log'",
        "case reopen --reason 'The log arrived'",
    ),
    (
        "case.pause",
        "case reopen --reason 'The log arrived'",
        "case pause --reason 'Waiting again'",
    ),
    (
        "case.close",
        "case pause --reason 'Waiting for a log'",
        "case close --outcome inconclusive --reason 'No more evidence' --retrospective-waived 'One-file case'",
    ),
];

/// Operations that create a record, or only name existing records without
/// writing a new revision of them: nothing to revise-then-cite.
///
/// `review.submit` is here though `--supersedes` names an earlier review
/// (bn-1pwe): the new review records the link and the earlier review reads
/// superseded by derivation, so it gains no revision. The `review.submit` row
/// above still proves a note on the superseded review stays current.
const NOT_REVISING: &[&str] = &[
    "observation.add",
    "annotation.add",
    "hypothesis.create",
    "option.create",
    "criterion.create",
    "comparison.add",
    "assessment.add",
    "conclusion.create",
    "question.create",
    "decision.propose",
    "objection.raise",
    "retrospective.record",
    "review.submit",
    "case.create",
];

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
        child
            .stdin
            .take()
            .unwrap()
            .write_all(text.as_bytes())
            .unwrap();
    }
    let output = child.wait_with_output().unwrap();
    (
        output.status.code().unwrap_or(-1),
        String::from_utf8(output.stdout).unwrap(),
        String::from_utf8(output.stderr).unwrap(),
    )
}

/// `args` in the case workspace, as JSON; asserts exit 0.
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

/// One batch: exit code, combined output and the JSON receipt if it printed
/// one.
fn batch(cwd: &Path, lines: &str) -> (i32, String, Option<Value>) {
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "--workspace",
            "casework",
            "--actor",
            ACTOR,
            "--format",
            "json",
            "batch",
            "-",
        ],
        Some(lines),
    );
    let receipt = serde_json::from_str(&stdout).ok();
    (code, format!("{stdout}\n{stderr}"), receipt)
}

/// What a refused or partial batch says, without the receipt's bulk.
fn brief(out: &str) -> String {
    let Some(receipt) = out
        .split("\n\ncommand_id")
        .next()
        .and_then(|json| serde_json::from_str::<Value>(json.trim()).ok())
    else {
        return out.to_owned();
    };
    format!("{} {}", receipt["error"]["message"], receipt["warnings"])
}

/// The names a row's placeholders stand for.
struct Names {
    src: String,
    case: String,
    question: String,
}

impl Names {
    fn fill(&self, text: &str) -> String {
        text.replace("{src}", &self.src)
            .replace("{case}", &self.case)
            .replace("{q}", &self.question)
    }
}

/// The base case every row starts from: one Source with three lines, two
/// observations, two hypotheses, an assessment, a conclusion, a criterion,
/// two options and a comparison.
fn base_case(cwd: &Path) -> Names {
    std::fs::write(cwd.join("run.log"), LOG).unwrap();
    let (code, stdout, stderr) = run(
        cwd,
        &[
            "start",
            "Why was latency high?",
            "--attach",
            "./run.log",
            "--actor",
            ACTOR,
        ],
        None,
    );
    assert_eq!(code, 0, "{stdout}\n{stderr}");
    let sources = json_of(cwd, &["source", "list"]);
    let src = sources["sources"][0]["id"].as_str().unwrap().to_owned();
    let cases = json_of(cwd, &["case", "list"]);
    let case = cases["cases"][0]["id"]
        .as_str()
        .or_else(|| cases["records"][0]["id"].as_str())
        .unwrap_or_else(|| panic!("{cases}"))
        .to_owned();
    let mut names = Names {
        src,
        case,
        question: String::new(),
    };
    let (code, out, _) = batch(
        cwd,
        &names.fill(
            "\
o1: observation add 'Latency was 30 ms' --source {src} --lines 1
o2: observation add 'Latency was 31 ms' --source {src} --lines 2
h1: hypothesis add 'The cache is cold' --falsifier 'A warm cache is also slow'
h2: hypothesis add 'The disk is slow' --rival @h1
a1: assessment add @h1 --relation supports --evidence @o1 --reason 'Cold reads are slow' --rival-expectation @h2:not_assessed:'No disk data'
c1: conclusion add 'The cache is cold' --support @o1 --scope 'This run only' --caveat 'One run'
k1: option criterion 'Speed' --kind soft
p1: option add 'Option A'
p2: option add 'Option B'
cmp1: option compare @p1 --criterion @k1 --outcome meets --reason 'Fast enough' --evidence @o1
",
        ),
    );
    assert_eq!(code, 0, "{out}");
    // The hypotheses queue the case's question.
    let questions = json_of(cwd, &["question", "list"]);
    names.question = questions["records"][0]["id"].as_str().unwrap().to_owned();
    names
}

/// The effective freshness of `id`, as `show --depth full` reports it.
fn freshness(cwd: &Path, id: &str) -> String {
    let shown = json_of(cwd, &["show", id, "--depth", "full"]);
    shown["freshness"]["effective"]
        .as_str()
        .unwrap_or_else(|| panic!("{id} has no effective freshness: {shown}"))
        .to_owned()
}

/// The ID of the item a receipt labels `label`.
fn item(receipt: &Value, label: &str) -> String {
    receipt["items"][label]
        .as_str()
        .unwrap_or_else(|| panic!("no @{label} in {receipt}"))
        .to_owned()
}

/// Runs one row in a fresh case; what went wrong, if anything.
fn check_row(row: &Row) -> Vec<String> {
    let mut failures = Vec::new();
    let dir = tempfile::tempdir().unwrap();
    let cwd = dir.path();
    let names = base_case(cwd);
    if !row.setup.is_empty() {
        let (code, out, _) = batch(cwd, &names.fill(row.setup));
        if code != 0 {
            failures.push(format!("{}: setup exit {code}\n{}", row.op, brief(&out)));
            return failures;
        }
    }
    let lines = names.fill(&format!("{}\n{}", row.revise, row.cites));
    let (code, out, receipt) = batch(cwd, &lines);
    if code != 0 {
        failures.push(format!("{}: exit {code}\n{lines}\n{}", row.op, brief(&out)));
        return failures;
    }
    let receipt = receipt.unwrap_or_else(|| panic!("{}: {out}", row.op));
    for label in row
        .cites
        .lines()
        .filter_map(|line| line.split_once(": ").map(|(label, _)| label))
        .filter(|label| label.starts_with('x'))
    {
        let id = item(&receipt, label);
        let effective = freshness(cwd, &id);
        if effective != "current" {
            failures.push(format!(
                "{}: @{label} ({id}) is {effective}, not current\n{lines}",
                row.op
            ));
        }
    }
    failures
}

#[test]
fn a_line_after_a_revising_line_binds_the_revised_record_at_its_new_revision() {
    let failures: Vec<String> = std::thread::scope(|scope| {
        let handles: Vec<_> = ROWS
            .iter()
            .map(|row| scope.spawn(|| check_row(row)))
            .collect();
        handles
            .into_iter()
            .flat_map(|handle| handle.join().unwrap())
            .collect()
    });
    assert!(failures.is_empty(), "{}", failures.join("\n---\n"));
}

#[test]
fn a_second_change_to_the_case_in_one_batch_is_refused_by_line() {
    for (op, first, second) in SECOND_CASE_CHANGE {
        let dir = tempfile::tempdir().unwrap();
        let cwd = dir.path();
        let names = base_case(cwd);
        if *first == "case reopen --reason 'The log arrived'" {
            let (code, out, _) = batch(cwd, "case pause --reason 'Waiting for a log'\n");
            assert_eq!(code, 0, "{op}: {out}");
        }
        let (code, out, _) = batch(
            cwd,
            &names.fill(&format!(
                "{first}\nx1: note add 'Between the changes' --on {{case}}\n{second}\n"
            )),
        );
        assert_eq!(code, 8, "{op}: {out}");
        assert!(
            out.contains("Line 3") && out.contains("changes the case again"),
            "{op}: {out}"
        );
    }
}

/// The operations `REVISES` names, read from the source so a new entry
/// cannot be added without a row.
fn revises_in_source() -> BTreeSet<String> {
    let source = include_str!("../src/shortcuts.rs");
    let start = source
        .find("pub(crate) const REVISES: &[&str] = &[")
        .expect("the REVISES list");
    let list = &source[start..];
    let list = &list[..list.find("];").expect("the end of REVISES")];
    list.split('"')
        .skip(1)
        .step_by(2)
        .map(str::to_owned)
        .collect()
}

#[test]
fn every_operation_that_revises_a_record_has_a_revise_then_cite_row() {
    let covered: BTreeSet<String> = ROWS.iter().map(|row| row.op.to_owned()).collect();
    let revises = revises_in_source();
    assert!(revises.len() > 10, "{revises:?}");
    let missing: Vec<_> = revises.difference(&covered).collect();
    assert!(
        missing.is_empty(),
        "REVISES names operations with no row in tests/batch_revise_then_cite.rs: {missing:?}"
    );

    // Every operation a batch line can write is a row, creates a record, or
    // is listed as one that revises nothing. A new command lands in one of
    // them on purpose.
    let mut unclassified = Vec::new();
    for shortcut in investigation_core::catalog::shortcuts() {
        let investigation_core::catalog::ShortcutTarget::Operation(operation) = shortcut.target
        else {
            continue;
        };
        if !covered.contains(operation) && !NOT_REVISING.contains(&operation) {
            unclassified.push(operation);
        }
    }
    assert!(
        unclassified.is_empty(),
        "batch operations neither in ROWS nor NOT_REVISING; if one writes a new revision of an \
         existing record, add a row: {unclassified:?}"
    );

    // A row names a real operation, and one the list does not hide in both.
    for operation in NOT_REVISING {
        assert!(
            !revises.contains(*operation),
            "{operation} is in REVISES and in NOT_REVISING"
        );
    }
}
