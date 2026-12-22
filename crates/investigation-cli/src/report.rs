//! `report`: print the report of the current case for the person the agent
//! answers to (bn-3hne).
//!
//! It runs the pipeline of `export` for one report kind and prints the main
//! file, byte for byte what `export` would write for the same snapshot, kind
//! and audience. It writes nothing into the workspace: no export directory
//! and no retention pin, so it works under `--read-only`. `--out FILE`
//! writes the report to a new file instead.
//!
//! The status (Final, or the draft banner) comes from the plan, which the
//! kind worded from the finishing steps on the pinned snapshot; `export`
//! prints the same lines. Text output puts the chosen kind, the status and
//! any review routes on stderr, so stdout holds the report alone.

use std::{
    collections::BTreeSet,
    fmt::Write as _,
    fs,
    io::{self, Write as _},
    path::{Component, Path, PathBuf},
};

use investigation_core::{
    identity::{Id, Kind},
    wire::{Digest, ErrorCode, Failure},
};
use investigation_render::export::{
    self, ExportSnapshot, KindSpec, Pin, ReportState, plan_report, source::read_retained,
    without_appendix,
};
use investigation_store::Store;
use serde_json::{Value, json};

use crate::{
    Format, Global, Output,
    export::{
        AudienceArg, final_, not_final, plan_failure, refuse_workspace_internals, replaced_warning,
        required_digests, review_routes, status_lines,
    },
    selection::{select_case, workspace_argv},
    snapshot::{SnapshotArgs, pin_argv},
};

/// The report kinds `--kind` chooses among.
#[derive(Clone, Copy, Debug, PartialEq, Eq, clap::ValueEnum)]
pub(crate) enum KindArg {
    /// By what the case records: decision, then analysis, then case.
    Auto,
    /// case-report: the answer first, with its evidence and rivals.
    Case,
    /// analysis-report: findings with their measurements.
    Analysis,
    /// decision-record: the choice, its options and criteria.
    Decision,
}

/// `report draft` (bn-2u2h), `report check` (bn-1fr8), `report submit` and
/// `report request-review` (bn-2gmb); `report` alone prints the generated
/// report.
#[derive(clap::Subcommand)]
pub(crate) enum Command {
    /// Print the material of a report you write: status, answers, quotes, rivals, caveats and slots.
    #[command(after_help = crate::report_draft::AFTER_HELP)]
    Draft(crate::report_draft::Args),
    /// Trace one conclusion's recorded support, contrary assessments and open rivals.
    #[command(after_help = crate::report_evidence::AFTER_HELP)]
    Evidence(crate::report_evidence::Args),
    /// Check a report you wrote against the case: citations, quotes, status, answers and rivals.
    #[command(after_help = crate::report_check::AFTER_HELP)]
    Check(crate::report_check::Args),
    /// Record a report the check passes as the case's report for the audience; a new submit is a new revision.
    #[command(visible_alias = "publish", after_help = crate::report_submit::SUBMIT_AFTER_HELP)]
    Submit(crate::report_submit::SubmitArgs),
    /// Ask for a review of a submitted report.
    #[command(after_help = crate::report_submit::REQUEST_REVIEW_AFTER_HELP)]
    RequestReview(crate::report_submit::RequestReviewArgs),
}

#[derive(clap::Args)]
pub(crate) struct Args {
    #[command(subcommand)]
    command: Option<Command>,
    /// Write the report to FILE, a new file outside the workspace's state, instead of stdout.
    #[arg(long, value_name = "FILE")]
    out: Option<PathBuf>,
    /// Which report: auto chooses by what the case records and says which on stderr.
    #[arg(long, value_enum, value_name = "KIND", default_value = "auto")]
    kind: KindArg,
    /// Who the report is for; public remaps IDs, as export does.
    #[arg(long, value_enum, value_name = "AUDIENCE", default_value = "internal")]
    audience: AudienceArg,
    /// Fail with the steps left instead of printing a draft: the case must be final.
    #[arg(long)]
    require_final: bool,
    /// Leave out the appendix of records and verification.
    #[arg(long)]
    no_appendix: bool,
    #[command(flatten)]
    snapshot: SnapshotArgs,
}

