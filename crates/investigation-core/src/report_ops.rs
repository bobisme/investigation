//! The written report as a case record (ADR 0035 items 6, 7 and 9, bn-2gmb).
//!
//! `report submit FILE` runs `report check` and, when the check passes,
//! records the report: its exact text, the digest of its bytes, the snapshot
//! the check read, the audience it was written for, the records it cites and
//! the warnings the check kept. The check itself lives in the CLI, where the
//! account of the case is derived; `report.submit` records what it found and
//! checks what it can see here: the digest, the snapshot, the citations and
//! the audience.
//!
//! One report record holds one audience's report of a case. A later submit
//! for the same audience is a new revision of that record, as an amended
//! conclusion is: its reviews and objections stay attached to the record, and
//! an objection is answered by a new revision that a supporting review then
//! resolves (ADR 0030, ADR 0033).
//!
//! Freshness (rules version 13): a report stales nothing, and it needs review
//! when a record it cites changes, or when any conclusion or hypothesis of the
//! case changes after its snapshot. Submitting one does not reopen a closed
//! case or change it.

use schemars::JsonSchema;
use serde::{Deserialize, Serialize};
use serde_json::{Value, json};
use sha2::{Digest as _, Sha256};

use crate::{
    catalog::{OperationDescriptor, OperationInfo},
    command::{Reference, RevisionRef},
    freshness::FreshnessIndex,
    header::{Classification, ClassificationLevel},
    identity::{Id, Kind},
    state::{OperationContext, Record, State},
    wire::{Digest, ErrorCode, Failure},
};

/// The most bytes a report may hold. It travels inside one command, which
/// the request limit bounds at 512 KiB with its JSON escaping.
pub const MAX_REPORT_BYTES: usize = 256 * 1024;

/// Where a report stands in its review.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportStatus {
    /// Checked and recorded.
    Submitted,
    /// `report request-review` asked for a review of this revision.
    ReviewReady,
}

/// What the report's status line says.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportStance {
    Final,
    Draft,
}

/// The check's result for a report it let through.
#[derive(Clone, Copy, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum ReportVerdict {
    Pass,
    PassWithWarnings,
}

/// One warning of the check, kept with the report for its reviewer.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportWarning {
    /// The report line, when the warning has one.
    pub line: Option<u64>,
    pub warning: String,
}

/// Why a Draft leaves a finishing step its submitter could take now
/// (bn-3nbw): `report submit --draft-reason STEP=TEXT`, one per step.
#[derive(Clone, Debug, PartialEq, Eq, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct DraftReason {
    /// The finishing step's kind, such as `question_open`.
    pub step: String,
    /// The gap that reports the step, as `next` names it.
    pub gap_id: String,
    pub reason: String,
}

/// The most characters a draft reason holds.
pub const MAX_DRAFT_REASON_CHARS: usize = 1000;

/// The stored report.
#[derive(Clone, Debug, Serialize, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportBody {
    pub status: ReportStatus,
    /// Who the report is written for; the record is classified at this level.
    pub audience: ClassificationLevel,
    pub stance: ReportStance,
    /// The report's first `# ` heading, or its first nonblank line.
    pub title: String,
    /// The report as submitted: UTF-8 Markdown, byte for byte.
    pub text: String,
    /// SHA-256 of `text`'s bytes.
    pub digest: Digest,
    pub bytes: u64,
    /// The journal sequence the check read.
    pub snapshot: u64,
    pub verdict: ReportVerdict,
    /// Every record the report cites, at the revision the check read, in ID
    /// order. The case itself is not listed.
    pub cited_refs: Vec<RevisionRef>,
    pub warnings: Vec<ReportWarning>,
    /// Why this revision replaced the last one; null for the first.
    pub change_reason: Option<String>,
    /// On a Draft, why each finishing step the submitter could take was
    /// left (bn-3nbw); absent when there is none.
    #[serde(default, skip_serializing_if = "Vec::is_empty")]
    pub draft_reasons: Vec<DraftReason>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportSubmit {
    /// The current revision of this audience's report, to submit a new
    /// revision of it; null for the case's first report for the audience.
    pub report_ref: Option<Reference>,
    pub audience: ClassificationLevel,
    pub stance: ReportStance,
    pub text: String,
    pub digest: Digest,
    pub snapshot: u64,
    pub verdict: ReportVerdict,
    pub cited_refs: Vec<Reference>,
    pub warnings: Vec<ReportWarning>,
    #[serde(default)]
    pub change_reason: Option<String>,
    /// On a Draft, why each finishing step the submitter could take now is
    /// left (bn-3nbw).
    #[serde(default)]
    pub draft_reasons: Vec<DraftReason>,
}

