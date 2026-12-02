//! The choice-first body of a decision record (ADR 0028, bn-3m2y). Pure.
//!
//! One block per current decision ("## Choice", or "## Choice N" with `###`
//! parts when there are several): the chosen option in bold with its state
//! and review, the question it answers, its trade-offs, consequences and
//! expected outcome; "Why" (the hard conditions it names, the reason for a
//! change); "Evidence" (each observation it cites, with its citation and
//! quote); "Options considered" (eligibility, then one table of each option
//! against each criterion in a few words, the reasons for unknown cells
//! under it, then any hard failure); and "Caveats and what would change
//! this" (reversal conditions, assumptions, the reopen trigger, warnings,
//! objections and reviews). Then "Earlier decisions" (superseded ones, one
//! line each) and "Open questions" while the case is open.
//!
//! A decision records a choice: it is never worded as a validated finding
//! (plan 15.3). The table computes no score and no ranking; an unknown
//! cell is never a pass. Disclosure follows the decision record's contract
//! (see `decision_record`): a withheld option has no row, a withheld
//! comparison's cell reads "not shown" for an audience that approves
//! caveats and drops its row for one that does not, and each such cut is
//! reported as an omission.

use investigation_core::{
    evaluate::{ComparisonOutcome, CriterionKind},
    freshness::Freshness,
    weighting::{CellState, ConsequencesTable, TableCell},
};

use investigation_view::vocab::{self, Of};

use super::plain::{capital, listed, sentence};
use super::*;
use crate::export::{
    caveats_approved,
    decision_record::{cell_shown, chosen_id, comparisons, omission_reason, question_of},
};

/// The parts of a choice block, in order, as a line naming the parts
/// equal to an earlier choice's calls them.
const PART_NAMES: [&str; 5] = [
    "question, trade-offs and consequences",
    "why",
    "evidence",
    "options considered",
    "caveats and what would change this",
];

/// A written choice block's parts, to tell a later one what it repeats.
struct Parts {
    label: String,
    question: Option<Id>,
    texts: [String; 5],
}

/// Characters of an option or criterion name in the table.
const NAME_CHARS: usize = 60;

/// Whether a decision is no longer current: superseded, withdrawn or
/// rejected.
fn earlier(record: &Record) -> bool {
    matches!(
        lifecycle(record),
        Some("superseded" | "withdrawn" | "rejected")
    )
}

/// How many, in words up to ten.
fn count_words(n: usize) -> String {
    const WORDS: [&str; 11] = [
        "no", "one", "two", "three", "four", "five", "six", "seven", "eight", "nine", "ten",
    ];
    WORDS
        .get(n)
        .map_or_else(|| n.to_string(), |word| (*word).to_owned())
}

/// A cell's outcome in a few words.
const fn outcome_words(outcome: ComparisonOutcome) -> &'static str {
    match outcome {
        ComparisonOutcome::Meets => "meets",
        ComparisonOutcome::Fails => "fails",
        ComparisonOutcome::PartiallyMeets => "partly meets",
        ComparisonOutcome::Unknown => "unknown",
        ComparisonOutcome::NotApplicable => "not applicable",
    }
}