/// `report --help` text after the options.
pub(crate) const AFTER_HELP: &str = "\
For the short report a human reads in the viewer, use report draft, write
the Summary and findings, then run report check and report submit.
Use report evidence CONCLUSION to read the records behind a finding.

Prints the report of the current case for the person the agent answers to:
what was found, how far it holds and what is still open, in Markdown on
stdout. It writes nothing into the workspace, so it also runs with
--read-only. To hand the case to a successor agent or a reviewer instead,
use brief, which is bounded and lists records by ID.

--kind auto (the default) chooses by what the case records: decision-record
when a decision is accepted or comparisons weigh two or more options;
analysis-report for a measurement study, where a frozen plan sets an
equivalence margin or observations carry measurement-validity judgments;
case-report otherwise, such as for an explanation tested by runs. The chosen
kind and why are named on stderr; --kind case, analysis or decision chooses
one.

A closed case reads Final when each answer is validated and current with no
open objection and the submitted report is not a Draft; a closed case that
is not says why. Any other case is a draft: the report opens with the steps
that stand between it and a final answer, and text output repeats them on
stderr, with the review routes when the answer still needs a review.
--require-final refuses a draft, as export --require-final does, and prints
nothing else.

The bytes are those export writes for the same snapshot, kind and audience.
stdout shows control characters escaped, as every text output does; --out
FILE writes the exact bytes to a new file and never overwrites one. To keep a
copy that can be verified, with export-manifest.json, use export; the
appendix's last line names the command. --no-appendix leaves the appendix
out. --audience public remaps record IDs, as export does. --format json
returns the report, its status lines, the snapshot and the kind.

Examples:
  investigation report
  investigation report --require-final --out ./report.md
  investigation report --kind decision --no-appendix
  investigation report --audience public --snapshot 12

Share the report yourself. For a copy that can be verified:
Next: investigation export --kind case-report --audience internal";

/// The kind `auto` chooses, with why, from the records of the pinned case,
/// never its mode (bn-3hne):
/// - decision-record: a decision is accepted, or comparisons weigh two or
///   more options against criteria;
/// - analysis-report: the case is a measurement study: a frozen plan sets
///   an equivalence margin, or an observation carries a measurement-validity
///   judgment (`measurement.assess`);
/// - case-report: anything else, such as an explanation tested by runs.
fn auto_kind(snapshot: &ExportSnapshot, case: Id) -> (&'static str, &'static str) {
    let state = snapshot.case().state();
    let of_case = |kind: Kind| {
        state
            .records_of_kind(kind)
            .filter(move |record| record.header.case_id == case)
    };
    if of_case(Kind::Decision)
        .any(|decision| decision.body.get("lifecycle").and_then(Value::as_str) == Some("accepted"))
    {
        return ("decision-record", "a decision is accepted");
    }
    let compared: BTreeSet<&str> = of_case(Kind::Comparison)
        .filter_map(|comparison| comparison.body.pointer("/option_ref/id")?.as_str())
        .collect();
    if compared.len() >= 2 {
        return (
            "decision-record",
            "comparisons weigh two or more options against criteria",
        );
    }
    let margin = of_case(Kind::Inquiry).any(|plan| {
        plan.body.get("lifecycle").and_then(Value::as_str) == Some("frozen")
            && plan.body.get("equivalence").is_some_and(Value::is_object)
    });
    if margin {
        return (
            "analysis-report",
            "it is a measurement study: a frozen plan sets an equivalence margin",
        );
    }
    let judged = of_case(Kind::Observation).any(|observation| {
        observation
            .body
            .pointer("/measurement_assessment/judgments")
            .and_then(Value::as_array)
            .is_some_and(|judgments| !judgments.is_empty())
    });
    if judged {
        return (
            "analysis-report",
            "it is a measurement study: observations carry measurement-validity judgments",
        );
    }
    (
        "case-report",
        "no decision is accepted, no two options are compared, and no frozen equivalence \
         margin or measurement-validity judgment marks a measurement study",
    )
}