#[derive(Clone, Debug, Deserialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReportReview {
    pub report_ref: RevisionRef,
}

fn gate(path: &str, message: impl Into<String>) -> Failure {
    Failure::new(ErrorCode::GateFailed, message).at(path)
}

fn invalid(path: &str, message: impl Into<String>) -> Failure {
    Failure::new(ErrorCode::InvalidInput, message).at(path)
}

fn integrity() -> Failure {
    Failure::new(ErrorCode::IntegrityFailure, "Invalid stored report.")
}

/// `sha256:` and the hex digest of `text`'s bytes.
pub fn text_digest(text: &str) -> String {
    format!("sha256:{:x}", Sha256::digest(text.as_bytes()))
}

/// The current report of `case` for `audience`, if one was submitted.
pub fn current_report(state: &State, case: Id, audience: ClassificationLevel) -> Option<&Record> {
    reports(state, case).find(|record| record.header.classification.level == audience)
}

/// What a report record is, in plain words (bn-3jki): "Final report for
/// internal, check passed with 4 warnings". Read from the stored body, so a
/// summary, a note and the bundle's banner say it the same way.
pub fn plain_summary(body: &Value) -> String {
    let stance = match body["stance"].as_str() {
        Some("final") => "Final report",
        Some("draft") => "Draft report",
        _ => "Report",
    };
    let audience = body["audience"]
        .as_str()
        .filter(|level| matches!(*level, "public" | "internal" | "restricted"))
        .unwrap_or("an unrecorded audience");
    let warnings = body["warnings"].as_array().map_or(0, Vec::len);
    let check = match warnings {
        0 => "check passed".to_owned(),
        1 => "check passed with 1 warning".to_owned(),
        n => format!("check passed with {n} warnings"),
    };
    let left = body["draft_reasons"].as_array().map_or(0, Vec::len);
    let left = match left {
        0 => String::new(),
        1 => ", 1 step left with a reason".to_owned(),
        n => format!(", {n} steps left with a reason"),
    };
    format!("{stance} for {audience}, {check}{left}")
}

/// The current report records of `case`, in creation order.
pub fn reports(state: &State, case: Id) -> impl Iterator<Item = &Record> {
    state
        .records_of_kind(Kind::Report)
        .filter(move |record| record.header.case_id == case)
}

/// Records of the case accepted after `snapshot`: the check did not read them.
fn changed_after(state: &State, case: Id, snapshot: u64) -> Vec<Id> {
    state
        .records()
        .filter(|record| {
            (record.header.case_id == case || record.header.id == case)
                && record.header.acceptance_sequence > snapshot
        })
        .map(|record| record.header.id)
        .collect()
}

