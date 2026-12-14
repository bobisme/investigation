//! `report submit FILE` and `report request-review REPORT_ID` (ADR 0035
//! items 6 and 7, bn-2gmb).
//!
//! `report submit` runs `report check` on FILE at the head and refuses
//! exactly when the check refuses, with the check's own problems and exit
//! code. On a pass it records the report through `report.submit`: the text,
//! its digest, the snapshot, the audience, the cited records and the
//! warnings. A later submit for the same audience is a new revision of the
//! same record. `report request-review` asks for a review of the current
//! revision; the reviewer records it with `review submit SUBJECT` on the
//! report, and an objection to it is answered by a new submit that a
//! supporting review then resolves.

use std::path::PathBuf;

use investigation_core::{
    PROGRAM_NAME,
    command::RevisionRef,
    header::ClassificationLevel,
    identity::{Id, Kind},
    report_ops::{self, ReportBody},
    wire::{ErrorCode, Failure},
};
use investigation_render::Audience;
use investigation_store::Store;
use serde_json::{Value, json};

use crate::{
    Global, Output, display_argv,
    export::AudienceArg,
    report_check::{self, Passed},
    selection::{select_actor, select_case, workspace_argv},
    snapshot::SnapshotArgs,
};

#[derive(clap::Args)]
pub(crate) struct SubmitArgs {
    /// The report to record: the Markdown file report check passes.
    #[arg(value_name = "FILE")]
    file: PathBuf,
    /// Who the report is for; one report record per audience.
    #[arg(long, value_enum, value_name = "AUDIENCE", default_value = "internal")]
    audience: AudienceArg,
    /// Why this revision replaces the last one, such as the objection it answers.
    #[arg(long, value_name = "TEXT")]
    reason: Option<String>,
    /// On a Draft, why a finishing step you could take now is left: STEP=TEXT, once per step, STEP as the check names it.
    #[arg(long = "draft-reason", value_name = "STEP=TEXT")]
    draft_reason: Vec<String>,
}

#[derive(clap::Args)]
pub(crate) struct RequestReviewArgs {
    /// The report record to review, such as rpt-3kq.
    #[arg(value_name = "REPORT_ID")]
    report: String,
}

/// `report submit --help` text after the options.
pub(crate) const SUBMIT_AFTER_HELP: &str = "\
Runs report check on FILE at the head and refuses exactly when the check
refuses, with the same problems and exit code 5; nothing is recorded then.
On a pass it records the report as the case's report for the audience
(rpt-...): the text byte for byte, its SHA-256, the snapshot checked, the
records it cites and the warnings, which stay with it for the reviewer.

A Draft of an unfinished case is refused, as the check refuses it, while
next gives a finishing step you can take now; --draft-reason STEP=TEXT, once
per step, keeps the Draft and records why with the report.

A later submit for the same audience is a new revision of the same record;
--reason says why, such as the objection it answers. Submitting works on a
closed case and does not reopen it. The report needs review when a record it
cites changes, or when any conclusion or hypothesis of the case changes
after its snapshot; it makes nothing else stale.

Examples:
  investigation report submit report.md
  investigation report submit report.md --reason \"Answers obj-2kd: the interval is named.\"
  investigation report submit report.md --draft-reason retrospective_missing=\"The owner writes it\"";

/// `report request-review --help` text after the options.
pub(crate) const REQUEST_REVIEW_AFTER_HELP: &str = "\
Asks for a review of the report's current revision. A reviewer reads the
report against the case, sentence by sentence: does a cited record carry
each claim, are the numbers the records' numbers, do the strength words fit,
is something missing that a reader needs. The result is recorded with review
submit on the report. An objection to the report is answered by a new
report submit, which a supporting review then resolves.

Examples:
  investigation report request-review rpt-3kq";

fn level(audience: Audience) -> ClassificationLevel {
    match audience {
        Audience::Public => ClassificationLevel::Public,
        Audience::Internal => ClassificationLevel::Internal,
        Audience::Restricted => ClassificationLevel::Restricted,
    }
}