pub(crate) fn run(
    store: &mut Store,
    global: &Global,
    args: Args,
    format: Format,
) -> Result<Output, Failure> {
    match args.command {
        Some(Command::Check(check)) => return crate::report_check::run(store, global, check),
        Some(Command::Draft(draft)) => {
            return crate::report_draft::run(store, global, draft, format);
        }
        Some(Command::Evidence(evidence)) => {
            return crate::report_evidence::run(store, global, evidence);
        }
        Some(Command::Submit(submit)) => {
            return crate::report_submit::submit(store, global, submit);
        }
        Some(Command::RequestReview(request)) => {
            return crate::report_submit::request_review(store, global, request);
        }
        None => {}
    }
    let case = select_case(store, global.case.as_deref())?;
    let mut prefix = workspace_argv(store.workspace());
    prefix.extend(["--case".into(), case.to_string()]);
    let audience = args.audience.audience();
    let head_hash = args
        .snapshot
        .head_hash
        .as_deref()
        .map(str::parse::<Digest>)
        .transpose()
        .map_err(|error| Failure::new(ErrorCode::InvalidInput, error).at("--head-hash"))?;
    let pin = Pin {
        sequence: args.snapshot.snapshot,
        head_hash,
    };
    let retry = |kind: &str| {
        let mut argv = prefix.clone();
        argv.extend(["report".into(), "--kind".into(), kind.into()]);
        argv.extend(["--audience".into(), audience.as_str().into()]);
        if let Some(sequence) = args.snapshot.snapshot {
            argv.extend(["--snapshot".into(), sequence.to_string()]);
        }
        if let Some(hash) = &args.snapshot.head_hash {
            argv.extend(["--head-hash".into(), hash.clone()]);
        }
        argv.extend(["--format".into(), "json".into()]);
        argv
    };
    let snapshot = ExportSnapshot::read(store, case, &pin)
        .map_err(|failure| failure.with_argv(retry("auto")))?;
    let (name, why) = match args.kind {
        KindArg::Auto => auto_kind(&snapshot, case),
        KindArg::Case => ("case-report", "--kind case"),
        KindArg::Analysis => ("analysis-report", "--kind analysis"),
        KindArg::Decision => ("decision-record", "--kind decision"),
    };
    let short = name.split('-').next().unwrap_or(name);
    let spec: &'static KindSpec = export::kind(name).expect("the report kinds are registered");
    // A read pins nothing: a blob reclaimed between the snapshot and this
    // read fails the digest check, and the retry reads again.
    let digests = required_digests(spec, &snapshot, audience);
    let retained =
        read_retained(store, &digests).map_err(|failure| failure.with_argv(retry(short)))?;
    // Only the main file is printed, so the copies beside it are left out.
    let plan = plan_report(spec, &snapshot, audience, &retained).map_err(plan_failure)?;
    let banner = status_lines(&plan);
    let draft = !final_(&plan, &snapshot, case);
    let routes = if draft {
        review_routes(&snapshot, &prefix, case, global)
    } else {
        Vec::new()
    };
    if args.require_final && draft {
        return Err(not_final("report", &banner, &routes).with_argv(retry(short)));
    }
    let main = format!("{name}.md");
    let entry = plan
        .files()
        .entry(&main)
        .expect("a report kind plans its main file");
    let bytes = if args.no_appendix {
        without_appendix(entry.content())
    } else {
        entry.content()
    };
    let shown = args
        .out
        .as_deref()
        .map(|file| write_new(store, file, bytes))
        .transpose()?;
    let report = String::from_utf8_lossy(bytes).into_owned();

    let kind_line = format!("Kind: {name}, because {why}.");
    let mut notice = kind_line.clone();
    if args.kind == KindArg::Auto {
        notice.push_str(" --kind case, analysis or decision chooses another.");
    }
    let mut status = String::new();
    for line in &banner {
        let _ = write!(status, "\n{line}");
    }
    for routes in &routes {
        let _ = write!(
            status,
            "\n{}",
            crate::review_routes::routes_text(routes, "").trim_end_matches('\n')
        );
    }
    let canonical = plan.identifiers().canonical_snapshot();
    let mut next_argv = prefix.clone();
    if draft {
        next_argv.extend(["next".into(), "--format".into(), "json".into()]);
    } else {
        next_argv.extend([
            "export".into(),
            "--kind".into(),
            name.into(),
            "--audience".into(),
            audience.as_str().into(),
        ]);
        next_argv.extend(pin_argv(snapshot.case().head()));
        next_argv.extend(["--format".into(), "json".into()]);
    }
    let mut value = json!({
        "kind": name,
        "kind_chosen": if args.kind == KindArg::Auto { "auto" } else { "flag" },
        "kind_reason": why,
        "audience": audience.as_str(),
        "identifiers": plan.identifiers().mode(),
        "snapshot": canonical,
        "historical": snapshot.historical(),
        "latest_snapshot": snapshot.latest(),
        "status": plan.status().map(|status| match status.state {
            ReportState::Final => "final",
            ReportState::Draft => "draft",
        }),
        "banner": banner,
        "appendix": !args.no_appendix,
        "bytes": bytes.len(),
        "out": shown,
        "report": report,
        "next": [{
            "kind": if draft { "local_read" } else { "local_write" },
            "argv": next_argv,
        }],
    });
    if !routes.is_empty() {
        value[crate::review_routes::ROUTES_KEY] = json!(routes);
    }
    // For the person who runs the command, never in the report (bn-2d24).
    let warning = replaced_warning(plan.replaced().len());
    if !plan.replaced().is_empty() {
        value["replaced"] = json!(plan.replaced());
    }
    let text = match &shown {
        // The report alone on stdout; the kind and status on stderr.
        None => {
            notice.push_str(&status);
            report
        }
        Some(file) => format!(
            "{}\nwrote {file}  {} byte(s)",
            status.trim_start_matches('\n'),
            bytes.len()
        )
        .trim_start_matches('\n')
        .to_owned(),
    };
    let mut output = Output::success("report", value, text);
    // JSON names the kind and holds the status; stderr says which kind
    // either way.
    let mut notice = if format == Format::Json {
        kind_line
    } else {
        notice
    };
    if let Some(warning) = warning {
        let _ = write!(notice, "\n{warning}");
    }
    output.set_notice(notice);
    Ok(output)
}

