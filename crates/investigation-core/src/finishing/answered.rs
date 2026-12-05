//! A record against the answer that a later one answered (bn-ohe6): a
//! current assessment that contradicts what a live answer affirms, or
//! supports a rival it keeps open, while another current assessment of the
//! same hypothesis weighs newer evidence the other way, and the answer does
//! not name it as a contradiction. Support for a rival the answer rules out
//! is not a step: a current assessment contradicts that rival, so the
//! answer has weighed it and it does not count against the answer; `report
//! draft` still lists it.
//!
//! In close5 and close6, three Final answers hedged ("not established",
//! "the cause is unresolved") on such a record: an assessment of the first
//! source's counter-case, recorded before the follow-up explained it, that
//! nothing revised. The predicate is [`crate::answer_hedge::footing`]'s
//! `answered` list, so the step, the hedge warning and `report draft` read
//! one thing. It is read from structure only: the assessments' subject,
//! relation, evidence and record order, and the order in which the sources
//! of their evidence were acquired. No text is read, and nothing is
//! dismissed: the step asks whether the record still stands, and only a
//! supersede (or a retract) of it, or the answer naming it as a
//! contradiction, ends the step.

use std::collections::BTreeSet;

use super::{Case, Draft, FinishingStepKind, TEXT, command, refs_of};
use crate::{
    answer_hedge::{self, Answered},
    command::RevisionRef,
    identity::Id,
    state::Record,
};

/// The rule of the step.
pub(super) const ANSWERED: &str = "assessment.answered_later";
/// Placeholder for the relation that stands now.
pub const RELATION: &str = "RELATION";

/// Each answered record of each live conclusion of `case_id`, with the
/// conclusion, once per assessment: the first conclusion that names it.
pub fn answered_records(state: &crate::state::State, case_id: Id) -> Vec<(RevisionRef, Answered)> {
    let Some(case) = state
        .current(case_id)
        .filter(|record| record.header.case_id == case_id)
    else {
        return Vec::new();
    };
    Case::new(state, case, &[]).answered_records()
}

impl Case<'_> {
    pub(super) fn answered_records(&self) -> Vec<(RevisionRef, Answered)> {
        let mut seen: BTreeSet<Id> = BTreeSet::new();
        let mut found = Vec::new();
        for conclusion in &self.conclusions {
            let footing = answer_hedge::footing(
                self.state,
                self.case.header.id,
                &conclusion.body,
                Some(conclusion.header.id),
            );
            // Only a record that counts against the answer: support for a
            // rival the answer rules out on contrary evidence it has weighed
            // already, and report draft alone asks about it.
            for answered in footing.answered.into_iter().filter(|a| a.counts) {
                if seen.insert(answered.assessment) {
                    found.push((conclusion.reference(), answered));
                }
            }
        }
        found
    }

    /// Step 1 for answered records: one step per such assessment. Advice
    /// like steps 1 to 3: it does not hold back a review, and it stays
    /// after the answer is validated, since superseding an assessment
    /// leaves the answer's own words as they are.
    pub(super) fn answered_steps(&self, steps: &mut Vec<Draft>) {
        for (conclusion, answered) in self.answered_records() {
            let Some(record) = self.state.current(answered.assessment) else {
                continue;
            };
            steps.push(self.answered_step(conclusion, &answered, record));
        }
    }

    fn answered_step(
        &self,
        conclusion: RevisionRef,
        answered: &Answered,
        record: &Record,
    ) -> Draft {
        let id = answered.assessment;
        let target = id.to_string();
        let evidence: Vec<String> = answered.evidence.iter().map(Id::to_string).collect();
        let mut supersede = vec![
            "assessment".to_owned(),
            "supersede".to_owned(),
            target.clone(),
            "--relation".to_owned(),
            RELATION.to_owned(),
        ];
        for cited in &evidence {
            supersede.extend(["--evidence".to_owned(), cited.clone()]);
        }
        supersede.extend([
            "--reason".to_owned(),
            TEXT.to_owned(),
            "--why".to_owned(),
            TEXT.to_owned(),
        ]);
        // `--contradiction` replaces the list, so the command repeats what
        // the answer names now.
        let concl = conclusion.id.to_string();
        let mut keep = vec!["conclusion".to_owned(), "amend".to_owned(), concl.clone()];
        let mut named: Vec<String> = self
            .state
            .current(conclusion.id)
            .map(|record| refs_of(&record.body, "contradiction_refs"))
            .unwrap_or_default()
            .iter()
            .map(|reference| reference.id.to_string())
            .collect();
        for cited in &evidence {
            if !named.contains(cited) {
                named.push(cited.clone());
            }
        }
        for cited in &named {
            keep.extend(["--contradiction".to_owned(), cited.clone()]);
        }
        keep.extend(["--reason".to_owned(), TEXT.to_owned()]);
        let by: Vec<String> = answered.by.iter().map(Id::to_string).collect();
        let against = if answered.relation == "contradicts" {
            format!(
                "contradicts {}, which conclusion {concl} affirms",
                answered.hypothesis
            )
        } else {
            format!(
                "supports {}, a rival of conclusion {concl}",
                answered.hypothesis
            )
        };
        let mut subject_refs = vec![record.reference(), conclusion];
        subject_refs.extend(
            answered
                .by
                .iter()
                .filter_map(|id| self.state.current(*id).map(Record::reference)),
        );
        Draft {
            review_routes: None,
            step: FinishingStepKind::ReasoningMissing,
            rule_id: ANSWERED,
            mapped: false,
            reopens: false,
            ready: true,
            waits_for: None,
            open_inquiries: vec![],
            subject_refs,
            gap_subjects: vec![record.reference()],
            summary: format!(
                "Assessment {id} {against}; {} later weigh{} newer evidence the other way, and nothing revised {id}. Is it still current? If it no longer stands, supersede it with the judgement that stands now (the first command); if it does, name its evidence against the answer (the second), so the answer says it weighed it.",
                by.join(", "),
                if by.len() == 1 { "s" } else { "" },
            ),
            reason: "A current assessment against the answer, or for its rival, was recorded before a later assessment of the same hypothesis weighed newer evidence the other way, and nothing revised it, so the case still counts it against the answer and a hedge can rest on it. It is not dismissed: only a supersede or retract of it, or the answer naming it as a contradiction, settles it.".into(),
            operation: "assessment.supersede",
            unresolved: vec!["relation".into(), "rationale".into()],
            commands: vec![
                command(
                    &supersede.iter().map(String::as_str).collect::<Vec<_>>(),
                    "If it no longer stands: replace it with the judgement of its evidence that stands now (non_diagnostic, inconclusive, or the opposite relation), saying why in --why.",
                ),
                command(
                    &keep.iter().map(String::as_str).collect::<Vec<_>>(),
                    "Or, if it still stands: name its evidence against the answer (each flag replaces the list, so it repeats what the answer names now), and keep any hedge it justifies.",
                ),
            ],
            creation_sequence: record.header.acceptance_sequence,
            sort: self.key(id),
        }
    }
}
