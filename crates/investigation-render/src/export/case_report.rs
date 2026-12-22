//! `case-report`: the §15.4 report of a general inquiry. Pure.
//!
//! One Markdown file, `case-report.md`, in plain words (bn-ug5e, ADR 0028
//! items 2 and 5). The body names records by label ("Answer 1",
//! "Observation 2") and carries no record ID, digest or section
//! introduction; the appendix pairs each label with its ID and revision.
//! Sections, each left out when it would list nothing:
//!
//! 1. The title and the status line: "**Final.** Closed as …" or
//!    "**Draft.** …", then the objective when it differs from the title,
//!    decision relevance, scope, exclusions, closure reason and reopen
//!    condition. An inconclusive case says so in words.
//! 2. Questions, unless the one question is the title and its answer is
//!    an answer's statement.
//! 3. Methods: plans (purpose, method, controls, limits) and runs.
//! 4. Original observations: statement or value, citation by source file
//!    and lines with the quote state, and the quote as a bounded inert block.
//! 5. Alternatives: explanations with what would rule them out and the
//!    assessments for and against them, and options.
//! 6. Supported conclusions: every element §15.3 names (significance,
//!    scope, evidence, alternatives addressed, uncertainty, dissent and
//!    review, what would change it).
//! 7. Decisions, marked as choices rather than empirical conclusions.
//! 8. Human files relied on. 9. Open issues.
//! 10. Appendix: records and verification (`report_blocks::appendix`):
//!     the snapshot, renderer, audience, each record's ID and revision,
//!     review method and isolation, confidence and likelihood, source
//!     lineage, the retrospective, human file digests, the standing limits
//!     and the command that opens the case at the snapshot.
//!
//! ADR 0028's per-answer blocks (Answer, Why, Evidence, Alternatives
//! considered, Caveats) are bn-2n8v; until then the sections above keep
//! the §15.4 order.
//!
//! Every record is listed only when the export includes it, with the
//! policy's caveats under each line that shows its standing. Effective
//! dispositions come from the freshness engine and the objection policy on
//! the full pinned snapshot, so a withheld objection still leaves its
//! subject disputed and a stale review basis leaves a recorded validation
//! beside "needs review now". Negative and inconclusive results are listed
//! like any other, a superseded record names its successor, and stale or
//! withdrawn inputs are annotated where they are cited.

use super::{
    ExportInput, ExportRenderer, GuardScope, human_files,
    report_blocks::{Appendix, Report},
};
use crate::{Phase, PlanBuilder, PlanPath, RenderError};

