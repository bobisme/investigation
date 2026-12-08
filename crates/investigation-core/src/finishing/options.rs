//! Options of an answered choice that the case never weighed (bn-yni5): a
//! recorded Option of a question that a live answer answers, still
//! `proposed` (no disposition recorded: not eligible, ruled out, withdrawn
//! or superseded) and not the option a live Decision selects.
//!
//! In a choice question each option is a rival of the answer. An option the
//! case records but never disposes of is a rival the report can leave out
//! without anything noticing (close5: four of five lost rivals were options
//! of architecture choices). One predicate, [`option_openings`], feeds the
//! finishing step (`option.unaddressed`, step 2 with the open explanations),
//! the blindspot check of the same name and the report draft's "What else
//! we considered" slot, so they cannot disagree.
//!
//! Only structured fields are read: the Option records, their `question_ref`
//! and `lifecycle`, the Decisions' `choice`, and the Comparisons' `outcome`.
//! No option name is parsed out of text. A Hypothesis records no link to an
//! Option, so whether one argues for an option is not read; the option's
//! own disposition is its rule-out.

use std::collections::BTreeSet;

use serde_json::Value;

use super::{
    Case, Draft, FinishingStepKind, OPTIONS, TEXT, accounts, command, field, lifecycle_of,
};
use crate::{
    command::RevisionRef,
    gap_rules::{content, exact_ref, is_retracted},
    identity::{Id, Kind},
    state::{Record, State},
};

/// Placeholder for the criterion that rules an option out.
pub const CRIT_ID: &str = "CRIT_ID";

/// An option of a question that a live answer answers (bn-yni5).
#[derive(Clone, Debug, Eq, PartialEq)]
pub struct AnsweredOption {
    /// The option, at its current revision.
    pub option: RevisionRef,
    /// The question it is an option of.
    pub question: Id,
    /// Its lifecycle: proposed, eligible, ruled_out, withdrawn or superseded.
    pub lifecycle: String,
    /// A live Decision selects it.
    pub selected: bool,
    /// Active criteria of its question that a current Comparison says it
    /// fails, hard ones first: what a rule-out can cite.
    pub failed_criteria: Vec<RevisionRef>,
}

impl AnsweredOption {
    /// Still proposed and not the chosen one: the record does not say
    /// whether it was set aside or is still a contender.
    pub fn unaddressed(&self) -> bool {
        self.lifecycle == "proposed" && !self.selected
    }
}

/// Every option of a question that a live answer of `case_id` answers, in
/// creation order. Empty when the case records no live answer.
pub fn answered_options(state: &State, case_id: Id) -> Vec<AnsweredOption> {
    let Some(case) = state
        .current(case_id)
        .filter(|record| record.header.case_id == case_id)
    else {
        return Vec::new();
    };
    let facts = Case::new(state, case, &[]);
    let answered = facts.answered_questions();
    facts.answered_options(&answered)
}

/// The [`AnsweredOption`]s of `case_id` that are unaddressed: what the
/// finishing rule and the blindspot check `option.unaddressed` report.
pub fn option_openings(state: &State, case_id: Id) -> Vec<AnsweredOption> {
    answered_options(state, case_id)
        .into_iter()
        .filter(AnsweredOption::unaddressed)
        .collect()
}

impl<'a> Case<'a> {
    /// The questions the live answers of the case answer: what each live
    /// Conclusion answers (as the finishing steps read it) and each live
    /// Decision's question.
    pub(super) fn answered_questions(&self) -> BTreeSet<Id> {
        let account_records = self.account_records();
        let accounts = accounts(&account_records);
        let mut answered = BTreeSet::new();
        for conclusion in &self.conclusions {
            answered.extend(self.read_answer(&accounts, conclusion).questions);
        }
        for decision in &self.decisions {
            answered.extend(
                exact_ref(field(content(&decision.body), "question_ref"))
                    .map(|reference| reference.id),
            );
        }
        answered
    }

    pub(super) fn answered_options(&self, answered: &BTreeSet<Id>) -> Vec<AnsweredOption> {
        if answered.is_empty() {
            return Vec::new();
        }
        let selected: BTreeSet<Id> = self
            .decisions
            .iter()
            .filter_map(|decision| {
                let choice = field(&decision.body, "choice")?;
                (choice.get("kind").and_then(Value::as_str) == Some("select"))
                    .then(|| exact_ref(choice.get("option_ref")))
                    .flatten()
                    .map(|reference| reference.id)
            })
            .collect();
        self.records
            .iter()
            .filter(|record| record.header.id.kind() == Kind::Option)
            .filter_map(|option| {
                let question = exact_ref(field(&option.body, "question_ref"))?.id;
                answered.contains(&question).then(|| AnsweredOption {
                    option: option.reference(),
                    question,
                    lifecycle: lifecycle_of(option).to_owned(),
                    selected: selected.contains(&option.header.id),
                    failed_criteria: self.failed_criteria(option, question),
                })
            })
            .collect()
    }

