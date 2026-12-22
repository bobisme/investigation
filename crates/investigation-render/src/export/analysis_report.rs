//! `analysis-report`: the finding first, in the shape of ADR 0028. Pure.
//!
//! One Markdown file, `analysis-report.md`: the title, the status line,
//! then one block per current conclusion, called a finding
//! (`report_blocks::answer` with `report_blocks::finding`): the finding and
//! its state, Why, Measurements (one table row per run, baseline first,
//! with validity; a finding whose measurements are all invalid says in bold
//! that it rests on nothing valid), Alternatives considered, Reproduce
//! (environments, producer runs, the plan's method and controls), and
//! Uncertainty and what would change this. Then Earlier findings, Runs that
//! are not evidence (every invalid, failed, crashed or incomplete run, cited
//! or not: plan 1.2), Other measurements, Decisions, Open questions and the
//! appendix of records with their IDs and typed fields.
//!
//! The inclusion and caveat contract, effective states and in-place
//! annotations are those of `case-report`; the shared blocks are in
//! `report_blocks`.

use super::{
    ExportInput, ExportRenderer, GuardScope,
    report_blocks::{Appendix, Report},
};
use crate::{Phase, PlanBuilder, PlanPath, RenderError};

/// Output format of this kind.
/// v1: the §15.4 analysis report (W11.04).
/// v2 (bn-1sob): every citation names the source file and the lines (or
/// bytes) its quote occupies, with the quote state in plain words.
/// v3 (bn-h778): a title or bounded line is cut between words and ends
/// with an ellipsis; prose escapes only the marks that can open
/// markup where they stand, so parentheses and single marks stay bare.
/// v4 (bn-1amh, ADR 0029): "Alternatives addressed" lists the rivals a
/// conclusion rules out, with why, the rivals it names against itself and
/// the live rivals of its question it leaves unaddressed; the rest of
/// `contradiction_refs` is "Recorded against it"; "What would invalidate
/// it" adds the conclusion's own `would_change` and the falsifiers of the
/// explanations it confirms.
/// v5 (bn-1ela): cites a file by its name alone when its source carries the title `start --attach` gives, "Initial attachment".
/// v6 (bn-3m2y, ADR 0028): the finding first, in plain words. One block per
/// current conclusion: the finding with its state, Why, Measurements as a
/// table of runs with validity (in bold when every one is invalid),
/// Alternatives considered, Reproduce and Uncertainty and what would change
/// this; then Earlier findings, Runs that are not evidence, Other
/// measurements, Decisions in one line each and Open questions. Record IDs,
/// typed fields and the snapshot move to the shared appendix. A question is
/// printed with its whole wording.
/// v7: the draft banner (bn-hs4l, ADR 0028 item 8): a case that is
/// not closed opens with "**Draft.** N steps stand between this and a final
/// answer:", one numbered line per kind of finishing step `next` lists for
/// the snapshot, and "Next step:"; a step about a withheld record is not
/// counted.
/// v8 (bn-aug0): runs set aside for the same reasons share one line under
/// "Runs that are not evidence"; an observation's quality is shown under
/// it; the objective says why it matters; the banner wording of v15 of the
/// case report.
/// v9 (bn-1m4q): a review that a later review by the same reviewer superseded (ADR
/// 0033) says "Superseded by REV, a later review by the same reviewer." on
/// its review line.
/// v10 (bn-13gs): an answer its author reviewed alone reads "Reviewed only by its
/// author, in the same session (low independence); no one else has checked
/// it." (a self-review), or "Reviewed only by its author:" and how separate
/// the review was, in place of "Reviewed once:".
/// v11 (bn-3hne): the appendix ends with how to keep a verifiable copy:
/// "A verifiable copy: `investigation --case CASE export --kind KIND
/// --audience AUDIENCE --snapshot N --out DIR` writes this report with
/// export-manifest.json, which holds the digest of every file.", since
/// `report` prints the file without a manifest; a remapped export, whose
/// reader cannot run it, leaves it out. An incomplete export's appendix says
/// that `export` marks it in the manifest it writes beside the report,
/// instead of naming export-manifest.json, which a printed report lacks.
/// v13 (bn-2r83): an open objection that names what would settle it shows that under it.
/// v14 (bn-2bwy): a rival reopened after it was ruled out or set aside says so.
/// v15 (bn-39v3): a rival the answer keeps open is under "Alternatives
/// considered" as "Left open:" with the answer's reason, never as "Not
/// addressed", and is shown when its hypothesis has since ended.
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
/// v21 (bn-2d24): withheld IDs in authored text and in quotes, and remapped
/// quotes, as `case-report.v30`.
pub const VERSION: &str = "inv.export.analysis-report.v21";

/// The report's file name.
pub const FILE: &str = "analysis-report.md";

pub struct AnalysisReport;

impl ExportRenderer for AnalysisReport {
    fn version(&self) -> &'static str {
        VERSION
    }

    /// Its text is authored and may name any record; its copies may not.
    fn guard(&self) -> GuardScope {
        GuardScope::Copies
    }

    fn plan(&self, input: &ExportInput<'_>, files: &mut PlanBuilder) -> Result<(), RenderError> {
        let content = report(input);
        files.add(Phase::Views, PlanPath::new(FILE)?, content, None)
    }
}

fn report(input: &ExportInput<'_>) -> String {
    let mut report = Report::plain(input);
    let title = report
        .case_record()
        .and_then(|record| input.title(record))
        .unwrap_or_else(|| "Analysis report".to_owned());
    report.line(&format!("# {title}\n"));
    report.status_block(&title);
    report.findings_first(&title);
    report.appendix(&Appendix {
        kind: "analysis-report",
        version: VERSION,
        human: &[],
    });
    report.finish()
}
