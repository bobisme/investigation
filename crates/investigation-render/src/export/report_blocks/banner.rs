//! The draft banner of a report whose case is not closed (ADR 0028 item 8,
//! bn-hs4l): "**Draft.** N steps stand between this and a final answer:",
//! one numbered line per kind of finishing step, then "Next step:".
//!
//! The steps are `next`'s, as `investigation_core::finishing` computes them
//! on the pinned snapshot (`inv.finishing.v1`); the renderer only words
//! them. A step whose subject the audience may not see is neither counted
//! nor listed. The banner is written last, when every answer and choice has
//! its label, and put where the status line goes.

use super::plain::{capital, listed};
use super::*;
use crate::export::{ReportState, ReportStatus};
use investigation_core::final_status::{self, FinalBlocker};
use investigation_core::finishing::{FinishingStatus, FinishingStep, FinishingStepKind as Step};
use investigation_view::vocab::{self, Of};

impl<'a> Report<'_, 'a> {
    /// The banner of a case that is not closed (bn-3hne: as a
    /// [`ReportStatus`], which the report writes as Markdown and `export`
    /// and `report` print as plain lines).
    pub(super) fn banner_status(&self, status: &str) -> ReportStatus {
        let case = self.input.case.case_id();
        let next = format!("`investigation --case {case} next`");
        let draft = |rest: String, next_step: Option<String>| ReportStatus {
            state: ReportState::Draft,
            lead: "Draft.".to_owned(),
            rest,
            steps: Vec::new(),
            next_step,
        };
        let Some(finishing) = self.input.finishing else {
            let state = vocab::phrase_or_word(Of::Case, status);
            return draft(
                format!(
                    "The case is {}; what follows may change.",
                    state.trim_end_matches('.').to_lowercase()
                ),
                None,
            );
        };
        if finishing.status == FinishingStatus::NoAnswer {
            return draft(
                "No answer is recorded yet; what follows may change.".to_owned(),
                Some(format!("Next step: {next} names it.")),
            );
        }
        let shown: Vec<&FinishingStep> = finishing
            .steps
            .iter()
            .filter(|step| {
                step.subject_refs
                    .first()
                    .is_some_and(|subject| self.shown(subject.id).is_some())
            })
            .collect();
        let mut kinds: Vec<Step> = shown.iter().map(|step| step.step).collect();
        kinds.dedup();
        // Step 8 turns on material work and on whether a retrospective
        // covers it, and a withheld record can change either. When the
        // export withholds anything, the line is decided from what the
        // audience sees: no retrospective shown, and material work shown or
        // an answer still to review. So a withheld record never adds,
        // removes or hides it.
        if !self.input.inclusion.exclusions().is_empty() {
            let reviewing = kinds.contains(&Step::AnswerNotReviewed);
            let material = reviewing
                || investigation_core::finishing::material_work(self.state(), case)
                    .iter()
                    .any(|revision| self.shown(revision.id).is_some());
            let recorded = self
                .records(&[Kind::Retrospective])
                .iter()
                .any(|record| text_at(&record.body, "status") == Some("recorded"));
            kinds.retain(|kind| *kind != Step::RetrospectiveMissing);
            if material && !recorded && kinds.contains(&Step::CaseNotClosed) {
                kinds.push(Step::RetrospectiveMissing);
                kinds.sort();
            }
        }
        let mut lines: Vec<String> = Vec::new();
        for kind in kinds {
            let steps: Vec<&FinishingStep> = shown
                .iter()
                .copied()
                .filter(|step| step.step == kind)
                .collect();
            if let Some(line) = self.banner_line(kind, &steps) {
                lines.push(line);
            }
        }
        let record = self.input.kind.name == "decision-record";
        let goal = if record {
            "a final decision"
        } else {
            "a final answer"
        };
        // A decision record with no accepted choice says so first (ADR 0028
        // sample, bn-aug0).
        let lead = if record
            && !self
                .records(&[Kind::Decision])
                .iter()
                .any(|decision| text_at(&decision.body, "lifecycle") == Some("accepted"))
        {
            "Draft: no accepted choice."
        } else {
            "Draft."
        };
        let rest = match lines.len() {
            0 => "The case is not closed; what follows may change.".to_owned(),
            1 => format!("1 step stands between this and {goal}:"),
            n => format!("{n} steps stand between this and {goal}:"),
        };
        let first = shown.iter().find(|step| step.ready);
        let next_step = match first.and_then(|step| self.next_words(step)) {
            Some(words) => format!("Next step: {words}. {next} prints the command."),
            None => format!("Next step: {next} names what can be done now."),
        };
        ReportStatus {
            state: ReportState::Draft,
            lead: lead.to_owned(),
            rest,
            steps: lines,
            next_step: Some(next_step),
        }
    }

    /// What stands between a closed case and "Final.", as `report draft`
    /// and `report check` read it (ADR 0035 item 4; bn-i2dd): each shown
    /// current conclusion that has an open objection, needs review or is
    /// not validated.
    ///
    /// A case closed without an answer (inconclusive, abandoned or
    /// superseded) claims none, so an unvalidated conclusion does not keep
    /// it from "Final." with that outcome (ADR 0028 item 8).
    fn closed_blockers(&self) -> Vec<FinalBlocker> {
        let case = self.input.case.case_id();
        let unanswered = self.case_record().is_some_and(|record| {
            matches!(
                text_at(&record.body, "closure_outcome")
                    .map(wire)
                    .as_deref(),
                Some("inconclusive" | "abandoned" | "superseded")
            )
        });
        if unanswered {
            return Vec::new();
        }
        let conclusions = final_status::current_conclusions(self.state(), case, |record| {
            self.shown(record.header.id).is_some()
        });
        final_status::final_blockers(self.state(), case, &conclusions)
            .into_iter()
            .filter(|blocker| *blocker != FinalBlocker::NotClosed)
            .collect()
    }

    /// The submitted report for this export's audience, when it is shown:
    /// the latest current one.
    fn submitted_report(&self) -> Option<&'a Record> {
        self.records(&[Kind::Report])
            .into_iter()
            .filter(|report| {
                text_at(&report.body, "audience") == Some(self.input.audience.as_str())
            })
            .max_by_key(|report| report.header.acceptance_sequence)
    }

    /// Whether a closed case's report opens with "Final.": nothing stands
    /// in the way and the submitted report, if any, is not a Draft.
    pub(super) fn closed_final(&self) -> bool {
        self.closed_blockers().is_empty()
            && self
                .submitted_report()
                .is_none_or(|report| text_at(&report.body, "stance") != Some("draft"))
    }

    /// The status of a closed case that is not final (bn-i2dd): "Draft.",
    /// how and when it closed, and why it is not final, so it never says
    /// "Final." while `report draft` or the submitted report says Draft.
    /// `how` is "Closed as answered on DAY".
    pub(super) fn closed_status(&self, how: &str) -> ReportStatus {
        let case = self.input.case.case_id();
        let mut reasons: Vec<String> = Vec::new();
        for blocker in self.closed_blockers() {
            reasons.push(match blocker {
                FinalBlocker::Objection {
                    conclusion,
                    objections,
                } => {
                    let shown: Vec<String> = objections
                        .iter()
                        .filter(|id| self.shown(**id).is_some())
                        .map(|id| code(&id.to_string()))
                        .collect();
                    let count = objections.len();
                    let what = if count == 1 {
                        "an open objection".to_owned()
                    } else {
                        format!("{count} open objections")
                    };
                    let ids = if shown.is_empty() {
                        String::new()
                    } else {
                        format!(" ({})", shown.join(", "))
                    };
                    format!("{} has {what}{ids}", self.banner_name(conclusion))
                }
                FinalBlocker::NeedsReview(conclusion) => {
                    let name = self.banner_name(conclusion);
                    match self
                        .shown(conclusion)
                        .and_then(|record| self.stale_cause(record))
                    {
                        Some(cause) => format!("{name} needs review: {cause}"),
                        None => format!("{name} needs review"),
                    }
                }
                FinalBlocker::NotValidated { conclusion, .. } => {
                    format!("{} is not validated", self.banner_name(conclusion))
                }
                FinalBlocker::NotClosed => continue,
            });
        }
        let report = self
            .submitted_report()
            .map(|report| (report.header.id, text_at(&report.body, "stance")));
        let rest = if reasons.is_empty() {
            match report {
                Some((id, _)) => format!(
                    "{how}. The submitted report {} is a Draft; nothing else stands between \
                     this and a final answer.",
                    code(&id.to_string())
                ),
                None => format!("{how}."),
            }
        } else {
            let mut rest = format!("{how}, but not final: {}.", reasons.join("; "));
            match report {
                Some((id, Some("draft"))) => {
                    let _ = write!(
                        rest,
                        " The submitted report {} is a Draft.",
                        code(&id.to_string())
                    );
                }
                Some((id, Some("final"))) => {
                    let _ = write!(
                        rest,
                        " The submitted report {} says Final; it was checked before this.",
                        code(&id.to_string())
                    );
                }
                _ => {}
            }
            rest
        };
        let next_step = if reasons.is_empty() {
            format!(
                "Next step: `investigation --case {case} report draft` gives the status line \
                 of a Final report."
            )
        } else {
            format!("Next step: `investigation --case {case} next` names what can be done now.")
        };
        ReportStatus {
            state: ReportState::Draft,
            lead: "Draft.".to_owned(),
            rest,
            steps: Vec::new(),
            next_step: Some(next_step),
        }
    }

    /// How the body names an answer or a choice: "the answer" when it is
    /// the only one, else its label.
    fn banner_name(&self, id: Id) -> String {
        if self.lone.contains(&id) {
            return match id.kind() {
                Kind::Decision => "the choice".to_owned(),
                _ if self.findings => "the finding".to_owned(),
                _ => "the answer".to_owned(),
            };
        }
        self.id_text(id)
    }

    fn banner_names(&self, steps: &[&FinishingStep], kind: Kind) -> Vec<String> {
        let mut names: Vec<String> = Vec::new();
        for step in steps {
            if let Some(subject) = step.subject_refs.first()
                && subject.id.kind() == kind
            {
                let name = self.banner_name(subject.id);
                if !names.contains(&name) {
                    names.push(name);
                }
            }
        }
        names
    }

    /// How many proposals `ids` are, when they are every shown current
    /// proposal and nothing else: the banner then says "Both proposals" or
    /// "Neither proposal" (bn-aug0).
    fn every_proposal(&self, ids: &[Id]) -> Option<usize> {
        let proposals: BTreeSet<Id> = self
            .records(&[Kind::Decision])
            .iter()
            .filter(|decision| text_at(&decision.body, "lifecycle") == Some("proposed"))
            .map(|decision| decision.header.id)
            .collect();
        let named: BTreeSet<Id> = ids.iter().copied().collect();
        (!named.is_empty() && named == proposals).then_some(named.len())
    }

    /// One numbered line: the steps of one kind, in words.
    fn banner_line(&self, kind: Step, steps: &[&FinishingStep]) -> Option<String> {
        let answers = || {
            let mut names = self.banner_names(steps, Kind::Conclusion);
            names.extend(self.banner_names(steps, Kind::Decision));
            names
        };
        // "X has" or "X and Y have".
        let verb = |names: &[String], one: &str, many: &str| {
            format!(
                "{} {}",
                capital(&joined(names)),
                if names.len() == 1 { one } else { many }
            )
        };
        Some(match kind {
            Step::ReasoningMissing => {
                // bn-ohe6: an assessment against the answer that a later one
                // answered is a step of the same kind, worded on its own.
                let (answered, missing): (Vec<&FinishingStep>, Vec<&FinishingStep>) = steps
                    .iter()
                    .copied()
                    .partition(|step| step.rule_id == "assessment.answered_later");
                let mut parts: Vec<String> = Vec::new();
                if !missing.is_empty() {
                    let mut names = self.banner_names(&missing, Kind::Conclusion);
                    names.extend(self.banner_names(&missing, Kind::Decision));
                    let (has, their) = if names.len() == 1 {
                        ("has", "its explanation")
                    } else {
                        ("have", "their explanations")
                    };
                    parts.push(format!(
                        "{} {has} no recorded reasoning: no assessment weighs the evidence for \
                         {their}.",
                        capital(&joined(&names))
                    ));
                }
                let stale = self.banner_names(&answered, Kind::Assessment);
                if !stale.is_empty() {
                    parts.push(format!(
                        "{} {} against the answer although a later assessment weighs newer \
                         evidence the other way: is {} still current?",
                        capital(&joined(&stale)),
                        if stale.len() == 1 { "counts" } else { "count" },
                        if stale.len() == 1 { "it" } else { "each" },
                    ));
                }
                if parts.is_empty() {
                    return None;
                }
                parts.join(" ")
            }
            Step::AlternativeOpen => {
                let mut open: Vec<String> = Vec::new();
                for step in steps {
                    for subject in &step.subject_refs {
                        if subject.id.kind() == Kind::Hypothesis
                            && let Some(hypothesis) = self.shown(subject.id)
                        {
                            let title = self.title_sentence(hypothesis);
                            if !open.contains(&title) {
                                open.push(title);
                            }
                        }
                    }
                }
                match open.as_slice() {
                    [] => return None,
                    [one] => format!("One alternative is still open: {one}"),
                    many => format!(
                        "{} alternatives are still open: {}",
                        many.len(),
                        many.join(" ")
                    ),
                }
            }
            Step::ChangeConditionMissing => {
                let names = answers();
                if names.len() == 1 {
                    format!(
                        "{} records nothing that would change it.",
                        capital(&names[0])
                    )
                } else {
                    format!(
                        "{} record nothing that would change them.",
                        capital(&joined(&names))
                    )
                }
            }
            Step::AnswerNeedsReview => {
                let mut stale: Vec<String> = Vec::new();
                let mut stale_ids: Vec<Id> = Vec::new();
                let mut causes: Vec<String> = Vec::new();
                let mut disputed: Vec<String> = Vec::new();
                for step in steps {
                    let Some(record) = step.subject_refs.first().and_then(|s| self.shown(s.id))
                    else {
                        continue;
                    };
                    let name = self.banner_name(record.header.id);
                    if step.rule_id == "conclusion.disputed" {
                        if !disputed.contains(&name) {
                            disputed.push(name);
                        }
                        continue;
                    }
                    if !stale.contains(&name) {
                        stale.push(name);
                        stale_ids.push(record.header.id);
                    }
                    if let Some(cause) = self.stale_cause(record)
                        && !causes.contains(&cause)
                    {
                        causes.push(cause);
                    }
                }
                let mut parts: Vec<String> = Vec::new();
                if !stale.is_empty() {
                    let mut part = match self.every_proposal(&stale_ids) {
                        Some(1) => "The proposal needs review".to_owned(),
                        Some(2) => "Both proposals need review".to_owned(),
                        Some(n) => format!("All {n} proposals need review"),
                        None => verb(&stale, "needs review", "need review"),
                    };
                    if causes.is_empty() {
                        part.push('.');
                    } else {
                        let mut causes = causes.join("; ");
                        if stale.len() > 1 {
                            causes = causes.replace(" after it was ", " after they were ");
                        }
                        let _ = write!(part, ": {causes}.");
                    }
                    parts.push(part);
                }
                if !disputed.is_empty() {
                    parts.push(format!(
                        "{}: an open objection challenges it.",
                        verb(&disputed, "is disputed", "are disputed")
                    ));
                }
                parts.join(" ")
            }
            Step::HardCriterionUnknown => {
                let mut criteria: Vec<String> = Vec::new();
                for step in steps {
                    if let Some(criterion) = step
                        .subject_refs
                        .first()
                        .filter(|subject| subject.id.kind() == Kind::Criterion)
                        .and_then(|subject| self.shown(subject.id))
                    {
                        criteria.push(self.bare(criterion));
                    }
                }
                let accepted = self.banner_names(steps, Kind::Decision);
                let mut parts: Vec<String> = Vec::new();
                match criteria.as_slice() {
                    [] => {}
                    [one] => parts.push(format!(
                        "A hard criterion is unknown for every option: {one}. An unknown result \
                         is not a pass."
                    )),
                    many => parts.push(format!(
                        "{} hard criteria are unknown for every option: {}. An unknown result is \
                         not a pass.",
                        many.len(),
                        many.join("; ")
                    )),
                }
                if !accepted.is_empty() {
                    parts.push(format!(
                        "{} with a hard criterion still unknown.",
                        verb(&accepted, "was accepted", "were accepted")
                    ));
                }
                if parts.is_empty() {
                    return None;
                }
                parts.join(" ")
            }
            Step::AnswerNotReviewed => {
                let conclusions = self.banner_names(steps, Kind::Conclusion);
                let decisions = self.banner_names(steps, Kind::Decision);
                let mut parts: Vec<String> = Vec::new();
                if !conclusions.is_empty() {
                    parts.push(format!(
                        "{}.",
                        verb(
                            &conclusions,
                            "has not been reviewed",
                            "have not been reviewed"
                        )
                    ));
                }
                if !decisions.is_empty() {
                    let ids: Vec<Id> = steps
                        .iter()
                        .filter_map(|step| step.subject_refs.first())
                        .filter(|subject| subject.id.kind() == Kind::Decision)
                        .map(|subject| subject.id)
                        .collect();
                    parts.push(match self.every_proposal(&ids) {
                        Some(1) => "The proposal is not accepted.".to_owned(),
                        Some(2) => "Neither proposal is accepted.".to_owned(),
                        Some(n) => format!("None of the {n} proposals is accepted."),
                        None => format!(
                            "{}.",
                            verb(&decisions, "is not accepted", "are not accepted")
                        ),
                    });
                }
                parts.join(" ")
            }
            Step::QuestionOpen => {
                let open = steps.len();
                let all = self.records(&[Kind::Question]).len();
                match (open, all) {
                    (1, 1) => "The question is still open.".to_owned(),
                    (1, _) => "One question is still open.".to_owned(),
                    (n, _) => format!("{n} questions are still open."),
                }
            }
            Step::RetrospectiveMissing => "No retrospective is recorded.".to_owned(),
            Step::CaseNotClosed => "The case is not closed.".to_owned(),
        })
    }

    /// The first step that can be taken now, as the words after "Next
    /// step:".
    fn next_words(&self, step: &FinishingStep) -> Option<String> {
        let subject = step.subject_refs.first()?;
        Some(match step.step {
            Step::ReasoningMissing if step.rule_id == "assessment.answered_later" => format!(
                "say whether {} still stands: supersede it, or name its evidence against the answer",
                self.banner_name(subject.id)
            ),
            Step::ReasoningMissing => "assess the evidence for the confirmed explanation".into(),
            Step::AlternativeOpen => "settle the open alternative, by ruling it out with its \
                                      evidence or keeping it with a reason"
                .into(),
            Step::ChangeConditionMissing => {
                format!(
                    "say what observation would change {}",
                    self.banner_name(subject.id)
                )
            }
            Step::AnswerNeedsReview => format!(
                "review {} again against what changed",
                self.banner_name(subject.id)
            ),
            Step::HardCriterionUnknown => match self.shown(subject.id) {
                Some(criterion) if subject.id.kind() == Kind::Criterion => format!(
                    "record how each option fares against {}",
                    lower_first(&self.bare(criterion))
                ),
                _ => "record the missing comparison, or keep the choice conditional".into(),
            },
            Step::AnswerNotReviewed if subject.id.kind() == Kind::Decision => format!(
                "review {} and accept it on that review",
                self.banner_name(subject.id)
            ),
            Step::AnswerNotReviewed => format!(
                "review {} and validate it on that review",
                self.banner_name(subject.id)
            ),
            Step::QuestionOpen => "resolve the open question".into(),
            Step::RetrospectiveMissing => "record the retrospective".into(),
            Step::CaseNotClosed => "close the case".into(),
        })
    }
}