    /// Active criteria of `question` that a current Comparison says
    /// `option` fails, hard ones first, each once.
    fn failed_criteria(&self, option: &Record, question: Id) -> Vec<RevisionRef> {
        let mut found: Vec<(bool, RevisionRef)> = Vec::new();
        for comparison in &self.records {
            if comparison.header.id.kind() != Kind::Comparison
                || is_retracted(&comparison.body)
                || field(&comparison.body, "outcome").and_then(Value::as_str) != Some("fails")
                || exact_ref(field(&comparison.body, "option_ref"))
                    .is_none_or(|reference| reference.id != option.header.id)
            {
                continue;
            }
            let Some(criterion) = exact_ref(field(&comparison.body, "criterion_ref"))
                .and_then(|reference| self.state.current(reference.id))
            else {
                continue;
            };
            if lifecycle_of(criterion) != "active"
                || exact_ref(field(&criterion.body, "question_ref"))
                    .is_none_or(|reference| reference.id != question)
                || found.iter().any(|(_, seen)| seen.id == criterion.header.id)
            {
                continue;
            }
            let hard = field(&criterion.body, "kind").and_then(Value::as_str) == Some("hard");
            found.push((hard, criterion.reference()));
        }
        // Stable: hard criteria first, each group in comparison order.
        found.sort_by_key(|(hard, _)| !hard);
        found.into_iter().map(|(_, reference)| reference).collect()
    }

    /// Step 2 for options: one step per option of an answered question that
    /// has no disposition. Advice like the other step-2 rules: it does not
    /// hold back a review, since no answer cites a non-selected option's
    /// lifecycle, so disposing it later changes nothing a review read.
    pub(super) fn option_steps(&self, answered: &BTreeSet<Id>, steps: &mut Vec<Draft>) {
        for opening in self
            .answered_options(answered)
            .into_iter()
            .filter(AnsweredOption::unaddressed)
        {
            let Some(option) = self.state.current(opening.option.id) else {
                continue;
            };
            let id = opening.option.id;
            let target = id.to_string();
            let (rule_out, purpose) = match opening.failed_criteria.first() {
                Some(criterion) => (
                    criterion.id.to_string(),
                    format!(
                        "Rule the option out on {}, the criterion a current comparison says it fails, and say why in the reason.",
                        criterion.id
                    ),
                ),
                None => (
                    CRIT_ID.to_owned(),
                    "Rule the option out, naming the active criterion of its question that rules it out (option list and show name them)."
                        .to_owned(),
                ),
            };
            // bn-1bpy: name the question by its wording, and say whether a
            // decision settles it, so the step reads as that question's and
            // not as the next step of other work.
            let wording = self
                .state
                .current(opening.question)
                .and_then(|record| field(&record.body, "wording").and_then(Value::as_str))
                .unwrap_or_default();
            let settled = if self.decisions.iter().any(|decision| {
                exact_ref(field(content(&decision.body), "question_ref"))
                    .is_some_and(|reference| reference.id == opening.question)
            }) {
                "decided"
            } else {
                "answered by a conclusion, with no decision recorded"
            };
            let label = field(&option.body, "description")
                .and_then(Value::as_str)
                .unwrap_or_default();
            steps.push(Draft {
                review_routes: None,
                step: FinishingStepKind::AlternativeOpen,
                rule_id: OPTIONS,
                mapped: false,
                reopens: false,
                ready: true,
                waits_for: None,
                open_inquiries: vec![],
                subject_refs: vec![opening.option],
                gap_subjects: vec![opening.option],
                summary: format!(
                    "Option {id} (\"{label}\") of question {} (\"{wording}\", {settled}) is still proposed: rule it out (the first command) or mark it eligible and say why (the second), so the report names it by its label with its state. This step belongs to that question only; it is not a step of work on another question.",
                    opening.question
                ),
                reason: "An option of a question that the case answers has no disposition and is not the chosen one, so the record does not say whether it was set aside or is still a contender, and a report can leave this rival out.".into(),
                operation: "option.disposition",
                unresolved: vec!["lifecycle".into(), "reason".into()],
                commands: vec![
                    command(
                        &[
                            "option",
                            "dispose",
                            &target,
                            "--lifecycle",
                            "ruled_out",
                            "--criterion",
                            &rule_out,
                            "--reason",
                            TEXT,
                        ],
                        &purpose,
                    ),
                    command(
                        &[
                            "option",
                            "dispose",
                            &target,
                            "--lifecycle",
                            "eligible",
                            "--reason",
                            TEXT,
                        ],
                        "Or mark it eligible and say why: a contender not chosen, what is still unknown about it, or that it is the answer's own choice (decision propose records the choice itself).",
                    ),
                ],
                creation_sequence: option.header.acceptance_sequence,
                sort: self.key(id),
            });
        }
    }
}