/// Write `bytes` to `file`, a new file outside the workspace's internals.
fn write_new(store: &Store, file: &Path, bytes: &[u8]) -> Result<String, Failure> {
    let shown = file.to_string_lossy().into_owned();
    let refuse = |code: ErrorCode, message: String| {
        let mut failure = Failure::new(code, message).at("--out");
        failure.error.actual = Some(json!({"out": shown}));
        failure
    };
    if !matches!(file.components().next_back(), Some(Component::Normal(_))) {
        return Err(refuse(
            ErrorCode::InvalidInput,
            "--out names a file, not a directory or `..`.".to_owned(),
        ));
    }
    refuse_workspace_internals(store.workspace().root(), file)?;
    let mut handle = fs::OpenOptions::new()
        .write(true)
        .create_new(true)
        .open(file)
        .map_err(|error| {
            let code = match error.kind() {
                io::ErrorKind::AlreadyExists | io::ErrorKind::NotFound => ErrorCode::InvalidInput,
                _ => ErrorCode::IoFailure,
            };
            let message = if error.kind() == io::ErrorKind::AlreadyExists {
                "The --out file already exists. A report is never written over a file; name a new one.".to_owned()
            } else {
                format!("Could not create the --out file: {error}")
            };
            refuse(code, message)
        })?;
    handle
        .write_all(bytes)
        .and_then(|()| handle.sync_all())
        .map_err(|error| {
            let _ = fs::remove_file(file);
            refuse(
                ErrorCode::IoFailure,
                format!("Could not write the --out file: {error}"),
            )
        })?;
    Ok(shown)
}
