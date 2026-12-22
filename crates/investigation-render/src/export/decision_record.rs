//! `decision-record`: the choice first, in the shape of ADR 0028. Pure.
//!
//! One Markdown file, `decision-record.md`: the title, the status line,
//! then one block per current decision (`report_blocks::choice`): the
//! chosen option with its state and review; Why; Evidence quoted and
//! cited; Options considered, with the table of each option against each
//! criterion; Caveats and what would change this. Then Earlier decisions,
//! Open questions, the human files and the appendix of records with their
//! IDs (`report_blocks::appendix`), as the case report has them.
//!
//! Disclosure: every record, title, count, cell and gap is asked of
//! [`ExportInput::includes`] first. A table row or column of a withheld
//! option or criterion is omitted without a trace. A cell of a withheld
//! comparison reads as not shown for an audience that approves caveats, and
//! drops its whole option row for one that does not (cascading omission).
//! A shown decision carries the policy's fixed caveats. Effective states
//! come from the full pinned snapshot, so withholding never makes a
//! decision read stronger. Every row, cell and open gap left out this way
//! is reported as an [`super::Omission`] (bn-1vg8), so the manifest reads
//! incomplete whenever the record shows less than the case holds.

use investigation_core::{command::RevisionRef, identity::Id, state::Record, weighting::TableCell};
use serde_json::Value;

use super::{
    ExportInput, ExportRenderer, GuardScope, OmissionReason, human_files,
    report_blocks::{Appendix, Report},
};
use crate::{Phase, PlanBuilder, PlanPath, RenderError, records::refs};

/// Output format of this kind.
/// v2: the basis names the export's snapshot, which is the bundle when IDs
/// are remapped; a remapped record gives no command to open the case
/// (W11.13).
/// v3: the human files records rely on, as captured, with their bytes under
/// `human/sha256/` (W11.14).
/// v4 (bn-91gz): every capped list says how many shown items it leaves out
/// (hard conditions, criteria, hard failures, Pareto entries, reversal
/// conditions, open objections, stale comparisons and option notes).
/// v5 (bn-1sob): an observation among the evidence names the file and lines
/// (or bytes) it cites, with the quote state in plain words.
/// v6 (bn-h778): a title or bounded line is cut between words and ends
/// with an ellipsis; prose escapes only the marks that can open
/// markup where they stand, so parentheses and single marks stay bare.
/// v7 (bn-1ela): cites a file by its name alone when its source carries the title `start --attach` gives, "Initial attachment".
/// v8 (bn-3m2y, ADR 0028): the choice first, in plain words. One block per
/// current decision: the chosen option with its state and review, Why,
/// Evidence quoted and cited, Options considered with the option-by-
/// criterion table in a few words per cell and the reasons for unknown
/// cells under it, and Caveats and what would change this; then Earlier
/// decisions and Open questions. Record IDs, revisions and the snapshot
/// move to the shared appendix. No Pareto status is shown.
/// v9: the draft banner (bn-hs4l, ADR 0028 item 8): a case that is
/// not closed opens with "**Draft.** N steps stand between this and a final
/// decision:", one numbered line per kind of finishing step `next` lists for
/// the snapshot, and "Next step:"; a step about a withheld record is not
/// counted.
/// v10 (bn-aug0): "Draft: no accepted choice." heads the banner when no
/// choice is accepted; "Needs review:" says what changed in words (a hard
/// limit's old and new value); "Out of date" is left out when it only
/// repeats that; the soft criteria's unknown-cell reasons fold into one
/// line; an observation's quality and the objective's why it matters are
/// shown.
/// v11 (bn-1m4q): a review that a later review by the same reviewer superseded (ADR
/// 0033) says "Superseded by REV, a later review by the same reviewer." on
/// its review line.
/// v12 (bn-13gs): an answer its author reviewed alone reads "Reviewed only by its
/// author, in the same session (low independence); no one else has checked
/// it." (a self-review), or "Reviewed only by its author:" and how separate
/// the review was, in place of "Reviewed once:".
/// v13 (bn-3hne): the appendix ends with how to keep a verifiable copy:
/// "A verifiable copy: `investigation --case CASE export --kind KIND
/// --audience AUDIENCE --snapshot N --out DIR` writes this report with
/// export-manifest.json, which holds the digest of every file.", since
/// `report` prints the file without a manifest; a remapped export, whose
/// reader cannot run it, leaves it out. An incomplete export's appendix says
/// that `export` marks it in the manifest it writes beside the report,
/// instead of naming export-manifest.json, which a printed report lacks.
/// v15 (bn-2r83): an open objection that names what would settle it shows that under it.
/// v16 (bn-3t9d): an answer its author reviewed last, after reviews by
/// someone else, reads "Reviewed last by its author, in the same session
/// (low independence), after 2 reviews by someone else (2 objected); no one
/// else has checked this version." (a self-review), in place of "Reviewed
/// once:".
/// v17 (bn-vne1): an answer someone other than its author reviewed last,
/// after other reviews, reads "Reviewed last: in a separate session that saw
/// the answer, after a review of an earlier version that objected", in place
/// of "Reviewed once:"; a same-session review by someone other than the
/// author reads "Reviewed once by someone other than its author, in the
/// same session (low independence); no other review has checked it".
/// v18 (bn-10oy): a record named in a caveat or a review's history carries its
/// ID beside its label ("Needs review: Observation 15 (`obs-1v6`) changed
/// after it was written.", "Superseded by Review 2 (`rev-1ob`), …"); each
/// reason under "Why" says what it rests on: the assessment and the
/// evidence it cites, the evidence the answer does not cite or cited at an
/// earlier revision, and the assessment's state; a rival's quote is an
/// excerpt of at most 4 lines.
/// v19 (bn-2elb): each file under a source in the appendix names its role and
/// says what it is, as `case-report.v26`.
/// v20 (bn-i2dd): a closed case reads "**Final.**" only when each shown
/// current conclusion is validated and current with no open objection (as
/// `report draft` reads it) and the submitted report for the audience is not
/// a Draft; else "**Draft.** Closed as OUTCOME on DAY, but not final: …",
/// naming the submitted report, then "Next step:". A case closed
/// inconclusive, abandoned or superseded still reads Final.
/// v21 (bn-2war): a copied human file reads "`export` copies it" in the body and
/// "`export` of this report puts the captured copy at `human/sha256/<hex>`" in
/// the appendix, since `report` prints this file and writes no copy.
/// v22 (bn-1baz): why a human file's bytes are not copied in a remapped export
/// says that they may hold an identifier, not that they do.
/// v23 (bn-2d24): withheld IDs in authored text and in quotes, and remapped
/// quotes, as `case-report.v30`.
pub const VERSION: &str = "inv.export.decision-record.v23";