fn record_command(
    store: &mut Store,
    global: &Global,
    case: Id,
    op: &str,
    payload: Value,
) -> Result<investigation_core::wire::Receipt, Failure> {
    let actor = select_actor(store.workspace(), global.actor.as_ref(), None)?;
    let command_id = crate::shortcuts::generated_command_id();
    crate::shortcuts::announce_generated_id(&command_id)?;
    let command = json!({
        "schema_version": "inv.command.v1",
        "command_id": command_id,
        "actor": actor,
        "case_id": case,
        "preconditions": [],
        "operations": [{"op": op, "payload": payload}],
    });
    let bytes = serde_json::to_vec(&command).expect("a command serializes");
    store.record(&bytes)
}

/// The changed record a receipt names.
fn changed(receipt: &investigation_core::wire::Receipt) -> Result<RevisionRef, Failure> {
    receipt
        .created
        .iter()
        .chain(&receipt.updated)
        .find(|change| change.id.kind() == Kind::Report)
        .map(|change| RevisionRef {
            id: change.id,
            revision: change.revision,
        })
        .ok_or_else(|| {
            Failure::new(
                ErrorCode::IntegrityFailure,
                "The receipt names no report record.",
            )
        })
}

pub(crate) fn submit(
    store: &mut Store,
    global: &Global,
    args: SubmitArgs,
) -> Result<Output, Failure> {
    let snapshot = SnapshotArgs {
        snapshot: None,
        head_hash: None,
    };
    let (output, passed) = report_check::evaluate(
        store,
        global,
        &args.file,
        args.audience,
        &snapshot,
        &args.draft_reason,
    )?;
    let Some(Passed {
        text,
        case,
        snapshot,
        audience,
        final_,
        cited,
        warnings,
        prefix,
        draft_reasons,
    }) = passed
    else {
        let mut output = output;
        output.prepend_text("report submit: nothing recorded, the check refused the report.\n");
        return Ok(output);
    };
    let level = level(audience);
    let existing = {
        let replay = store.case(case)?;
        report_ops::current_report(&replay.state, case, level).map(|record| record.reference())
    };
    let warning_values: Vec<Value> = warnings
        .iter()
        .map(|(line, warning)| json!({"line": line, "warning": warning}))
        .collect();
    let verdict = if warnings.is_empty() {
        "pass"
    } else {
        "pass_with_warnings"
    };
    let payload = json!({
        "report_ref": existing,
        "audience": level,
        "stance": if final_ { "final" } else { "draft" },
        "text": text,
        "digest": report_ops::text_digest(&text),
        "snapshot": snapshot,
        "verdict": verdict,
        "cited_refs": cited,
        "warnings": warning_values,
        "change_reason": args.reason,
    });
    let mut payload = payload;
    if !draft_reasons.is_empty() {
        payload["draft_reasons"] = json!(draft_reasons);
    }
    let receipt = record_command(store, global, case, "report.submit", payload)?;
    let report = changed(&receipt)?;
    let replay = store.case(case)?;
    let open: Vec<String> = replay
        .state
        .records_of_kind(Kind::Objection)
        .filter(|objection| objection.header.case_id == case)
        .filter(|objection| objection.body["subject_ref"]["id"] == json!(report.id))
        .filter(|objection| objection.body["status"] == "open")
        .map(|objection| objection.header.id.to_string())
        .collect();
    let mut argv = prefix;
    argv.extend([
        "report".into(),
        "request-review".into(),
        report.id.to_string(),
    ]);
    let mut bundle = workspace_argv(store.workspace());
    bundle.extend([
        "--case".into(),
        case.to_string(),
        "export".into(),
        "--kind".into(),
        "web".into(),
        "--audience".into(),
        audience.as_str().into(),
    ]);
    let verdict_words = if warnings.is_empty() {
        "pass".to_owned()
    } else {
        format!(
            "pass with {} warning{}",
            warnings.len(),
            if warnings.len() == 1 { "" } else { "s" }
        )
    };
    let mut lines = vec![format!(
        "report submit: recorded {} revision {}. {case} at snapshot {snapshot}, audience {}, {verdict_words}",
        report.id,
        report.revision,
        audience.as_str()
    )];
    lines.push(format!(
        "  {}, {} record{} cited, {} bytes{}",
        if final_ { "Final" } else { "Draft" },
        cited.len(),
        if cited.len() == 1 { "" } else { "s" },
        text.len(),
        if warnings.is_empty() {
            String::new()
        } else {
            ", the warnings kept for the reviewer".to_owned()
        }
    ));
    for given in &draft_reasons {
        lines.push(format!(
            "  left with a reason: {} ({}): {}",
            given.step, given.gap_id, given.reason
        ));
    }
    if !open.is_empty() {
        lines.push(format!(
            "  open objection{} on {}: {}. A supporting review of this revision that answers {} resolves {}.",
            if open.len() == 1 { "" } else { "s" },
            report.id,
            open.join(", "),
            if open.len() == 1 { "it" } else { "them" },
            if open.len() == 1 { "it" } else { "them" },
        ));
    }
    lines.push(format!(
        "next: ask for a review: {}; hand over the case with it: {}",
        display_argv(&argv),
        display_argv(&bundle)
    ));
    let value = json!({
        "report": report,
        "case": case,
        "snapshot": snapshot,
        "audience": audience.as_str(),
        "stance": if final_ { "final" } else { "draft" },
        "verdict": verdict,
        "digest": report_ops::text_digest(&text),
        "bytes": text.len(),
        "cited": cited.len(),
        "warnings": warnings.iter().map(|(line, warning)| json!({"line": line, "warning": warning})).collect::<Vec<_>>(),
        "open_objections": open,
        "draft_reasons": draft_reasons,
        "transaction_id": receipt.transaction_id,
        "next": [
            {"kind": "local_write", "argv": argv},
            {"kind": "local_read", "argv": bundle},
        ],
    });
    let mut output = Output::success("report_submitted", value, lines.join("\n"));
    crate::handoff::reading_guide(store, case, &mut output);
    Ok(output)
}