fn shape_submit(payload: &ReportSubmit) -> Result<(), Failure> {
    if payload.text.trim().is_empty() {
        return Err(invalid("/text", "Supply the report text."));
    }
    if payload.text.len() > MAX_REPORT_BYTES {
        return Err(invalid(
            "/text",
            format!(
                "The report is {} bytes; a report holds at most {MAX_REPORT_BYTES}. Shorten it: the full case goes beside it.",
                payload.text.len()
            ),
        ));
    }
    if payload.digest.as_str() != text_digest(&payload.text) {
        return Err(invalid(
            "/digest",
            "The digest is not the SHA-256 of the report text.",
        ));
    }
    if payload
        .change_reason
        .as_deref()
        .is_some_and(|reason| reason.trim().is_empty())
    {
        return Err(invalid("/change_reason", "Supply nonblank text, or null."));
    }
    if !payload.draft_reasons.is_empty() && payload.stance != ReportStance::Draft {
        return Err(invalid(
            "/draft_reasons",
            "Draft reasons go with a Draft: a Final report leaves no step.",
        ));
    }
    for (index, given) in payload.draft_reasons.iter().enumerate() {
        let path = format!("/draft_reasons/{index}");
        if given.step.trim().is_empty() || !given.gap_id.starts_with("gap:") {
            return Err(invalid(
                &path,
                "Name the step's kind and its gap ID (gap:RULE:SUBJECTS).",
            ));
        }
        if given.reason.trim().is_empty() || given.reason.chars().count() > MAX_DRAFT_REASON_CHARS {
            return Err(invalid(
                &format!("{path}/reason"),
                format!("Supply nonblank text of at most {MAX_DRAFT_REASON_CHARS} characters."),
            ));
        }
        if payload.draft_reasons[..index]
            .iter()
            .any(|earlier| earlier.gap_id == given.gap_id)
        {
            return Err(invalid(&path, "Give each step one reason."));
        }
    }
    let warned = !payload.warnings.is_empty();
    if warned != (payload.verdict == ReportVerdict::PassWithWarnings) {
        return Err(invalid(
            "/verdict",
            "The verdict is pass_with_warnings exactly when warnings are listed.",
        ));
    }
    Ok(())
}