/// The record's file name.
pub const FILE: &str = "decision-record.md";

pub struct DecisionRecord;

impl ExportRenderer for DecisionRecord {
    fn version(&self) -> &'static str {
        VERSION
    }

    /// Its text is authored and may name any record; its copies may not.
    fn guard(&self) -> GuardScope {
        GuardScope::Copies
    }

    fn plan(&self, input: &ExportInput<'_>, files: &mut PlanBuilder) -> Result<(), RenderError> {
        let human = human_files::plan(input, files)?;
        files.add(
            Phase::Views,
            PlanPath::new(FILE)?,
            report(input, &human),
            None,
        )
    }
}

fn report(input: &ExportInput<'_>, human: &[human_files::Shown]) -> String {
    let mut report = Report::plain(input);
    let title = report
        .case_record()
        .and_then(|record| input.title(record))
        .unwrap_or_else(|| "Decision record".to_owned());
    report.line(&format!("# {title}\n"));
    report.status_block(&title);
    report.choice_first(&title);
    report.plain_human_files(human);
    report.appendix(&Appendix {
        kind: "decision-record",
        version: VERSION,
        human,
    });
    report.finish()
}

/// The comparisons behind a cell.
pub(crate) fn comparisons(cell: &TableCell) -> impl Iterator<Item = Id> + '_ {
    cell.comparison_refs.iter().map(|reference| reference.id)
}

/// Why content resting on `ids` is left out; withheld when no single record
/// can be named (a channel the audience may not see).
pub(crate) fn omission_reason(
    input: &ExportInput<'_>,
    ids: impl IntoIterator<Item = Id>,
) -> OmissionReason {
    input
        .rests_on(ids)
        .unwrap_or(OmissionReason::RestsOnWithheld)
}

/// Whether every comparison behind a cell is shown.
pub(crate) fn cell_shown(input: &ExportInput<'_>, cell: &TableCell) -> bool {
    cell.comparison_refs
        .iter()
        .all(|reference| shown_ref(input, *reference).is_some())
}

/// The current record of `id` when the export includes it.
fn shown<'a>(input: &ExportInput<'a>, id: Id) -> Option<&'a Record> {
    input
        .case
        .state()
        .current(id)
        .filter(|record| input.includes(record))
}

fn shown_ref<'a>(input: &ExportInput<'a>, reference: RevisionRef) -> Option<&'a Record> {
    shown(input, reference.id)
}

pub(crate) fn question_of(record: &Record) -> Option<Id> {
    refs(record.body.get("question_ref"))
        .first()
        .map(|reference| reference.id)
}

pub(crate) fn chosen_id(body: &Value) -> Option<Id> {
    let reference: RevisionRef =
        serde_json::from_value(body["choice"]["option_ref"].clone()).ok()?;
    Some(reference.id)
}