pub(crate) fn request_review(
    store: &mut Store,
    global: &Global,
    args: RequestReviewArgs,
) -> Result<Output, Failure> {
    let case = select_case(store, global.case.as_deref())?;
    let id: Id = args.report.parse().map_err(|_| {
        Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "{} is not a record ID. Name a report, such as rpt-3kq.",
                args.report
            ),
        )
        .at("REPORT_ID")
    })?;
    if id.kind() != Kind::Report {
        return Err(Failure::new(
            ErrorCode::InvalidInput,
            format!(
                "{id} is not a report. To ask for a review of a conclusion: {PROGRAM_NAME} conclusion request-review {id}"
            ),
        )
        .at("REPORT_ID"));
    }
    let current = {
        let replay = store.case(case)?;
        replay
            .state
            .current(id)
            .filter(|record| record.header.case_id == case)
            .map(|record| record.reference())
            .ok_or_else(|| {
                Failure::new(
                    ErrorCode::UnknownReference,
                    format!("{id} is not a record of {case}."),
                )
                .at("REPORT_ID")
            })?
    };
    let receipt = record_command(
        store,
        global,
        case,
        "report.request_review",
        json!({"report_ref": current}),
    )?;
    let report = changed(&receipt)?;
    let replay = store.case(case)?;
    let body: Option<ReportBody> = replay
        .state
        .current(id)
        .and_then(|record| investigation_core::input::decode(&record.body).ok());
    let warnings = body.as_ref().map_or(0, |body| body.warnings.len());
    let mut show = workspace_argv(store.workspace());
    show.extend([
        "--case".into(),
        case.to_string(),
        "show".into(),
        id.to_string(),
        "--depth".into(),
        "full".into(),
    ]);
    let text = format!(
        "report request-review: {} revision {} is ready for review{}.\n\
         The reviewer reads it against the case and records the result with review submit {id}.\n\
         next: read the report and its warnings: {}",
        report.id,
        report.revision,
        if warnings == 0 {
            String::new()
        } else {
            format!(
                "; {warnings} check warning{} kept with it",
                if warnings == 1 { "" } else { "s" }
            )
        },
        display_argv(&show)
    );
    let value = json!({
        "report": report,
        "case": case,
        "status": "review_ready",
        "warnings": warnings,
        "transaction_id": receipt.transaction_id,
        "next": [{"kind": "local_read", "argv": show}],
    });
    Ok(Output::success("report_review_requested", value, text))
}