fn report_submit(payload: ReportSubmit, ctx: &mut OperationContext<'_>) -> Result<(), Failure> {
    let case = ctx.case_id().ok_or_else(integrity)?;
    if payload.snapshot > ctx.state().sequence() {
        return Err(invalid(
            "/snapshot",
            "The snapshot is later than the journal.",
        ));
    }
    let changed = changed_after(ctx.state(), case, payload.snapshot);
    if !changed.is_empty() {
        let named: Vec<String> = changed.iter().take(3).map(Id::to_string).collect();
        return Err(gate(
            "/snapshot",
            format!(
                "The case changed after the check at snapshot {} ({}). Check the report again at the head and submit it then.",
                payload.snapshot,
                named.join(", ")
            ),
        ));
    }
    let mut cited = Vec::with_capacity(payload.cited_refs.len());
    for (index, reference) in payload.cited_refs.iter().enumerate() {
        let path = format!("/cited_refs/{index}");
        let Reference::Existing(exact) = reference else {
            return Err(invalid(&path, "Cite an existing record by exact revision."));
        };
        let kind = exact.id.kind();
        if matches!(kind, Kind::Case | Kind::Report) {
            return Err(invalid(&path, format!("A report does not cite a {kind}.")));
        }
        let record = ctx
            .state()
            .current(exact.id)
            .filter(|record| record.header.case_id == case)
            .ok_or_else(|| {
                Failure::new(
                    ErrorCode::UnknownReference,
                    format!("{} is not a record of this case.", exact.id),
                )
                .at(&path)
            })?;
        if record.reference() != *exact {
            return Err(gate(
                &path,
                format!(
                    "{} is at revision {}, not {}. Check the report again and submit it then.",
                    exact.id,
                    record.reference().revision,
                    exact.revision
                ),
            ));
        }
        if record.header.classification.level > payload.audience {
            return Err(gate(
                &path,
                format!(
                    "{} is withheld from the {} audience.",
                    exact.id,
                    level_word(payload.audience)
                ),
            ));
        }
        cited.push(*exact);
    }
    cited.sort_by_key(|reference| reference.id);
    if cited.windows(2).any(|pair| pair[0].id == pair[1].id) {
        return Err(invalid("/cited_refs", "Cite each record once."));
    }
    let existing = current_report(ctx.state(), case, payload.audience).map(Record::reference);
    let replaces = match (&payload.report_ref, existing) {
        (None, None) => None,
        (None, Some(existing)) => {
            return Err(gate(
                "/report_ref",
                format!(
                    "{} is the {} report of this case; submit a new revision of it (report_ref {} revision {}).",
                    existing.id,
                    level_word(payload.audience),
                    existing.id,
                    existing.revision
                ),
            ));
        }
        (Some(reference), existing) => {
            let exact = ctx.resolve(reference, Kind::Report, "/report_ref")?;
            let record = ctx
                .state()
                .current(exact.id)
                .filter(|record| record.header.case_id == case)
                .ok_or_else(integrity)?;
            if existing.map(|existing| existing.id) != Some(exact.id) {
                return Err(gate(
                    "/report_ref",
                    format!(
                        "{} is not the {} report of this case.",
                        exact.id,
                        level_word(payload.audience)
                    ),
                ));
            }
            if record.reference() != exact {
                return Err(gate(
                    "/report_ref",
                    format!(
                        "{} is at revision {}, not {}.",
                        exact.id,
                        record.reference().revision,
                        exact.revision
                    ),
                ));
            }
            Some(exact)
        }
    };
    if replaces.is_none() && payload.change_reason.is_some() {
        return Err(invalid(
            "/change_reason",
            "A first report replaces nothing: leave change_reason out.",
        ));
    }
    let body = ReportBody {
        status: ReportStatus::Submitted,
        audience: payload.audience,
        stance: payload.stance,
        title: title_of(&payload.text),
        bytes: payload.text.len() as u64,
        text: payload.text,
        digest: payload.digest,
        snapshot: payload.snapshot,
        verdict: payload.verdict,
        cited_refs: cited,
        warnings: payload.warnings,
        change_reason: payload.change_reason,
        draft_reasons: payload.draft_reasons,
    };
    let body = serde_json::to_value(body).map_err(|_| integrity())?;
    match replaces {
        Some(expected) => {
            ctx.update(expected, body)?;
        }
        None => {
            ctx.create_classified(
                Kind::Report,
                body,
                Classification {
                    level: payload.audience,
                    reason: Some("The audience the report was written for.".into()),
                    tags: Vec::new(),
                },
            )?;
        }
    }
    Ok(())
}

fn report_request_review(
    payload: ReportReview,
    ctx: &mut OperationContext<'_>,
) -> Result<(), Failure> {
    let case = ctx.case_id().ok_or_else(integrity)?;
    if payload.report_ref.id.kind() != Kind::Report {
        return Err(invalid("/report_ref", "Expected a report record."));
    }
    let record = ctx
        .state()
        .current(payload.report_ref.id)
        .filter(|record| record.header.case_id == case)
        .ok_or_else(|| {
            Failure::new(
                ErrorCode::UnknownReference,
                "The report is not a record of this case.",
            )
            .at("/report_ref")
        })?;
    if record.reference() != payload.report_ref {
        return Err(gate(
            "/report_ref",
            format!(
                "{} is at revision {}, not {}.",
                payload.report_ref.id,
                record.reference().revision,
                payload.report_ref.revision
            ),
        ));
    }
    let mut body: ReportBody = crate::input::decode(&record.body).map_err(|_| integrity())?;
    if body.status == ReportStatus::ReviewReady {
        return Err(gate(
            "/report_ref",
            "A review of this revision is already requested.",
        ));
    }
    let index = FreshnessIndex::build(ctx.state(), case);
    let freshness = index.assess(ctx.state(), record);
    if freshness.needs_review() {
        let reasons: Vec<String> = freshness
            .reasons
            .iter()
            .take(3)
            .map(|reason| reason.describe())
            .collect();
        return Err(gate(
            "/report_ref",
            format!(
                "The report is {}: {}. Check it against the case again and submit a new revision before asking for a review.",
                freshness.label(),
                reasons.join("; ")
            ),
        ));
    }
    body.status = ReportStatus::ReviewReady;
    let body = serde_json::to_value(body).map_err(|_| integrity())?;
    ctx.update(payload.report_ref, body)?;
    Ok(())
}