impl<'a> Report<'_, 'a> {
    /// The body of a decision record, after its status line.
    pub fn choice_first(&mut self, title: &str) {
        let decisions = self.records(&[Kind::Decision]);
        let state = self.state();
        let (mut current, mut past): (Vec<&'a Record>, Vec<&'a Record>) =
            decisions.into_iter().partition(|record| !earlier(record));
        // Accepted first, then proposals; the most recent first in each.
        current.sort_by_key(|record| {
            (
                lifecycle(record) != Some("accepted"),
                std::cmp::Reverse(state.creation_key(record.header.id)),
            )
        });
        past.sort_by_key(|record| std::cmp::Reverse(state.creation_key(record.header.id)));
        if let Some(labels) = self.labels.as_mut() {
            for (index, record) in current.iter().chain(&past).enumerate() {
                labels.insert(record.header.id, format!("Choice {}", index + 1));
            }
        }
        if current.is_empty() {
            self.plain_heading("Choice");
            self.line("No current decision is recorded or included for this audience.");
        }
        let several = current.len() > 1;
        let mut written: Vec<Parts> = Vec::new();
        for decision in &current {
            self.choice_block(decision, several, &mut written);
        }
        self.earlier_decisions(&past);
        self.open_questions(title);
    }

    /// A record's title without the period a sentence ends with.
    pub(super) fn bare(&self, record: &Record) -> String {
        let title = self.title_sentence(record);
        title
            .strip_suffix('.')
            .filter(|rest| !rest.ends_with('.'))
            .unwrap_or(&title)
            .to_owned()
    }

    /// One current decision. A part equal to an earlier choice's is not
    /// repeated: one line says which parts are the same as which choice.
    fn choice_block(&mut self, decision: &'a Record, several: bool, written: &mut Vec<Parts>) {
        let label = self.label(decision);
        if !several {
            self.lone.insert(decision.header.id);
        }
        self.plain_heading(if several { &label } else { "Choice" });
        self.choice_head(decision);
        let question = question_of(decision).and_then(|id| self.shown(id));
        let question_id = question.map(|question| question.header.id);
        let details = self.captured(|report| report.choice_details(decision));
        let why = self.captured(|report| report.choice_why(decision));
        let evidence = self.captured(|report| report.choice_evidence(decision));
        let options = match (
            question_id,
            written.iter().find(|parts| parts.question == question_id),
        ) {
            (Some(_), Some(_)) => String::new(),
            (Some(id), None) => self.captured(|report| report.options_considered(decision, id)),
            (None, _) => "The question this decision answers is not included.\n".to_owned(),
        };
        let caveats = self.captured(|report| report.choice_caveats(decision, question_id));
        let parts = Parts {
            label: label.clone(),
            question: question_id,
            texts: [details, why, evidence, options, caveats],
        };
        // Which parts an earlier choice already says, by that choice.
        let mut same: Vec<(String, Vec<&str>)> = Vec::new();
        let mut repeated = [false; 5];
        for (index, name) in PART_NAMES.iter().enumerate() {
            let earlier = written.iter().find(|earlier| {
                if index == 3 {
                    earlier.question.is_some() && earlier.question == parts.question
                } else {
                    !parts.texts[index].is_empty() && earlier.texts[index] == parts.texts[index]
                }
            });
            if let Some(earlier) = earlier {
                repeated[index] = true;
                match same.iter_mut().find(|(label, _)| *label == earlier.label) {
                    Some((_, names)) => names.push(name),
                    None => same.push((earlier.label.clone(), vec![name])),
                }
            }
        }
        for (earlier, names) in &same {
            let names: Vec<String> = names.iter().map(|name| (*name).to_owned()).collect();
            let _ = writeln!(
                self.out,
                "- {}: the same as {earlier}.",
                capital(&listed(&names))
            );
        }
        if !repeated[0] {
            self.out.push_str(&parts.texts[0]);
        }
        for (index, heading) in [
            (1, "Why"),
            (2, "Evidence"),
            (3, "Options considered"),
            (4, "Caveats and what would change this"),
        ] {
            if repeated[index] {
                continue;
            }
            if several {
                let _ = write!(self.out, "\n### {heading}\n\n");
            } else {
                self.plain_heading(heading);
            }
            self.out.push_str(&parts.texts[index]);
        }
        written.push(parts);
    }

    /// The question a decision answers, its trade-offs, consequences and
    /// expected outcome.
    fn choice_details(&mut self, decision: &'a Record) {
        let body = &decision.body;
        if let Some(question) = question_of(decision).and_then(|id| self.shown(id)) {
            let _ = writeln!(self.out, "- Answers: {}", self.wording(question));
        }
        for (name, path) in [("Trade-off", "tradeoffs"), ("Consequence", "consequences")] {
            for text in strings(body.get(path)).iter().take(MAX_ITEMS) {
                let _ = writeln!(self.out, "- {name}: {}", sentence(&prose(text)));
            }
        }
        if let Some(expected) = text_at(body, "expected_outcome") {
            let mut line = format!("- Expected outcome: {}", sentence(&prose(expected)));
            if let Some(when) = text_at(body, "check_when") {
                let _ = write!(line, " Check when: {}", sentence(&prose(when)));
            }
            let _ = writeln!(self.out, "{line}");
        }
    }

    /// "**Option.** State. Review." and the policy caveats.
    fn choice_head(&mut self, decision: &'a Record) {
        let body = &decision.body;
        let mut line = match text_at(body, "choice.kind") {
            Some("select") => match chosen_id(body).and_then(|id| self.shown(id)) {
                Some(option) => format!("**{}.**", self.bare(option)),
                None => "**The chosen option is not included for this audience.**".to_owned(),
            },
            Some("defer") => format!(
                "**Deferred.** {}",
                sentence(&or_not_recorded(text_at(body, "choice.reason")))
            ),
            _ => "**The choice is not recorded.**".to_owned(),
        };
        let state = self.state_words(decision);
        if !state.is_empty() {
            let _ = write!(line, " {state}");
        }
        if !state.contains("Needs review")
            && let Some(cause) = self.stale_cause(decision)
        {
            let _ = write!(line, " Needs review: {cause}.");
        }
        match self.review_sentence(decision) {
            Some(review) => {
                let _ = write!(line, " {review}");
            }
            None => {
                let reviews = self.reviews_of(decision);
                match reviews.as_slice() {
                    [] => line.push_str(" Not reviewed."),
                    [one] => {
                        let verdict = text_at(&one.body, "verdict").unwrap_or("not_recorded");
                        let isolation = text_at(&one.body, "context_isolation").map_or_else(
                            || "how separate it was is not recorded".to_owned(),
                            |word| vocab::phrase_or_word(Of::Isolation, word),
                        );
                        let _ = write!(
                            line,
                            " Reviewed once ({}), {isolation}.",
                            vocab::phrase_or_word(Of::Verdict, verdict)
                        );
                    }
                    many => {
                        let _ = write!(line, " Reviewed {} times.", count_words(many.len()));
                    }
                }
            }
        }
        let _ = writeln!(self.out, "{line}");
        self.caveats(decision, "");
        for review in self.reviews_of(decision) {
            let caveats = strings(review.body.get("caveats"));
            if !caveats.is_empty() {
                let shown: Vec<String> = caveats
                    .iter()
                    .take(MAX_ITEMS)
                    .map(|text| sentence(&prose(text)))
                    .collect();
                let _ = writeln!(self.out, "- Reviewer's caveats: {}", shown.join(" "));
            }
        }
    }

    /// Why a decision needs review, in words, when it does: "the limit on
    /// recovery time after acknowledged enqueue changed from at most 300
    /// seconds to at most 60 seconds after it was written" when a hard
    /// criterion's threshold changed (bn-aug0), else "Recovery time after
    /// acknowledged enqueue changed after it was written".
    pub(super) fn stale_cause(&self, decision: &Record) -> Option<String> {
        let effective = self.input.notes.effective(decision)?;
        if effective.freshness == Freshness::Current {
            return None;
        }
        let reason = effective.reasons.first()?;
        let verb = vocab::phrase_or_word(Of::Trigger, &wire_word(&reason.trigger));
        let Some(cause) = self.shown(reason.cause.id) else {
            return Some(format!("something it rests on {verb}"));
        };
        if cause.header.id.kind() == Kind::Criterion
            && let Some(rest) = verb.strip_prefix("changed ")
            && let Some(now) = threshold_words(&cause.body)
            && let Some(before) = self
                .state()
                .history(cause.header.id)
                .filter(|earlier| earlier.header.revision < cause.header.revision)
                .filter_map(|earlier| threshold_words(&earlier.body))
                .last()
                .filter(|before| *before != now)
        {
            return Some(format!(
                "the limit on {} changed from {before} to {now} {rest}",
                super::banner::lower_first(&self.bare(cause))
            ));
        }
        Some(format!("{} {verb}", self.bare(cause)))
    }

    /// The criterion whose change makes a decision need review, when that
    /// is the cause.
    fn stale_criterion(&self, decision: &Record) -> Option<Id> {
        let effective = self.input.notes.effective(decision)?;
        if effective.freshness == Freshness::Current {
            return None;
        }
        let cause = effective.reasons.first()?.cause.id;
        (cause.kind() == Kind::Criterion).then_some(cause)
    }

    /// The shown validation reviews whose subject is `record`.
    fn reviews_of(&self, record: &Record) -> Vec<&'a Record> {
        self.records(&[Kind::Review])
            .into_iter()
            .filter(|review| {
                refs(review.body.get("subject_ref"))
                    .first()
                    .is_some_and(|subject| subject.id == record.header.id)
                    && text_at(&review.body, "kind") == Some("validation")
            })
            .collect()
    }

    /// `Why`: the reason for a change, and the hard criteria the decision
    /// names as conditions to verify rather than as satisfied.
    fn choice_why(&mut self, decision: &'a Record) {
        let body = &decision.body;
        if let Some(reason) = text_at(body, "change_reason") {
            let _ = writeln!(self.out, "- Changed because: {}", sentence(&prose(reason)));
        }
        let conditions: Vec<&Value> = body["hard_conditions"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        if conditions.is_empty() {
            self.line("- Conditions to verify: none; it treats every hard criterion as settled.");
            return;
        }
        for condition in conditions.iter().take(MAX_ITEMS) {
            let named = refs(condition.get("criterion_ref"))
                .first()
                .and_then(|reference| self.shown(reference.id))
                .map_or_else(
                    || "A hard criterion".to_owned(),
                    |criterion| self.bare(criterion),
                );
            let _ = writeln!(
                self.out,
                "- Condition to verify, {named}: {}",
                sentence(&or_not_recorded(text_at(condition, "reason")))
            );
        }
        more(&mut self.out, "", conditions.len(), MAX_ITEMS);
    }

    /// `Evidence`: each observation the decision cites, quoted; anything
    /// else it rests on, by title.
    fn choice_evidence(&mut self, decision: &'a Record) {
        let cited: Vec<&'a Record> = refs(decision.body.get("evidence_refs"))
            .into_iter()
            .filter_map(|reference| self.shown(reference.id))
            .collect();
        if cited.is_empty() {
            self.line("No evidence is cited.");
            return;
        }
        for record in cited.iter().take(MAX_LISTED) {
            if record.header.id.kind() == Kind::Observation {
                self.quoted_observation(record);
            } else {
                self.paragraph_break();
                let _ = writeln!(self.out, "- Also rests on: {}", self.title_sentence(record));
            }
        }
        more(&mut self.out, "", cited.len(), MAX_LISTED);
    }

    /// `Options considered`: which options are eligible, the table of each
    /// option against each criterion, the reasons for its unknown cells and
    /// any hard failure.
    fn options_considered(&mut self, decision: &'a Record, question: Id) {
        let options: Vec<&'a Record> = self
            .records(&[Kind::Option])
            .into_iter()
            .filter(|option| question_of(option) == Some(question))
            .collect();
        let (eligible, ruled_out): (Vec<&'a Record>, Vec<&'a Record>) = options
            .iter()
            .partition(|option| matches!(lifecycle(option), Some("eligible" | "proposed")));
        if options.is_empty() {
            self.line("No option is recorded or included.");
        } else if ruled_out.is_empty() {
            let _ = writeln!(
                self.out,
                "{} eligible: nothing recorded rules {} out.",
                match eligible.len() {
                    1 => "The one option is".to_owned(),
                    2 => "Both options are".to_owned(),
                    n => format!("All {} options are", count_words(n)),
                },
                if eligible.len() == 1 {
                    "it"
                } else {
                    "any of them"
                }
            );
        } else {
            for option in ruled_out.iter().take(MAX_ITEMS) {
                let state = self.state_words(option);
                let _ = writeln!(
                    self.out,
                    "- {} {}{}",
                    sentence(&self.title_sentence(option)),
                    if state.is_empty() {
                        "Ruled out."
                    } else {
                        &state
                    },
                    text_at(&option.body, "disposition_reason")
                        .map_or_else(String::new, |why| { format!(" {}", sentence(&prose(why))) })
                );
            }
            more(&mut self.out, "", ruled_out.len(), MAX_ITEMS);
        }
        let Some(table) = self.input.notes.consequences_table(question) else {
            return;
        };
        if table.rows.is_empty() || table.criteria.is_empty() {
            return;
        }
        self.out.push('\n');
        self.consequences(decision, question, table);
    }

    /// The table and the lines under it.
    fn consequences(&mut self, decision: &'a Record, question: Id, table: &ConsequencesTable) {
        let columns: Vec<usize> = (0..table.criteria.len())
            .filter(|index| {
                self.shown(table.criteria[*index].criterion_ref.id)
                    .is_some()
            })
            .collect();
        let shown_columns = columns.len();
        let columns: Vec<usize> = columns.into_iter().take(MAX_ITEMS).collect();
        let approved = caveats_approved(self.input.audience);
        let mut rows = Vec::new();
        for row in &table.rows {
            if self.shown(row.option_ref.id).is_none() {
                continue;
            }
            let hidden: Vec<usize> = columns
                .iter()
                .copied()
                .filter(|column| !cell_shown(self.input, &row.cells[*column]))
                .collect();
            if !hidden.is_empty() {
                let option = row.option_ref.id;
                if !approved {
                    let rests = hidden
                        .iter()
                        .flat_map(|column| comparisons(&row.cells[*column]));
                    self.input.omit(
                        Omission::new(Omitted::MatrixRow, omission_reason(self.input, rests))
                            .of(option)
                            .at(question.to_string()),
                    );
                    continue;
                }
                for column in &hidden {
                    self.input.omit(
                        Omission::new(
                            Omitted::MatrixCell,
                            omission_reason(self.input, comparisons(&row.cells[*column])),
                        )
                        .of(option)
                        .at(table.criteria[*column].criterion_ref.id.to_string()),
                    );
                }
            }
            rows.push(row);
        }
        let total_rows = rows.len();
        if rows.is_empty() {
            return;
        }
        rows.truncate(MAX_LISTED);
        let chosen = chosen_id(&decision.body);

        self.out.push_str("| Option |");
        for column in &columns {
            let criterion = &table.criteria[*column];
            let record = self.shown(criterion.criterion_ref.id);
            let name = record.map_or_else(String::new, |record| {
                crate::text::inline_text(&self.bare(record), NAME_CHARS)
            });
            let mut kind = match criterion.kind {
                CriterionKind::Hard => "hard".to_owned(),
                CriterionKind::Soft => "soft".to_owned(),
            };
            if let Some(limit) = record.and_then(|record| threshold_words(&record.body)) {
                let _ = write!(kind, ", {limit}");
            }
            if criterion.kind == CriterionKind::Soft
                && let Some(weight) =
                    record.and_then(|record| text_at(&record.body, "weight.value"))
            {
                let _ = write!(kind, ", weight {weight}");
            }
            let _ = write!(self.out, " {name} ({kind}) |");
        }
        self.out.push_str("\n|---|");
        for _ in &columns {
            self.out.push_str("---|");
        }
        self.out.push('\n');
        for row in &rows {
            let name = self
                .shown(row.option_ref.id)
                .map_or_else(String::new, |record| {
                    crate::text::inline_text(&self.bare(record), NAME_CHARS)
                });
            if chosen == Some(row.option_ref.id) {
                let _ = write!(self.out, "| **{name}**, chosen |");
            } else {
                let _ = write!(self.out, "| {name} |");
            }
            for column in &columns {
                let _ = write!(self.out, " {} |", self.cell_words(&row.cells[*column]));
            }
            self.out.push('\n');
        }
        if total_rows > rows.len() || shown_columns > columns.len() {
            let _ = writeln!(
                self.out,
                "\nThe table shows {} of {} options and {} of {} criteria.",
                rows.len(),
                total_rows,
                columns.len(),
                shown_columns
            );
        }

        // The reasons under the table, one line per reason, the options
        // that share it named together.
        let mut reasons: Vec<(String, String, Vec<String>)> = Vec::new();
        // A soft criterion's reasons, by criterion, fold into one line: only
        // the hard criteria decide eligibility (bn-aug0).
        let mut soft: Vec<(String, Vec<String>)> = Vec::new();
        let mut failures: Vec<String> = Vec::new();
        for column in &columns {
            let criterion = &table.criteria[*column];
            let Some(record) = self.shown(criterion.criterion_ref.id) else {
                continue;
            };
            let criterion_name = self.bare(record);
            for row in &rows {
                let cell = &row.cells[*column];
                if !cell_shown(self.input, cell) {
                    continue;
                }
                let option = self
                    .shown(row.option_ref.id)
                    .map_or_else(String::new, |record| self.bare(record));
                if criterion.kind == CriterionKind::Hard
                    && cell.outcome == Some(ComparisonOutcome::Fails)
                {
                    failures.push(format!(
                        "{option} fails the hard criterion {criterion_name}{}.",
                        if cell.state == CellState::Measured {
                            ""
                        } else {
                            ", but the evidence for that is not verified"
                        }
                    ));
                }
                let reason = match &cell.basis {
                    Some(investigation_core::evaluate::ComparisonBasis::Unknown { reason }) => {
                        Some(reason.clone())
                    }
                    _ => None,
                };
                if let Some(reason) = &reason
                    && criterion.kind != CriterionKind::Hard
                {
                    let text = super::answer::open_ended(&prose(reason)).to_owned();
                    match soft.iter_mut().find(|(name, _)| *name == criterion_name) {
                        Some((_, texts)) if !texts.contains(&text) => texts.push(text),
                        Some(_) => {}
                        None => soft.push((criterion_name.clone(), vec![text])),
                    }
                } else if let Some(reason) = reason {
                    match reasons
                        .iter_mut()
                        .find(|(name, text, _)| *name == criterion_name && *text == reason)
                    {
                        Some((_, _, options)) => options.push(option.clone()),
                        None => {
                            reasons.push((criterion_name.clone(), reason, vec![option.clone()]))
                        }
                    }
                }
                for reference in &cell.comparison_refs {
                    if let Some(comparison) = self.shown(reference.id) {
                        for caveat in self.input.caveats(comparison) {
                            reasons.push((
                                criterion_name.clone(),
                                caveat.text().to_owned(),
                                vec![option.clone()],
                            ));
                        }
                    }
                }
            }
        }
        if !reasons.is_empty() || !failures.is_empty() || !soft.is_empty() {
            self.out.push('\n');
        }
        for (criterion, reason, options) in reasons.iter().take(MAX_LISTED) {
            let _ = writeln!(
                self.out,
                "- {criterion}, {}: {}",
                listed(options),
                sentence(&prose(reason))
            );
        }
        more(&mut self.out, "", reasons.len(), MAX_LISTED);
        if !soft.is_empty() {
            let parts: Vec<String> = soft
                .iter()
                .take(MAX_LISTED)
                .map(|(criterion, texts)| format!("{criterion}: {}", texts.join("; ")))
                .collect();
            let _ = writeln!(
                self.out,
                "- Unknown on the soft criteria: {}",
                sentence(&parts.join(". "))
            );
        }
        for failure in failures.iter().take(MAX_ITEMS) {
            let _ = writeln!(self.out, "- {failure}");
        }
        more(&mut self.out, "", failures.len(), MAX_ITEMS);
    }

    /// One cell in a few words: "meets: 110 seconds; needs review".
    fn cell_words(&self, cell: &TableCell) -> String {
        if !cell_shown(self.input, cell) {
            return "not shown".to_owned();
        }
        if cell.state == CellState::Missing {
            return "not compared".to_owned();
        }
        let mut text = cell.outcome.map_or("unknown", outcome_words).to_owned();
        let mut details = Vec::new();
        if let Some(value) = &cell.value {
            details.push(format!("{} {}", value.decimal.as_str(), value.unit));
        }
        if let Some(
            investigation_core::evaluate::ComparisonBasis::Preference { statement }
            | investigation_core::evaluate::ComparisonBasis::Qualitative { statement },
        ) = &cell.basis
        {
            details.push(crate::text::inline_text(statement, NAME_CHARS));
        }
        if !details.is_empty() {
            let _ = write!(text, ": {}", details.join(", "));
        }
        match cell.state {
            CellState::NeedsReview => text.push_str("; needs review"),
            CellState::MeasuredUnverified => text.push_str("; its evidence is not verified"),
            CellState::Preference => text.push_str("; a preference"),
            _ => {}
        }
        crate::text::inline_text(&text, 2 * NAME_CHARS)
    }

    /// `Caveats and what would change this`.
    fn choice_caveats(&mut self, decision: &'a Record, question: Option<Id>) {
        let body = &decision.body;
        let mut any = false;
        let reversals: Vec<&Value> = body["reversal_conditions"]
            .as_array()
            .into_iter()
            .flatten()
            .collect();
        for reversal in reversals.iter().take(MAX_ITEMS) {
            any = true;
            let _ = writeln!(
                self.out,
                "- Would change it: {}",
                sentence(&or_not_recorded(text_at(reversal, "condition")))
            );
        }
        more(&mut self.out, "", reversals.len(), MAX_ITEMS);
        let assumptions: Vec<&'a Record> = refs(body.get("assumption_refs"))
            .into_iter()
            .filter_map(|reference| self.shown(reference.id))
            .take(MAX_ITEMS)
            .collect();
        for assumption in assumptions {
            any = true;
            let a = &assumption.body;
            let mut line = format!(
                "- It assumes: {}",
                sentence(&or_not_recorded(text_at(a, "claim")))
            );
            if let Some(status) = text_at(a, "status") {
                let _ = write!(line, " {}.", capital(&status.replace('_', " ")));
            }
            if let Some(consequence) = text_at(a, "consequence") {
                let _ = write!(line, " If not: {}", sentence(&prose(consequence)));
            }
            let _ = writeln!(self.out, "{line}");
        }
        let _ = writeln!(
            self.out,
            "- Reopen when: {}",
            sentence(&or_not_recorded(text_at(body, "reopen_trigger")))
        );
        self.acceptance_conditions(decision);
        any |= self.choice_warnings(decision, question);
        self.open_objections(decision);
        // Without an accepting review, the head already names the reviews.
        if !refs(decision.body.get("review_ref")).is_empty() {
            self.other_reviews(decision);
        }
        for blindspot in self.challenges_of(decision) {
            any = true;
            let findings: Vec<String> = blindspot.body["novel_gaps"]
                .as_array()
                .into_iter()
                .flatten()
                .filter_map(|finding| text_at(finding, "statement"))
                .take(MAX_ITEMS)
                .map(|text| sentence(&prose(text)))
                .collect();
            let verdict = text_at(&blindspot.body, "verdict").unwrap_or("not_recorded");
            let _ = writeln!(
                self.out,
                "- A challenge to {} {}{}",
                if refs(blindspot.body.get("subject_ref"))
                    .first()
                    .is_some_and(|subject| subject.id == decision.header.id)
                {
                    "this decision"
                } else {
                    "the earlier decision"
                },
                vocab::phrase_or_word(Of::Verdict, verdict),
                if findings.is_empty() {
                    ".".to_owned()
                } else {
                    format!(": {}", findings.join(" "))
                }
            );
        }
        let _ = any;
    }

    /// The blindspot reviews of this decision and of the one it replaced.
    fn challenges_of(&self, decision: &Record) -> Vec<&'a Record> {
        let mut subjects = vec![decision.header.id];
        subjects.extend(
            refs(decision.body.get("supersedes"))
                .first()
                .map(|reference| reference.id),
        );
        self.records(&[Kind::Review])
            .into_iter()
            .filter(|review| {
                text_at(&review.body, "kind") == Some("blindspot")
                    && refs(review.body.get("subject_ref"))
                        .first()
                        .is_some_and(|subject| subjects.contains(&subject.id))
            })
            .collect()
    }

    /// The hard criteria an accepted decision was accepted on as conditions,
    /// not as satisfied.
    fn acceptance_conditions(&mut self, decision: &Record) {
        let Some(challenges) = decision
            .body
            .get("acceptance_challenges")
            .filter(|value| !value.is_null())
        else {
            return;
        };
        let names: Vec<String> = refs(challenges.get("conditional_hard_criteria"))
            .into_iter()
            .filter_map(|reference| self.shown(reference.id))
            .map(|record| self.bare(record))
            .collect();
        if !names.is_empty() {
            let _ = writeln!(
                self.out,
                "- Accepted on conditions, not as satisfied: {}.",
                listed(&names)
            );
        }
        let uncertain = refs(challenges.get("uncertain_comparisons"))
            .into_iter()
            .filter(|reference| self.shown(reference.id).is_some())
            .count();
        if uncertain > 0 {
            let _ = writeln!(
                self.out,
                "- Accepted over {} uncertain comparison{}.",
                count_words(uncertain),
                if uncertain == 1 { "" } else { "s" }
            );
        }
    }

    /// Stale comparisons and open gaps, from shown records; whether any.
    fn choice_warnings(&mut self, decision: &'a Record, question: Option<Id>) -> bool {
        let mut any = false;
        let freshness = self.input.notes.effective(decision);
        let stale_decision =
            freshness.is_some_and(|freshness| freshness.freshness != Freshness::Current);
        if let Some(table) = question.and_then(|id| self.input.notes.consequences_table(id)) {
            let mut stale: Vec<String> = Vec::new();
            for criterion in &table.criteria {
                let out_of_date = table.rows.iter().any(|row| {
                    row.cells.iter().any(|cell| {
                        cell.criterion_ref.id == criterion.criterion_ref.id
                            && cell.state == CellState::NeedsReview
                            && cell_shown(self.input, cell)
                    })
                });
                if out_of_date && let Some(record) = self.shown(criterion.criterion_ref.id) {
                    stale.push(self.bare(record));
                }
            }
            let repeats = stale_decision
                && self
                    .stale_criterion(decision)
                    .and_then(|id| self.shown(id))
                    .is_some_and(|criterion| stale == [self.bare(criterion)]);
            if !stale.is_empty() && !repeats {
                any = true;
                let _ = writeln!(
                    self.out,
                    "- Out of date: the comparisons against {}{}.",
                    listed(&stale),
                    if stale_decision {
                        ", which the decision rests on"
                    } else {
                        ""
                    }
                );
            }
        }
        let mut seen: Vec<String> = Vec::new();
        for subject in std::iter::once(decision.header.id).chain(question) {
            for gap in self.input.notes.open_gaps(subject).into_iter().flatten() {
                if seen.contains(&gap.gap_id) || gap.rule_id.starts_with("freshness.") {
                    continue;
                }
                let read = gap
                    .subject_refs
                    .iter()
                    .chain(&gap.read_set)
                    .chain(gap.prerequisites.iter().flat_map(|p| &p.subject_refs))
                    .map(|reference| reference.id);
                if !self.input.admits(read, |reason| {
                    Omission::new(Omitted::Gap, reason)
                        .of(decision.header.id)
                        .at(gap.gap_id.clone())
                }) {
                    continue;
                }
                seen.push(gap.gap_id.clone());
                any = true;
                let effect = match gap.decision_effect.as_str() {
                    "could_flip_choice" => "It could change the choice.".to_owned(),
                    "could_discriminate" => "It could tell the options apart.".to_owned(),
                    other => sentence(&capital(&other.replace('_', " "))),
                };
                let _ = writeln!(
                    self.out,
                    "- Open gap: {} {effect}",
                    sentence(&prose(&gap.reason))
                );
            }
        }
        any
    }

    /// `## Earlier decisions`: superseded, withdrawn and rejected ones, one
    /// line each.
    fn earlier_decisions(&mut self, past: &[&'a Record]) {
        if past.is_empty() {
            return;
        }
        self.plain_heading("Earlier decisions");
        for decision in past.iter().take(MAX_LISTED) {
            let body = &decision.body;
            let what = match chosen_id(body).and_then(|id| self.shown(id)) {
                Some(option) => self.bare(option),
                None => self.bare(decision),
            };
            // What it was before it was replaced: accepted (with how many
            // hard criteria as conditions) or only proposed.
            let accepted = !refs(body.get("review_ref")).is_empty();
            let conditions = body["hard_conditions"].as_array().map_or(0, Vec::len);
            let mut line = format!(
                "- {what}: {}",
                match (accepted, conditions, lifecycle(decision)) {
                    (true, 0, _) => "accepted".to_owned(),
                    (true, 1, _) => "accepted on one condition".to_owned(),
                    (true, n, _) => format!("accepted on {} conditions", count_words(n)),
                    (false, _, Some("superseded")) => "proposed".to_owned(),
                    (false, _, word) => word.unwrap_or("recorded").replace('_', " "),
                }
            );
            let successor = refs(body.get("superseded_by")).first().copied();
            match successor.map(|reference| self.shown(reference.id)) {
                Some(Some(next)) => {
                    let _ = write!(line, ", then replaced by {}.", self.label(next));
                }
                // An accepted disclosure (bn-3aa9): the successor is not
                // named, only that there is one.
                Some(None) => line.push_str(", then replaced by a later decision."),
                None => line.push('.'),
            }
            if let Some(reason) = text_at(body, "change_reason") {
                let _ = write!(line, " Reason: {}", sentence(&prose(reason)));
            }
            let _ = writeln!(self.out, "{line}");
            self.caveats(decision, "  ");
        }
        more(&mut self.out, "", past.len(), MAX_LISTED);
    }
}

/// A criterion's threshold in words: "at most 60 seconds".
fn threshold_words(body: &Value) -> Option<String> {
    let threshold = body.get("threshold").filter(|value| !value.is_null())?;
    if text_at(threshold, "requirement").is_some() {
        return None;
    }
    let operator = match text_at(threshold, "operator")? {
        "at_most" => "at most",
        "at_least" => "at least",
        "less_than" => "less than",
        "greater_than" => "more than",
        "equal" | "equals" => "exactly",
        other => other,
    };
    // A measured threshold is a decimal with its unit; older forms keep a
    // bare number and the scale's unit.
    let value = threshold.get("value")?;
    let (number, unit) = match text_at(value, "decimal") {
        Some(decimal) => (decimal.to_owned(), text_at(value, "unit")),
        None => (
            value
                .as_str()
                .map(str::to_owned)
                .or_else(|| value.as_f64().map(|v| v.to_string()))?,
            None,
        ),
    };
    let unit = unit
        .or_else(|| text_at(body, "scale.unit"))
        .map_or_else(String::new, |unit| format!(" {unit}"));
    Some(format!("{operator} {number}{unit}"))
}