/// Names as one phrase: labels of one kind read "Answers 2, 3 and 5", in
/// number order; anything else is listed as it comes.
fn joined(names: &[String]) -> String {
    let parsed: Vec<(&str, u64)> = names
        .iter()
        .filter_map(|name| {
            let (word, number) = name.rsplit_once(' ')?;
            Some((word, number.parse().ok()?))
        })
        .collect();
    let word = parsed.first().map(|(word, _)| *word);
    if names.len() > 1
        && parsed.len() == names.len()
        && parsed.iter().all(|(each, _)| Some(*each) == word)
    {
        let mut numbers: Vec<u64> = parsed.iter().map(|(_, number)| *number).collect();
        numbers.sort_unstable();
        let numbers: Vec<String> = numbers.iter().map(u64::to_string).collect();
        return format!("{}s {}", word.unwrap_or_default(), listed(&numbers));
    }
    listed(names)
}

/// `text` with its first letter in lower case, unless the first word looks
/// like a name or an acronym (a second capital in it).
pub(super) fn lower_first(text: &str) -> String {
    let word = text.split_whitespace().next().unwrap_or_default();
    if word.chars().skip(1).any(char::is_uppercase) {
        return text.to_owned();
    }
    let mut chars = text.chars();
    match chars.next() {
        Some(first) => first.to_lowercase().chain(chars).collect(),
        None => String::new(),
    }
}