/// Output format of this kind.
/// v2: the caveats of `inv.export-policy.v2` under each caveated record, and
/// the dependent-record rule in the limits (W11.02).
/// v3: the basis names the export's snapshot, which is the bundle when IDs
/// are remapped; a remapped report gives no command to open the case
/// (W11.13).
/// v4: the human files records rely on, as captured, with their bytes under
/// `human/sha256/` (W11.14).
/// v5: the full §15.4 content (W11.04): status and outcome with the reopen
/// condition, methods, original observations with selectors and bounded
/// excerpts, alternatives, the §15.3 conclusion elements, decisions, open
/// issues and retrospective highlights; in-place annotation of stale and
/// withdrawn inputs. A remapped report shows no journal sequence or head of
/// a retrospective either. v6 (bn-91gz): retrospective highlights leave
/// out, and report, a step or lesson citing a record not shown.
/// v7 (bn-1sob): every citation names the source file and the lines (or
/// bytes) its quote occupies, with the quote state in plain words:
/// `` `pool.log` lines 1–2 (quote verified) ``, not the selector type and
/// artifact ID.
/// v8 (bn-h778): a title or bounded line is cut between words and ends
/// with an ellipsis; a statement is shown whole, and a hypothesis whose
/// title cuts its statement shows the statement too; prose escapes only the
/// marks that can open markup where they stand, so parentheses and single
/// marks stay bare.
/// v9 (bn-1amh, ADR 0029): "Alternatives addressed" lists the rivals a
/// conclusion rules out, with why, the rivals it names against itself and
/// the live rivals of its question it leaves unaddressed; the rest of
/// `contradiction_refs` is "Recorded against it"; "What would invalidate
/// it" adds the conclusion's own `would_change` and the falsifiers of the
/// explanations it confirms.
/// v10 (bn-ug5e): plain words from the view vocabulary; the body names
/// records by label and carries no ID or digest; the basis table, standing
/// limits, confidence, review method and retrospective move to "Appendix:
/// records and verification"; sections and fields that would list nothing
/// are left out.
/// v11 (bn-2n8v): answer first (ADR 0028 items 2 to 4, 6 and 7): one block per
/// current conclusion with Why, Evidence quoted under the claim, Alternatives
/// considered and Caveats and what would change this; Earlier answers, Other
/// results, Decisions and Open questions after; "No answer yet." when no
/// conclusion is current. The case's closure facts move to the appendix.
/// v12 (bn-1ela): cites a file by its name alone when its source carries the title `start --attach` gives, "Initial attachment";
/// a ruled-out rival's assessment is not printed when it only restates
/// the ruling (its evidence is still cited).
/// v13 (bn-3m2y): a question is printed with its whole wording, never cut
/// to a title, wherever the body names it ("Answers", Open questions).
/// v14: the draft banner (bn-hs4l, ADR 0028 item 8): a case that is
/// not closed opens with "**Draft.** N steps stand between this and a final
/// answer:", one numbered line per kind of finishing step `next` lists for
/// the snapshot, and "Next step:"; a step about a withheld record is not
/// counted.
/// v15 (bn-aug0): an observation's recorded quality is shown under it; the
/// objective says why it matters (the case's decision relevance); Decisions
/// is one line each with a pointer to the decision record; the banner says
/// "Both proposals", "Neither proposal" when it names every proposal, and
/// what changed when a criterion's limit changed.
/// v16 (bn-1m4q): a review that a later review by the same reviewer superseded (ADR
/// 0033) says "Superseded by REV, a later review by the same reviewer." on
/// its review line.
/// v17 (bn-13gs): an answer its author reviewed alone reads "Reviewed only by its
/// author, in the same session (low independence); no one else has checked
/// it." (a self-review), or "Reviewed only by its author:" and how separate
/// the review was, in place of "Reviewed once:".
/// v18 (bn-3hne): the appendix ends with how to keep a verifiable copy:
/// "A verifiable copy: `investigation --case CASE export --kind KIND
/// --audience AUDIENCE --snapshot N --out DIR` writes this report with
/// export-manifest.json, which holds the digest of every file.", since
/// `report` prints the file without a manifest; a remapped export, whose
/// reader cannot run it, leaves it out. An incomplete export's appendix says
/// that `export` marks it in the manifest it writes beside the report,
/// instead of naming export-manifest.json, which a printed report lacks.
/// v20 (bn-2r83): an open objection that names what would settle it shows that under it.
/// v21 (bn-2bwy): a rival reopened after it was ruled out or set aside says so.
/// v22 (bn-39v3): a rival the answer keeps open is under "Alternatives
/// considered" as "Left open:" with the answer's reason, never as "Not
/// addressed", and is shown when its hypothesis has since ended.
/// v23 (bn-3t9d): an answer its author reviewed last, after reviews by
/// someone else, reads "Reviewed last by its author, in the same session
/// (low independence), after 2 reviews by someone else (2 objected); no one
/// else has checked this version." (a self-review), in place of "Reviewed
/// once:".
/// v24 (bn-vne1): an answer someone other than its author reviewed last,
/// after other reviews, reads "Reviewed last: in a separate session that saw
/// the answer, after a review of an earlier version that objected", in place
/// of "Reviewed once:"; a same-session review by someone other than the
/// author reads "Reviewed once by someone other than its author, in the
/// same session (low independence); no other review has checked it".
/// v25 (bn-10oy): a record named in a caveat or a review's history carries its
/// ID beside its label ("Needs review: Observation 15 (`obs-1v6`) changed
/// after it was written.", "Superseded by Review 2 (`rev-1ob`), …"); each
/// reason under "Why" says what it rests on: the assessment and the
/// evidence it cites, the evidence the answer does not cite or cited at an
/// earlier revision, and the assessment's state; a rival's quote is an
/// excerpt of at most 4 lines.
/// v26 (bn-2elb): each file under a source in the appendix names its role
/// after its label and says what it is ("File 2 (derivative): `art-16u`
/// revision 1, decode_utf8 of `art-3jk` revision 1, the same bytes, …"):
/// the acquired bytes, the retained import request, or a derivative by
/// transformation and input.
/// v27 (bn-i2dd): a closed case reads "**Final.**" only when each shown
/// current conclusion is validated and current with no open objection (as
/// `report draft` reads it) and the submitted report for the audience is not
/// a Draft; else "**Draft.** Closed as OUTCOME on DAY, but not final: …",
/// naming the submitted report, then "Next step:". A case closed
/// inconclusive, abandoned or superseded still reads Final.
/// v28 (bn-2war): a copied human file reads "`export` copies it" in the body and
/// "`export` of this report puts the captured copy at `human/sha256/<hex>`" in
/// the appendix, since `report` prints this file and writes no copy.
/// v29 (bn-1baz): why a human file's bytes are not copied in a remapped export
/// says that they may hold an identifier, not that they do.
/// v30 (bn-2d24): the ID of a record withheld from the audience reads "(record
/// not shown)" in authored text; a quote that names one is left out and reads
/// "excerpt withheld"; a remapped `public` or `internal` export says under a
/// quote that the IDs in it are remapped.
pub const VERSION: &str = "inv.export.case-report.v30";

/// The report's file name.
pub const FILE: &str = "case-report.md";

pub struct CaseReport;

impl ExportRenderer for CaseReport {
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
        .unwrap_or_else(|| "Case report".to_owned());
    report.line(&format!("# {title}\n"));
    report.status_block(&title);
    report.answer_first(&title);
    report.plain_human_files(human);
    report.appendix(&Appendix {
        kind: "case-report",
        version: VERSION,
        human,
    });
    report.finish()
}