/// The report's first `# ` heading, or its first nonblank line, at most 200
/// characters.
pub fn title_of(text: &str) -> String {
    let lines = || text.lines().map(str::trim);
    let line = lines()
        .find_map(|line| line.strip_prefix("# "))
        .or_else(|| lines().find(|line| !line.is_empty()))
        .unwrap_or_default();
    line.trim().chars().take(200).collect()
}

fn level_word(level: ClassificationLevel) -> &'static str {
    match level {
        ClassificationLevel::Public => "public",
        ClassificationLevel::Internal => "internal",
        ClassificationLevel::Restricted => "restricted",
    }
}

pub(crate) fn operations() -> Vec<OperationDescriptor> {
    let text = "# Why did the build slow down?\n\n**Draft.** `case-000000000001`.\n";
    vec![
        OperationDescriptor::active(
            OperationInfo {
                name: "report.submit",
                stage: "review",
                summary: "Record a report the agent wrote after report check passed it.",
                when_to_use: "Use report submit FILE: it runs the check and records what the check found. A later submit for the same audience is a new revision.",
                lifecycle: "Existing case, open or closed; submitting does not reopen or change the case.",
                effects: "Create the audience's report record, or append a revision of it.",
                returns: "Report ID and revision.",
                revision_rule: "Cite each record at the revision the check read; no record of the case may change after the snapshot.",
                idempotency: "Reuse the actor and command ID only for an identical request.",
                repair: "Check the report again at the head with report check, then submit it.",
                related: &["report.request_review", "review.submit"],
            },
            json!({
                "report_ref": null,
                "audience": "internal",
                "stance": "draft",
                "text": text,
                "digest": text_digest(text),
                "snapshot": 1,
                "verdict": "pass",
                "cited_refs": [],
                "warnings": [],
            }),
            shape_submit,
            report_submit,
        ),
        OperationDescriptor::active(
            OperationInfo {
                name: "report.request_review",
                stage: "review",
                summary: "Ask for a review of a submitted report.",
                when_to_use: "The report is current; a reviewer reads it against the case, sentence by sentence.",
                lifecycle: "Existing case and the report's current revision.",
                effects: "Append the review-ready revision of the report.",
                returns: "Updated Report revision.",
                revision_rule: "Supply the current exact report.",
                idempotency: "Reuse the actor and command ID only for an identical request.",
                repair: "Submit a new revision when the report needs review, then ask again.",
                related: &["review.submit"],
            },
            json!({"report_ref": {"id": "rpt-000000000001", "revision": 1}}),
            |_: &ReportReview| Ok(()),
            report_request_review,
        ),
    ]
}

/// The report's substantive fields, for its review basis and freshness: all
/// but the review status.
pub(crate) const BASIS_FIELDS: &[&str] = &[
    "audience",
    "stance",
    "title",
    "text",
    "digest",
    "bytes",
    "snapshot",
    "verdict",
    "cited_refs",
    "warnings",
    "change_reason",
    // bn-3nbw: absent when the Draft leaves no step it could take.
    "draft_reasons",
];

/// Lifecycle fields of a report.
pub(crate) const LIFECYCLE_FIELDS: &[&str] = &["status"];

/// The snapshot a report was checked at, from its body.
pub fn snapshot_of(body: &Value) -> Option<u64> {
    body["snapshot"].as_u64()
}
