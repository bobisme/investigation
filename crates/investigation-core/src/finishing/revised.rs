//! A live answer resting on a claim its source later revised (ADR 0037): the
//! Conclusion's support cites an Observation that a later Observation
//! revises (`revises`), and the Conclusion neither cites the reviser nor
//! names the reviser's ID in a caveat.
//!
//! Read from structure only: the Conclusion's `support_refs`,
//! `contradiction_refs` and `caveats`, and the `revises` links of the
//! case's Observations. No quote is read, and nothing says which passage is
//! right: the step asks the concluder to cite the revising passage, or to
//! record why the earlier claim still holds. Like the steps before it, it is
//! advice on the answer's content: it does not hold back a review, and it
//! stops once a review supports the answer, since an amend would make that
//! review stale.

use super::{Case, Draft, FinishingStepKind, TEXT, command};
use crate::{
    observation_revision::{self, Reviser},
    state::Record,
};

/// The rule of the step.
pub(super) const REVISED: &str = observation_revision::RESTS_ON_REVISED;

impl Case<'_> {
    /// One step for `conclusion` when its support rests on a revised claim.
    pub(super) fn revised_step(&self, conclusion: &Record, steps: &mut Vec<Draft>) {
        let open = observation_revision::rests_on_revised(
            self.state,
            self.case.header.id,
            &conclusion.body,
        );
        if open.is_empty() {
            return;
        }
        let id = conclusion.header.id;
        let concl = id.to_string();
        let mut revisers: Vec<&Reviser> = Vec::new();
        for (_, found) in &open {
            for reviser in found {
                if !revisers
                    .iter()
                    .any(|seen| seen.reference.id == reviser.reference.id)
                {
                    revisers.push(reviser);
                }
            }
        }
        let reviser_ids: Vec<String> = revisers
            .iter()
            .map(|reviser| reviser.reference.id.to_string())
            .collect();
        let rests: Vec<String> = open
            .iter()
            .map(|(earlier, found)| {
                format!(
                    "{earlier}, which {} revise{}",
                    found
                        .iter()
                        .map(|reviser| reviser.reference.id.to_string())
                        .collect::<Vec<_>>()
                        .join(", "),
                    if found.len() == 1 { "s" } else { "" }
                )
            })
            .collect();
        let mut cite = vec!["conclusion".to_owned(), "amend".to_owned(), concl.clone()];
        for reviser in &reviser_ids {
            cite.extend(["--add-support".to_owned(), reviser.clone()]);
        }
        cite.extend(["--reason".to_owned(), TEXT.to_owned()]);
        let caveat = [
            "conclusion".to_owned(),
            "amend".to_owned(),
            concl.clone(),
            "--add-caveat".to_owned(),
            TEXT.to_owned(),
            "--reason".to_owned(),
            TEXT.to_owned(),
        ];
        let mut subject_refs = vec![conclusion.reference()];
        subject_refs.extend(revisers.iter().map(|reviser| reviser.reference));
        steps.push(Draft {
            review_routes: None,
            step: FinishingStepKind::ReasoningMissing,
            rule_id: REVISED,
            mapped: false,
            reopens: false,
            ready: true,
            waits_for: None,
            open_inquiries: vec![],
            subject_refs,
            gap_subjects: vec![conclusion.reference()],
            summary: format!(
                "Conclusion {id} rests on {}: a later passage of the same source revises that claim, and the conclusion neither cites the revising observation nor names it in a caveat. Cite {} as support (the first command), or, if the earlier claim still holds, say why in a caveat that names {} (the second). The revision does not say which passage is right.",
                rests.join("; "),
                reviser_ids.join(", "),
                if reviser_ids.len() == 1 { "it" } else { "them" },
            ),
            reason: "A live answer's support cites an Observation that a later Observation of its source revises, and the answer does not cite the reviser or name it in a caveat, so a reader of the answer does not meet the source's later word. Both observations stay evidence of what the source said; this step does not say which is right.".into(),
            operation: "conclusion.amend",
            unresolved: vec!["reason".into()],
            commands: vec![
                command(
                    &cite.iter().map(String::as_str).collect::<Vec<_>>(),
                    "Cite the revising observation as support, so the answer rests on both passages of the source.",
                ),
                command(
                    &caveat.iter().map(String::as_str).collect::<Vec<_>>(),
                    "Or record why the earlier claim still holds in a caveat that names the revising observation's ID.",
                ),
            ],
            creation_sequence: conclusion.header.acceptance_sequence,
            sort: self.key(id),
        });
    }
}
