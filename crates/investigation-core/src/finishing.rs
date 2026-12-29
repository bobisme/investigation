//! The finishing steps of a case (bn-2p6n, ADR 0031): what stands between a
//! recorded answer and a closed case, in the order of the work, each with the
//! command that takes it and the case's real IDs filled in.
//!
//! Plan §7 makes `next` the advisor for the next useful step. Recording an
//! answer is not the end of an investigation: the answer names its reasoning
//! and rivals, a review checks it, its question is resolved, a retrospective
//! records what the work taught, and the case closes. This module derives
//! those steps from recorded fields only, once, for every surface:
//!
//! - the gap rules emit one gap for each step that can be taken now (the
//!   finishing rules of [`crate::gap_rules::FINISHING_RULES`]), so `next`,
//!   `frontier` and `gaps explain` show them;
//! - `next` ranks those gaps below every other gap, in the order of the work;
//! - [`FinishingSteps`] lists every step, the ones that wait on an earlier
//!   step too, for the draft banner of a report (ADR 0028 item 8, bn-hs4l)
//!   and the closing `Next:` line of a batch receipt.
//!
//! Nothing here is a gate: a step is advice, and every command it names is an
//! ordinary write that keeps its own checks. Steps appear only once the case
//! records an answer (a live Conclusion or a Decision), so an exploring case
//! is not asked to finish. A closed case has none, unless an answer has an
//! open objection or a validation that went stale after the close
//! (bn-26ba): then the first step reopens the case, and the steps of the
//! open case follow it ([`FinishingStatus::Reopen`]).
//!
//! What a conclusion confirms, rules out and leaves open is read from
//! `investigation_view::account` (ADR 0029), the derivation every read
//! surface shares, so a step and the report cannot disagree about a rival.

use std::collections::{BTreeMap, BTreeSet};

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::Value;

use crate::{
    command::RevisionRef,
    gap_rules::{
        GAP_RULE_VERSION, Gap, GapStatus, content, exact_ref, field, is_live, is_retracted,
    },
    identity::{Id, Kind},
    inherited_trust::{Session, SessionSource},
    state::{Record, State},
    wire::Failure,
};

pub const FINISHING_VERSION: &str = "inv.finishing.v1";

/// One kind of finishing step. The variants are in the order of the work
/// (ADR 0028 item 8), and [`FinishingStepKind::order`] numbers them.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Ord, PartialOrd, Hash, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FinishingStepKind {
    /// An answer confirms an explanation that no current assessment supports;
    /// or a current assessment against it, or for its rival, was answered by
    /// a later one on newer evidence and nothing revised it (bn-ohe6,
    /// `assessment.answered_later`).
    ReasoningMissing,
    /// An explanation of the answered question is still open: the answer
    /// neither confirms nor rules it out and no other current answer confirms
    /// it uncontested, or every current assessment
    /// contradicts it and it is still proposed or active.
    AlternativeOpen,
    /// An answer records nothing that would change it.
    ChangeConditionMissing,
    /// An answer or a choice needs review or is disputed.
    AnswerNeedsReview,
    /// An accepted choice has an unresolved hard-criterion cell, or a
    /// proposed one answers a question where a hard criterion is unknown
    /// for every option.
    HardCriterionUnknown,
    /// An answer is not validated, or a choice is not accepted.
    AnswerNotReviewed,
    /// A question is still open.
    QuestionOpen,
    /// The case's material work has no current retrospective.
    RetrospectiveMissing,
    /// The case is not closed.
    CaseNotClosed,
}

impl FinishingStepKind {
    /// 1 to 9, the position of the kind in the order of the work.
    pub fn order(self) -> u8 {
        self as u8 + 1
    }

    pub fn as_str(self) -> &'static str {
        match self {
            Self::ReasoningMissing => "reasoning_missing",
            Self::AlternativeOpen => "alternative_open",
            Self::ChangeConditionMissing => "change_condition_missing",
            Self::AnswerNeedsReview => "answer_needs_review",
            Self::HardCriterionUnknown => "hard_criterion_unknown",
            Self::AnswerNotReviewed => "answer_not_reviewed",
            Self::QuestionOpen => "question_open",
            Self::RetrospectiveMissing => "retrospective_missing",
            Self::CaseNotClosed => "case_not_closed",
        }
    }
}

/// The case's material work: the revisions whose presence makes `case
/// close` ask for a retrospective, and so step 8. A report counts step 8
/// only when its audience sees some of them, or an answer still to review
/// (bn-hs4l).
pub fn material_work(state: &State, case_id: Id) -> Vec<RevisionRef> {
    crate::retrospective_ops::material_revisions(state, case_id)
}

/// The finishing step kind of a gap rule, for a rule this module emits or
/// maps; `None` for any other rule.
pub fn step_kind(rule_id: &str) -> Option<FinishingStepKind> {
    Some(match rule_id {
        REASONING | answered::ANSWERED | revised::REVISED => FinishingStepKind::ReasoningMissing,
        RIVALS | CONTRADICTED | OPTIONS => FinishingStepKind::AlternativeOpen,
        NOTHING_WOULD_CHANGE => FinishingStepKind::ChangeConditionMissing,
        "freshness.needs_review" | "conclusion.disputed" => FinishingStepKind::AnswerNeedsReview,
        "decision.accepted_with_unresolved_hard_cell" | HARD_CELL_UNKNOWN | HARD_CELL_MISSING => {
            FinishingStepKind::HardCriterionUnknown
        }
        CANDIDATE | REVIEW_READY | DECISION_PROPOSED => FinishingStepKind::AnswerNotReviewed,
        QUESTION_OPEN => FinishingStepKind::QuestionOpen,
        RETROSPECTIVE => FinishingStepKind::RetrospectiveMissing,
        CLOSE => FinishingStepKind::CaseNotClosed,
        _ => return None,
    })
}

/// The rank of a finishing rule in `next`: 0 for every other rule, else
/// 1 + the order of its step. `next` puts every other gap first.
pub fn finishing_rank(rule_id: &str) -> u8 {
    if !crate::gap_rules::FINISHING_RULES.contains(&rule_id) {
        return 0;
    }
    step_kind(rule_id).map_or(0, FinishingStepKind::order)
}

const REASONING: &str = "conclusion.no_recorded_reasoning";
const RIVALS: &str = "conclusion.rivals_unaddressed";
const CONTRADICTED: &str = "hypothesis.contradicted_still_live";
/// An option of an answered question with no disposition (bn-yni5).
const OPTIONS: &str = "option.unaddressed";
const NOTHING_WOULD_CHANGE: &str = "conclusion.nothing_would_change_it";
const CANDIDATE: &str = "conclusion.candidate_not_in_review";
const REVIEW_READY: &str = "conclusion.review_ready_not_validated";
const DECISION_PROPOSED: &str = "decision.proposed_not_accepted";
const QUESTION_OPEN: &str = "question.answer_recorded_but_open";
const RETROSPECTIVE: &str = "case.ready_to_close_without_retrospective";
const CLOSE: &str = "case.answered_not_closed";
const HARD_CELL_UNKNOWN: &str = "decision.hard_criterion_cell_unknown";
const HARD_CELL_MISSING: &str = "decision.hard_criterion_cell_missing";

/// Where a case stands on the way to a final answer.
#[derive(Clone, Copy, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(rename_all = "snake_case")]
pub enum FinishingStatus {
    /// No live Conclusion or Decision is recorded: nothing to finish yet.
    NoAnswer,
    /// An answer is recorded and the case is not closed.
    Draft,
    /// The case is closed, with whatever outcome, and nothing recorded
    /// since asks to reopen it.
    Final,
    /// The case is closed, but an answer has an open objection or a
    /// validation that needs review (bn-26ba): the first step reopens the
    /// case to act on it, and the steps of the open case follow. Nothing
    /// reopens it on its own.
    Reopen,
}

/// One command of a step: the words after the program and its global
/// `--workspace` and `--case` flags. Real record IDs are filled in; each
/// word of `fill` is a placeholder the caller replaces with its own text or
/// choice (a reason, a verdict, the review a previous command created).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishingCommand {
    pub args: Vec<String>,
    pub fill: Vec<String>,
    pub purpose: String,
}

/// One step between the case and a final answer.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishingStep {
    /// 1-based position in [`FinishingSteps::steps`].
    pub position: usize,
    pub step: FinishingStepKind,
    /// The gap rule that reports this step.
    pub rule_id: String,
    /// True when the step can be taken now; the gap rules then emit
    /// `gap_id`. False when it waits for an earlier step (`waits_for`) or
    /// an open inquiry (`open_inquiry_refs`).
    pub ready: bool,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap_id: Option<String>,
    /// The emitted gap's status: `deferred` when advice feedback deferred it.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub gap_status: Option<GapStatus>,
    #[serde(skip_serializing_if = "Option::is_none")]
    pub waits_for: Option<FinishingStepKind>,
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub open_inquiry_refs: Vec<RevisionRef>,
    /// The answer, hypothesis, question or case the step is about first,
    /// then the records it names.
    pub subject_refs: Vec<RevisionRef>,
    /// One sentence that names the records by ID.
    pub summary: String,
    /// The commands that take the step, in order.
    pub commands: Vec<FinishingCommand>,
    /// On an answer no one but its author has reviewed (bn-13gs), or one
    /// that someone else has reviewed without supporting it and that needs
    /// a review again (bn-3t9d): the honest ways to the review the step
    /// needs, and what the report then says.
    #[serde(skip_serializing_if = "Option::is_none")]
    pub review_routes: Option<ReviewRoutes>,
}

/// The ways to review an answer that only its author has acted on
/// (bn-13gs), or that someone else reviewed without supporting it
/// (bn-3t9d): hand it to another reviewer, or record a self-review, which
/// is recorded as such, keeps its low-independence warning and is
/// disclosed in the report with the earlier reviews. Neither changes a
/// gate: the validation or acceptance that follows checks the review as it
/// always does.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewRoutes {
    /// The actor who recorded the answer.
    pub author: String,
    /// Who has reviewed the answer, and which routes are open.
    pub summary: String,
    /// The reviews of the answer by someone other than its author, none of
    /// which supports its current version (bn-3t9d).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub earlier_reviews: Vec<EarlierReview>,
    /// The open objections on the answer: each route's review names them
    /// with `--answers`, and a supporting review resolves them (bn-3t9d).
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub answers: Vec<RevisionRef>,
    /// Another reviewer reviews the answer from a handoff.
    pub independent: ReviewRoute,
    /// The author reviews the answer and records it as a self-review.
    /// Absent while someone else's review or objection disputes the
    /// current version: a self-review would overrule it alone
    /// (`self_review_withheld` says so).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub self_review: Option<ReviewRoute>,
    /// Why there is no self-review route, and what opens it: an amendment
    /// of the answer for what the others found (bn-3t9d).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub self_review_withheld: Option<String>,
    /// The case's other live answers that await a review by someone other
    /// than their author (bn-1s0p). The independent route's handoff covers
    /// them in the same pass, one `review submit` each: a review of a
    /// conclusion does not check a Decision's choice, and a review of the
    /// choice does not check the conclusion.
    #[serde(skip_serializing_if = "Vec::is_empty")]
    pub also_review: Vec<RevisionRef>,
    /// The open objections on the answer that someone other than its author
    /// raised (bn-1xjf). A supporting self-review that answers them resolves
    /// them on the author's word alone, so the self-review route, while
    /// offered, is not a step the author must take or excuse before a Draft.
    #[serde(skip)]
    pub others_objections: Vec<Id>,
}

/// A review of an answer by someone other than its author (bn-3t9d).
#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct EarlierReview {
    pub review_ref: RevisionRef,
    /// The actor who recorded the review.
    pub reviewer: String,
    /// `supports`, `objects` or `inconclusive`.
    pub verdict: String,
    /// The version of the answer the review read.
    pub subject_ref: RevisionRef,
}

/// One way to the review of [`ReviewRoutes`].
#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct ReviewRoute {
    /// The commands, in order. The step's later commands (validate or
    /// accept on `REV_ID`) follow either route.
    pub commands: Vec<FinishingCommand>,
    /// The file the first command's output is saved to, when it is a
    /// handoff (`brief > review.md`).
    #[serde(skip_serializing_if = "Option::is_none")]
    pub save_output_to: Option<String>,
    /// How the review is recorded.
    pub recorded_as: String,
    /// The sentence the report then gives the answer's review.
    pub report_says: String,
}

/// Every finishing step of one case, in the order of the work.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct FinishingSteps {
    pub schema_version: String,
    /// The gap rule version whose finishing rules these steps follow.
    pub rule_version: String,
    pub case_id: Id,
    pub status: FinishingStatus,
    /// The live Conclusions and Decisions the steps finish.
    pub answer_refs: Vec<RevisionRef>,
    pub steps: Vec<FinishingStep>,
}

impl FinishingSteps {
    /// The first step that can be taken now.
    pub fn next_step(&self) -> Option<&FinishingStep> {
        self.steps.iter().find(|step| step.ready)
    }

    /// The live answers that await a review by someone other than their
    /// author (bn-1s0p): the subject of each step with review routes, once
    /// each, in step order.
    pub fn awaiting_review(&self) -> Vec<RevisionRef> {
        let mut answers: Vec<RevisionRef> = Vec::new();
        for step in &self.steps {
            if step.review_routes.is_some()
                && let Some(subject) = step.subject_refs.first()
                && !answers.iter().any(|seen| seen.id == subject.id)
            {
                answers.push(*subject);
            }
        }
        answers
    }

    /// One handoff reviews every answer that awaits a review by someone
    /// other than its author (bn-1s0p). In close6, four architecture runs
    /// stayed open because reviewers reviewed the conclusion and nobody
    /// reviewed the proposed Decision. A Decision adds a choice (the
    /// option, the criteria and the comparisons it rests on) that a review
    /// of the conclusion does not check, so the choice is not accepted on
    /// the conclusion's review; instead each independent route names the
    /// other answers and gives the other reviewer one `review submit` for
    /// each, after its own.
    fn review_together(&mut self) {
        let awaiting = self.awaiting_review();
        if awaiting.len() < 2 {
            return;
        }
        for step in &mut self.steps {
            let Some(own) = step.subject_refs.first().copied() else {
                continue;
            };
            let Some(routes) = step.review_routes.as_mut() else {
                continue;
            };
            let others: Vec<RevisionRef> = awaiting
                .iter()
                .filter(|other| other.id != own.id)
                .copied()
                .collect();
            for other in &others {
                let target = other.id.to_string();
                let why = if other.id.kind() == Kind::Decision {
                    format!(
                        "In the same pass, the other reviewer reviews {target} too: a Decision adds a choice (its option, criteria and comparisons) that a review of {own} does not check, and it is accepted only on a review of its own.",
                        own = own.id
                    )
                } else {
                    format!(
                        "In the same pass, the other reviewer reviews {target} too: each answer is validated or accepted only on a review of its own."
                    )
                };
                routes.independent.commands.push(command(
                    &[
                        "--actor",
                        REVIEWER,
                        "review",
                        "submit",
                        &target,
                        "--verdict",
                        VERDICT,
                        "--method",
                        TEXT,
                        "--isolation",
                        "fresh_context_unblinded",
                    ],
                    &why,
                ));
            }
            routes.summary.push_str(&format!(
                " {} also {} a review by someone other than {}author; hand them to the same reviewer in one pass, one review submit each.",
                ids_text(&others),
                if others.len() == 1 { "awaits" } else { "await" },
                if others.len() == 1 { "its " } else { "their " },
            ));
            routes.also_review = others;
        }
    }

    /// The self-review routes as a reviewer who declares `declared` would
    /// record them (bn-1xjf): when that session recorded no revision of the
    /// answer, and every revision declared a session, the review is not in
    /// the same session, so the route declares `fresh_context_unblinded`
    /// (with `--work-kind self_review`). A session that recorded a revision,
    /// a revision recorded with no declared session, or no declared session
    /// now keeps `same_session_self_review`. `ledger` holds the sessions the
    /// case's journal events declared.
    pub fn for_session(
        &mut self,
        state: &State,
        declared: Option<&Session>,
        ledger: &dyn SessionSource,
    ) {
        let Some(declared) = declared else {
            return;
        };
        for step in &mut self.steps {
            let Some(routes) = step.review_routes.as_mut() else {
                continue;
            };
            let Some(answer) = routes
                .self_review
                .as_ref()
                .and_then(|route| route.commands.first())
                .and_then(|command| command.args.get(2))
                .and_then(|word| word.parse::<Id>().ok())
            else {
                continue;
            };
            let Some(current) = state.current(answer) else {
                continue;
            };
            let elsewhere = (1..=current.header.revision.0).all(|revision| {
                state
                    .revision(RevisionRef {
                        id: answer,
                        revision,
                    })
                    .and_then(|record| ledger.session_reads(record.header.acceptance_sequence))
                    .is_some_and(|reads| reads.session != *declared)
            });
            if elsewhere {
                routes.self_review = Some(self_review_route(
                    answer,
                    &routes.answers,
                    &routes.earlier_reviews,
                    FRESH_CONTEXT_UNBLINDED,
                ));
            }
        }
    }

    /// The steps `actor` can take now (bn-3nbw), in order: what a Draft
    /// report must take or give a reason for. `None` when the acting actor
    /// is not known: then a step only the answer's author may take does not
    /// count.
    pub fn takeable_by<'s>(&'s self, actor: Option<&str>) -> Vec<&'s FinishingStep> {
        self.steps
            .iter()
            .filter(|step| step.takeable_by(actor))
            .collect()
    }
}

impl FinishingStep {
    /// Whether `actor` can take this step now (bn-3nbw). A step that waits
    /// for an earlier step or an open inquiry cannot be taken yet, and one
    /// that advice feedback deferred already records why it waits. A step
    /// whose first command is its review and that has review routes
    /// (bn-13gs, bn-3t9d) is the acting actor's only through the
    /// self-review: when that route is open, the actor is the answer's
    /// author, and the review would not settle an open objection someone
    /// else raised (bn-1xjf). The other route is a review by another actor,
    /// and while someone else disputes the answer only they or another
    /// reviewer can move it: an objection needs its raiser or a reviewer
    /// other than the author, so the self-review that would answer it stays
    /// an option `next` offers, not a step a Draft must excuse. A routed step whose first command is something the actor
    /// can run first (a `case reopen`, a re-pin, a request for review) is
    /// theirs to start. Every other step (an amend, a validation on a review
    /// that already supports the answer, a resolve, a retrospective, the
    /// close) any actor can take.
    pub fn takeable_by(&self, actor: Option<&str>) -> bool {
        if !self.ready || self.gap_status == Some(GapStatus::Deferred) {
            return false;
        }
        let Some(routes) = &self.review_routes else {
            return true;
        };
        let review_first = self.commands.first().is_none_or(|command| {
            command
                .args
                .starts_with(&["review".to_owned(), "submit".to_owned()])
        });
        !review_first
            || (routes.self_review.is_some()
                && routes.others_objections.is_empty()
                && actor
                    .is_some_and(|actor| crate::header::same_actor_identity(actor, &routes.author)))
    }

    /// The commands that take the step for `actor`: the step's commands,
    /// with the self-review route's review in place of the step's generic
    /// `review submit` when the step has review routes and `actor` is the
    /// answer's author.
    pub fn commands_for_taker(&self, actor: Option<&str>) -> Vec<FinishingCommand> {
        let Some(own) = self
            .review_routes
            .as_ref()
            .filter(|routes| {
                actor.is_some_and(|actor| crate::header::same_actor_identity(actor, &routes.author))
            })
            .and_then(|routes| routes.self_review.as_ref())
        else {
            return self.commands.clone();
        };
        let mut commands = Vec::with_capacity(self.commands.len());
        let mut replaced = false;
        for command in &self.commands {
            if !replaced
                && command
                    .args
                    .starts_with(&["review".to_owned(), "submit".to_owned()])
            {
                commands.extend(own.commands.iter().cloned());
                replaced = true;
            } else {
                commands.push(command.clone());
            }
        }
        if !replaced {
            commands.splice(0..0, own.commands.iter().cloned());
        }
        commands
    }
}

/// The current assessments that contradict `hypothesis`, and the evidence
/// they cite, each record once at its current revision (bn-1ane): what
/// `hypothesis dispose --lifecycle rejected_within_scope` cites when the
/// caller names no evidence. Retracted and superseded assessments do not
/// count, as the finishing step reads them.
pub fn contradicting_evidence(
    state: &State,
    hypothesis: Id,
) -> (Vec<RevisionRef>, Vec<RevisionRef>) {
    let mut assessments = Vec::new();
    let mut evidence: Vec<RevisionRef> = Vec::new();
    for assessment in state.records() {
        if assessment.header.id.kind() != Kind::Assessment
            || status_of(assessment) != "current"
            || is_retracted(&assessment.body)
            || exact_ref(field(&assessment.body, "subject_ref"))
                .is_none_or(|subject| subject.id != hypothesis)
            || field(&assessment.body, "relation").and_then(Value::as_str) != Some("contradicts")
        {
            continue;
        }
        assessments.push(assessment.reference());
        for cited in refs_of(&assessment.body, "evidence_refs") {
            if let Some(current) = state.current(cited.id)
                && !evidence.iter().any(|seen| seen.id == cited.id)
            {
                evidence.push(current.reference());
            }
        }
    }
    (assessments, evidence)
}

/// The finishing steps of `case_id` in `state`. `gaps` is the case's gap
/// inventory from the same state: steps that existing rules already report
/// (an answer that needs review, a disputed one, an accepted choice with an
/// unresolved hard cell) are taken from it, and each ready step names its
/// gap and that gap's status.
pub fn finishing_steps(state: &State, case_id: Id, gaps: &[Gap]) -> FinishingSteps {
    let plan = Plan::build(state, case_id, gaps);
    let steps = plan
        .steps
        .into_iter()
        .enumerate()
        .map(|(index, draft)| {
            let gap_id = draft
                .ready
                .then(|| crate::gap_rules::gap_id_for(state, draft.rule_id, &draft.gap_subjects));
            let gap_status = gap_id
                .as_ref()
                .and_then(|id| gaps.iter().find(|gap| &gap.gap_id == id))
                .map(|gap| gap.status);
            let mut step = draft.into_step(index + 1);
            step.gap_id = gap_id;
            step.gap_status = gap_status;
            step
        })
        .collect();
    let mut finishing = FinishingSteps {
        schema_version: FINISHING_VERSION.into(),
        rule_version: GAP_RULE_VERSION.into(),
        case_id,
        status: plan.status,
        answer_refs: plan.answers,
        steps,
    };
    finishing.review_together();
    finishing
}

/// The finishing steps of `case_id` as the state stands, for a surface that
/// has no gap inventory at hand, such as a batch receipt. The gap rules run
/// only when the case records an answer: on a closed case too, whose answer
/// may have an open objection or a stale validation (bn-26ba).
pub fn case_finishing_steps(state: &State, case_id: Id) -> Result<FinishingSteps, Failure> {
    let with_answer = state.current(case_id).is_some()
        && state.records().any(|record| {
            record.header.case_id == case_id
                && match record.header.id.kind() {
                    Kind::Conclusion => live_conclusion(record),
                    Kind::Decision => live_decision(record),
                    _ => false,
                }
        });
    let gaps = if with_answer {
        crate::gap_rules::case_gaps(state, case_id)?
    } else {
        Vec::new()
    };
    Ok(finishing_steps(state, case_id, &gaps))
}

/// The ready steps of the finishing rules, as the gap rules emit them. The
/// steps mapped from other rules are not returned: those rules emit their
/// own gaps.
pub(crate) fn ready_finishing_steps(state: &State, case_id: Id, gaps: &[Gap]) -> Vec<ReadyStep> {
    Plan::build(state, case_id, gaps)
        .steps
        .into_iter()
        .filter(|step| step.ready && !step.mapped)
        .map(|step| ReadyStep {
            rule_id: step.rule_id,
            subject_refs: step.gap_subjects,
            reason: step.reason,
            operation: step.operation,
            unresolved_fields: step.unresolved,
            creation_sequence: step.creation_sequence,
        })
        .collect()
}

/// A ready finishing step, as a gap rule emits it.
pub(crate) struct ReadyStep {
    pub(crate) rule_id: &'static str,
    pub(crate) subject_refs: Vec<RevisionRef>,
    pub(crate) reason: String,
    pub(crate) operation: &'static str,
    pub(crate) unresolved_fields: Vec<String>,
    pub(crate) creation_sequence: u64,
}

/// A step while the plan is built.
struct Draft {
    step: FinishingStepKind,
    rule_id: &'static str,
    /// Reported by another rule, which emits its own gap.
    mapped: bool,
    /// The step that reopens a closed case first (bn-26ba): it leads.
    reopens: bool,
    ready: bool,
    waits_for: Option<FinishingStepKind>,
    open_inquiries: Vec<RevisionRef>,
    subject_refs: Vec<RevisionRef>,
    /// The subjects of the gap the step emits, which name its gap ID.
    gap_subjects: Vec<RevisionRef>,
    summary: String,
    /// The gap's reason: why the step matters, in one or two sentences.
    reason: String,
    operation: &'static str,
    unresolved: Vec<String>,
    commands: Vec<FinishingCommand>,
    review_routes: Option<ReviewRoutes>,
    creation_sequence: u64,
    /// Order within one kind: the creation key of the first subject.
    sort: (Kind, usize, Id),
}

impl Draft {
    /// A ready step that validates an answer on the review that supports it.
    fn validates_on_review(&self) -> bool {
        self.ready && self.rule_id == REVIEW_READY && self.operation == "conclusion.validate"
    }

    fn into_step(self, position: usize) -> FinishingStep {
        FinishingStep {
            position,
            step: self.step,
            rule_id: self.rule_id.into(),
            ready: self.ready,
            gap_id: None,
            gap_status: None,
            waits_for: self.waits_for,
            open_inquiry_refs: self.open_inquiries,
            subject_refs: self.subject_refs,
            summary: self.summary,
            commands: self.commands,
            review_routes: self.review_routes,
        }
    }
}

struct Plan {
    status: FinishingStatus,
    answers: Vec<RevisionRef>,
    steps: Vec<Draft>,
}

/// Placeholders, as the commands' help spells their values.
const TEXT: &str = "TEXT";
const WHY: &str = "WHY";
const VERDICT: &str = "VERDICT";
const ISOLATION: &str = "ISOLATION";
/// The review a later command of the same step cites.
pub const REV_ID: &str = "REV_ID";
/// The retrospective the close cites.
pub const RETRO_ID: &str = "RETRO_ID";
const NAME: &str = "NAME";
/// The actor of another reviewer (bn-13gs), such as `agent:reviewer`.
const REVIEWER: &str = "REVIEWER";
/// The file a handoff for another reviewer is saved to (bn-13gs).
pub const HANDOFF_FILE: &str = "review.md";
const DISPOSITION: &str = "DISPOSITION";
/// How an option fares against a criterion: meets, fails, partially_meets,
/// unknown or not_applicable.
const OUTCOME: &str = "OUTCOME";

fn command(argv: &[&str], purpose: &str) -> FinishingCommand {
    let placeholders = [
        TEXT,
        WHY,
        VERDICT,
        ISOLATION,
        REV_ID,
        RETRO_ID,
        NAME,
        DISPOSITION,
        OUTCOME,
        REVIEWER,
        options::CRIT_ID,
        answered::RELATION,
    ];
    let mut fill = Vec::new();
    for word in argv {
        if placeholders.contains(word) && !fill.iter().any(|seen: &String| seen == word) {
            fill.push((*word).to_owned());
        }
    }
    FinishingCommand {
        args: argv.iter().map(|word| (*word).to_owned()).collect(),
        fill,
        purpose: purpose.into(),
    }
}

/// The isolation of a review in the session that recorded its subject.
const SAME_SESSION_SELF_REVIEW: &str = "same_session_self_review";
/// The isolation of a review in another session that saw its subject.
const FRESH_CONTEXT_UNBLINDED: &str = "fresh_context_unblinded";

/// The author's self-review route to the review of `id` (bn-13gs,
/// bn-3t9d), declaring `isolation`: `same_session_self_review`, or
/// `fresh_context_unblinded` when the reviewer declares a session that
/// recorded no revision of the answer (bn-1xjf), with `--work-kind
/// self_review` so the review is still recorded as the author's own. Its
/// review answers `answers` (`--answers`), and the report names
/// `earlier_reviews`.
fn self_review_route(
    id: Id,
    answers: &[RevisionRef],
    earlier_reviews: &[EarlierReview],
    isolation: &str,
) -> ReviewRoute {
    let what = if id.kind() == Kind::Decision {
        "choice"
    } else {
        "answer"
    };
    let target = id.to_string();
    let mut argv: Vec<&str> = vec![
        "review",
        "submit",
        &target,
        "--verdict",
        VERDICT,
        "--method",
        TEXT,
        "--isolation",
        isolation,
    ];
    let same_session = isolation == SAME_SESSION_SELF_REVIEW;
    if !same_session {
        argv.extend(["--work-kind", "self_review"]);
    }
    let answer_ids: Vec<String> = answers.iter().map(|o| o.id.to_string()).collect();
    for objection in &answer_ids {
        argv.extend(["--answers", objection]);
    }
    let answering = if answers.is_empty() {
        String::new()
    } else {
        format!(
            " --answers names each open objection ({}); with --verdict supports the review resolves them.",
            ids_text(answers)
        )
    };
    let self_says = if earlier_reviews.is_empty() {
        investigation_view::vocab::review_head(Some(isolation), true)
    } else {
        let verdicts: Vec<&str> = earlier_reviews
            .iter()
            .map(|review| review.verdict.as_str())
            .collect();
        investigation_view::vocab::review_head_after_others(Some(isolation), &verdicts, &[])
    };
    let recorded_as = if same_session {
        "A self-review: isolation same_session_self_review and kind self_review, shown with its \
         low-independence warning wherever the review is read."
            .to_owned()
    } else {
        format!(
            "A self-review in a separate session: isolation {isolation}, as the session you \
             declare recorded no version of the {what}, and kind self_review, shown with its \
             low-independence warning wherever the review is read."
        )
    };
    ReviewRoute {
        commands: vec![command(
            &argv,
            &format!(
                "Review your own {what} against its cited evidence and record it as a self-review.{answering}"
            ),
        )],
        save_output_to: None,
        recorded_as,
        report_says: format!("{self_says}."),
    }
}

/// Owned words as the borrowed words [`command`] takes.
fn words(argv: &[String]) -> Vec<&str> {
    argv.iter().map(String::as_str).collect()
}

fn status_of(record: &Record) -> &str {
    field(&record.body, "status")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn lifecycle_of(record: &Record) -> &str {
    field(&record.body, "lifecycle")
        .and_then(Value::as_str)
        .unwrap_or_default()
}

fn refs_of(body: &Value, key: &str) -> Vec<RevisionRef> {
    field(body, key)
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|value| exact_ref(Some(value)))
        .collect()
}

fn ids_text(refs: &[RevisionRef]) -> String {
    refs.iter()
        .map(|reference| reference.id.to_string())
        .collect::<Vec<_>>()
        .join(", ")
}

/// IDs as alternatives: "a", "a or b", "a, b or c".
fn alternatives_text(refs: &[RevisionRef]) -> String {
    let ids: Vec<String> = refs
        .iter()
        .map(|reference| reference.id.to_string())
        .collect();
    match ids.split_last() {
        Some((last, rest)) if !rest.is_empty() => format!("{} or {last}", rest.join(", ")),
        _ => ids.join(""),
    }
}

/// A Conclusion that can still answer: not rejected, retracted or superseded.
fn live_conclusion(record: &Record) -> bool {
    matches!(
        status_of(record),
        "candidate" | "review_ready" | "validated"
    ) && is_live(record)
}

/// A Decision that can still answer: proposed or accepted.
fn live_decision(record: &Record) -> bool {
    matches!(lifecycle_of(record), "proposed" | "accepted") && !is_retracted(&record.body)
}

/// The facts of the case that every step reads, gathered once.
struct Case<'a> {
    state: &'a State,
    case: &'a Record,
    records: Vec<&'a Record>,
    questions: Vec<&'a Record>,
    conclusions: Vec<&'a Record>,
    decisions: Vec<&'a Record>,
    hypotheses: Vec<&'a Record>,
    /// Current assessments by the hypothesis they are about.
    assessments: BTreeMap<Id, Vec<&'a Record>>,
    /// Open inquiries with the questions each concerns; an empty set
    /// concerns every question of the case.
    open_inquiries: Vec<(RevisionRef, BTreeSet<Id>)>,
    /// Gaps of other rules by (rule, first subject).
    mapped: BTreeMap<(&'a str, Id), &'a Gap>,
    /// The hard-criterion cells the gap rules report as missing or unknown.
    hard_cells: Vec<&'a Gap>,
}

impl<'a> Case<'a> {
    fn new(state: &'a State, case: &'a Record, gaps: &'a [Gap]) -> Self {
        let case_id = case.header.id;
        let mut records: Vec<&Record> = state
            .records()
            .filter(|record| record.header.case_id == case_id)
            .collect();
        records.sort_by_key(|record| state.order_key(record));
        let of = |kind| {
            records
                .iter()
                .copied()
                .filter(|record| record.header.id.kind() == kind)
                .collect::<Vec<_>>()
        };
        let questions = of(Kind::Question)
            .into_iter()
            .filter(|question| {
                field(content(&question.body), "disposition").and_then(Value::as_str)
                    != Some("superseded")
            })
            .collect();
        let conclusions = of(Kind::Conclusion)
            .into_iter()
            .filter(|record| live_conclusion(record))
            .collect();
        let decisions = of(Kind::Decision)
            .into_iter()
            .filter(|record| live_decision(record))
            .collect();
        let hypotheses = of(Kind::Hypothesis);
        let mut assessments: BTreeMap<Id, Vec<&Record>> = BTreeMap::new();
        for assessment in of(Kind::Assessment) {
            // A retracted or superseded assessment no longer reasons, as the
            // account reads it.
            if status_of(assessment) != "current" || is_retracted(&assessment.body) {
                continue;
            }
            if let Some(subject) = exact_ref(field(&assessment.body, "subject_ref")) {
                assessments.entry(subject.id).or_default().push(assessment);
            }
        }
        let mut finished_plans = BTreeSet::new();
        for run in of(Kind::Run) {
            let terminal = matches!(
                field(&run.body, "execution_status").and_then(Value::as_str),
                Some("completed" | "failed" | "cancelled" | "blocked")
            );
            let plan = field(&run.body, "intent")
                .filter(|intent| intent.get("kind").and_then(Value::as_str) == Some("plan"))
                .and_then(|intent| exact_ref(intent.get("plan_ref")));
            if terminal && let Some(plan) = plan {
                finished_plans.insert(plan.id);
            }
        }
        let open_inquiries = of(Kind::Inquiry)
            .into_iter()
            .filter(|inquiry| {
                lifecycle_of(inquiry) != "retired" && !finished_plans.contains(&inquiry.header.id)
            })
            .map(|inquiry| {
                let questions = predicted_rivals(inquiry)
                    .into_iter()
                    .filter_map(|rival| state.current(rival.id))
                    .filter_map(|rival| exact_ref(field(content(&rival.body), "question_ref")))
                    .map(|question| question.id)
                    .collect();
                (inquiry.reference(), questions)
            })
            .collect();
        let mapped = gaps
            .iter()
            .filter(|gap| {
                !crate::gap_rules::FINISHING_RULES.contains(&gap.rule_id.as_str())
                    && step_kind(&gap.rule_id).is_some()
            })
            .filter_map(|gap| Some(((gap.rule_id.as_str(), gap.subject_refs.first()?.id), gap)))
            .collect();
        let hard_cells = gaps
            .iter()
            .filter(|gap| matches!(gap.rule_id.as_str(), HARD_CELL_UNKNOWN | HARD_CELL_MISSING))
            .collect();
        Self {
            state,
            case,
            records,
            questions,
            conclusions,
            decisions,
            hypotheses,
            assessments,
            open_inquiries,
            mapped,
            hard_cells,
        }
    }

    fn key(&self, id: Id) -> (Kind, usize, Id) {
        self.state.creation_key(id)
    }

    /// The open inquiries that concern any of `questions`; with no question
    /// known, every open inquiry.
    fn inquiries_on(&self, questions: &BTreeSet<Id>) -> Vec<RevisionRef> {
        self.open_inquiries
            .iter()
            .filter(|(_, on)| on.is_empty() || questions.is_empty() || !on.is_disjoint(questions))
            .map(|(inquiry, _)| *inquiry)
            .collect()
    }

    /// True when the claim of `answer` at `earlier` is the claim it makes
    /// now: the substantive basis is the same, whatever status changes
    /// (a request for review) came between. Unknown counts as unchanged.
    fn unchanged_since(&self, answer: &Record, earlier: RevisionRef) -> bool {
        let digest = crate::basis::basis_digest;
        match (self.state.revision(earlier), digest(answer)) {
            (Some(then), Ok(now)) => !digest(then).is_ok_and(|then| then != now),
            _ => true,
        }
    }

    /// The honest routes to a review of `answer` (bn-13gs, bn-3t9d): a
    /// handoff to another reviewer, or a self-review recorded as such.
    /// When no reviewer other than its author (the actor of its first
    /// revision) has reviewed it, both. When someone else has, the routes
    /// name those reviews, and the self-review is withheld while a review
    /// or an open objection by someone else disputes the claim as it stands:
    /// a self-review never overrules another reviewer alone, and an
    /// amendment for what they found opens it. Each route's review answers
    /// the open objections (`--answers`). `None` once someone else's review
    /// supports the claim as it stands.
    fn review_routes(&self, answer: &Record) -> Option<ReviewRoutes> {
        let id = answer.header.id;
        let author = &self
            .state
            .revision(RevisionRef { id, revision: 1 })?
            .header
            .recorded_by;
        let mut earlier_reviews = Vec::new();
        let mut disputing = Vec::new();
        for review in &self.records {
            if review.header.id.kind() != Kind::Review
                || review.header.recorded_by.same_identity(author)
            {
                continue;
            }
            let Some(subject) =
                exact_ref(field(&review.body, "subject_ref")).filter(|subject| subject.id == id)
            else {
                continue;
            };
            let verdict = field(&review.body, "verdict")
                .and_then(Value::as_str)
                .unwrap_or("recorded")
                .to_owned();
            let unchanged = self.unchanged_since(answer, subject);
            if unchanged && verdict == "supports" {
                return None;
            }
            if unchanged {
                disputing.push(format!("{} {verdict}", review.header.id));
            }
            earlier_reviews.push(EarlierReview {
                review_ref: review.reference(),
                reviewer: review.header.recorded_by.to_string(),
                verdict,
                subject_ref: subject,
            });
        }
        let open =
            crate::objection_policy::open_objections(self.state, self.case.header.id, &[id].into())
                .unwrap_or_default();
        let mut others_objections = Vec::new();
        for objection in &open {
            let raised_by = self
                .state
                .revision(RevisionRef {
                    id: objection.objection_ref.id,
                    revision: 1,
                })
                .map(|first| &first.header.recorded_by);
            if raised_by.is_some_and(|actor| !actor.same_identity(author)) {
                others_objections.push(objection.objection_ref.id);
                if self.unchanged_since(answer, objection.subject_ref) {
                    disputing.push(format!("{} open", objection.objection_ref.id));
                }
            }
        }
        let answers: Vec<RevisionRef> = open
            .iter()
            .map(|objection| objection.objection_ref)
            .collect();
        let target = id.to_string();
        let what = if id.kind() == Kind::Decision {
            "choice"
        } else {
            "answer"
        };
        let answer_ids: Vec<String> = answers.iter().map(|o| o.id.to_string()).collect();
        let submit = |isolation: &str| {
            let mut argv: Vec<String> = [
                "review",
                "submit",
                &target,
                "--verdict",
                VERDICT,
                "--method",
                TEXT,
                "--isolation",
                isolation,
            ]
            .into_iter()
            .map(str::to_owned)
            .collect();
            for objection in &answer_ids {
                argv.extend(["--answers".to_owned(), objection.clone()]);
            }
            argv
        };
        let answering = if answers.is_empty() {
            String::new()
        } else {
            format!(
                " --answers names each open objection ({}); with --verdict supports the review resolves them.",
                ids_text(&answers)
            )
        };
        let earlier_ids: Vec<RevisionRef> = earlier_reviews
            .iter()
            .map(|review| review.review_ref)
            .collect();
        // The verdicts of every review of the answer, by anyone, on earlier
        // versions and on the version another reviewer would read now: what
        // the report names after that review (bn-vne1).
        let mut other_verdicts: (Vec<&str>, Vec<&str>) = (Vec::new(), Vec::new());
        for review in &self.records {
            let Some(subject) = (review.header.id.kind() == Kind::Review)
                .then(|| exact_ref(field(&review.body, "subject_ref")))
                .flatten()
                .filter(|subject| subject.id == id)
            else {
                continue;
            };
            let verdict = field(&review.body, "verdict")
                .and_then(Value::as_str)
                .unwrap_or("recorded");
            if subject.revision == answer.reference().revision {
                other_verdicts.1.push(verdict);
            } else {
                other_verdicts.0.push(verdict);
            }
        }
        let mut theirs = vec!["--actor".to_owned(), REVIEWER.to_owned()];
        theirs.extend(submit("fresh_context_unblinded"));
        let handoff = if earlier_reviews.is_empty() {
            format!(
                "Write the case as a handoff: save the output to {HANDOFF_FILE} and give that file to another reviewer."
            )
        } else {
            format!(
                "Write the case as a handoff: save the output to {HANDOFF_FILE} and give that file to another reviewer, the same one again or someone new, with the earlier reviews to check the {what} against ({}; show ID prints each).",
                ids_text(&earlier_ids)
            )
        };
        let independent = ReviewRoute {
            commands: vec![
                command(&["brief"], &handoff),
                command(
                    &words(&theirs),
                    &format!(
                        "The other reviewer, under their own actor and in their own session, reviews the {what} against its cited evidence, for whether it claims more or less than that evidence supports (fresh_context_blinded if they did not see the {what} first).{answering}"
                    ),
                ),
            ],
            save_output_to: Some(HANDOFF_FILE.to_owned()),
            recorded_as: "A review by another actor, with the isolation that reviewer declares."
                .to_owned(),
            report_says: format!(
                "{}.",
                investigation_view::vocab::review_head_by_other(
                    Some("fresh_context_unblinded"),
                    &other_verdicts.0,
                    &other_verdicts.1,
                )
            ),
        };
        let (self_review, self_review_withheld) = if disputing.is_empty() {
            (
                Some(self_review_route(
                    id,
                    &answers,
                    &earlier_reviews,
                    SAME_SESSION_SELF_REVIEW,
                )),
                None,
            )
        } else {
            let amend = if id.kind() == Kind::Decision {
                "revise the choice"
            } else {
                "amend the answer (conclusion amend)"
            };
            (
                None,
                Some(format!(
                    "No self-review while someone else disputes the {what} as it stands ({}): it would overrule them alone. If they name an error in the record, {amend} for it; after that change a self-review is honest too, and the report names their reviews.",
                    disputing.join(", ")
                )),
            )
        };
        let reviewed = if earlier_reviews.is_empty() {
            format!("No reviewer other than its author, {author}, has reviewed {id}.")
        } else {
            let reviews: Vec<String> = earlier_reviews
                .iter()
                .map(|review| {
                    format!(
                        "{} by {} {} (revision {})",
                        review.review_ref.id,
                        review.reviewer,
                        review.verdict,
                        review.subject_ref.revision
                    )
                })
                .collect();
            format!(
                "{author} recorded {id}, and no review by anyone else supports it as it stands: {}.",
                reviews.join(", ")
            )
        };
        let routes = match (&self_review, earlier_reviews.is_empty()) {
            (Some(_), true) => "Two routes are honest: hand it to another reviewer, or review it yourself and record a self-review, which the report discloses.".to_owned(),
            (Some(_), false) => format!("The {what} has changed since. Two routes are honest: hand it to another reviewer, or review it yourself and record a self-review, which the report discloses with those reviews."),
            (None, _) => "The honest route now is another reviewer; a self-review waits for a change that answers them.".to_owned(),
        };
        let mut summary = format!("{reviewed} {routes}");
        if !answers.is_empty() {
            summary.push_str(&format!(
                " Each route's review names the open objections with --answers ({}); a supporting review resolves them.",
                ids_text(&answers)
            ));
        }
        if self_review.is_some() && !others_objections.is_empty() {
            let ids: Vec<String> = others_objections.iter().map(Id::to_string).collect();
            summary.push_str(&format!(
                " A supporting self-review would settle {}, raised by someone else, on your word alone: an option, not a step a Draft must take or excuse (bn-1xjf).",
                ids.join(", ")
            ));
        }
        Some(ReviewRoutes {
            author: author.to_string(),
            summary,
            earlier_reviews,
            answers,
            independent,
            self_review,
            self_review_withheld,
            also_review: Vec::new(),
            others_objections,
        })
    }

    /// The submitted, supporting validation review of `subject` at its
    /// current revision, the latest first.
    /// Whether the candidate `conclusion` was up for review before an amend
    /// withdrew the request (bn-1sb0): the nearest earlier revision that is
    /// not itself a candidate is `review_ready`.
    fn request_withdrawn(&self, conclusion: &Record) -> bool {
        for revision in (1..conclusion.header.revision.0).rev() {
            let earlier = RevisionRef {
                id: conclusion.header.id,
                revision,
            };
            match self.state.revision(earlier).map(status_of) {
                Some("candidate") => {}
                other => return other == Some("review_ready"),
            }
        }
        false
    }

    fn supporting_review(&self, subject: &Record) -> Option<RevisionRef> {
        self.records
            .iter()
            .rev()
            .filter(|review| review.header.id.kind() == Kind::Review)
            .find(|review| {
                let body = &review.body;
                field(body, "kind").and_then(Value::as_str) == Some("validation")
                    && field(body, "status").and_then(Value::as_str) == Some("submitted")
                    && field(body, "verdict").and_then(Value::as_str) == Some("supports")
                    && match exact_ref(field(body, "subject_ref")) {
                        Some(reviewed) if reviewed == subject.reference() => true,
                        // A review of an earlier revision of a conclusion
                        // still validates it when the claim and its reads
                        // are unchanged, such as across request-review
                        // (bn-1ut7): the check validation applies.
                        Some(reviewed) if reviewed.id == subject.header.id => subject
                            .header
                            .id
                            .kind()
                            == Kind::Conclusion
                            && serde_json::from_value::<crate::review_ops::ValidationReviewBody>(
                                review.body.clone(),
                            )
                            .is_ok_and(|parsed| {
                                crate::review_ops::validation_review_current(
                                    self.state,
                                    subject,
                                    review.header.id,
                                    &parsed,
                                )
                                .is_ok()
                            }),
                        _ => false,
                    }
            })
            .map(|review| review.reference())
    }
}

impl Plan {
    fn build(state: &State, case_id: Id, gaps: &[Gap]) -> Self {
        let Some(case) = state
            .current(case_id)
            .filter(|record| record.header.case_id == case_id)
        else {
            return Self {
                status: FinishingStatus::NoAnswer,
                answers: Vec::new(),
                steps: Vec::new(),
            };
        };
        let facts = Case::new(state, case, gaps);
        let answers: Vec<RevisionRef> = facts
            .conclusions
            .iter()
            .chain(&facts.decisions)
            .map(|record| record.reference())
            .collect();
        if lifecycle_of(case) == "closed" {
            // bn-26ba: a closed case whose answer has an open objection or
            // a validation that went stale after the close is reopened to
            // act on it. The plan is the open case's, led by the reopen.
            let mut steps = Vec::new();
            if !answers.is_empty() {
                facts.plan(&mut steps);
            }
            if !facts.lead_with_reopen(&mut steps) {
                return Self {
                    status: FinishingStatus::Final,
                    answers,
                    steps: Vec::new(),
                };
            }
            steps.sort_by_key(|a| (!a.reopens, a.step, a.sort));
            return Self {
                status: FinishingStatus::Reopen,
                answers,
                steps,
            };
        }
        if answers.is_empty() {
            return Self {
                status: FinishingStatus::NoAnswer,
                answers,
                steps: Vec::new(),
            };
        }
        let mut steps = Vec::new();
        facts.plan(&mut steps);
        // In the order of the work, except that validating an answer on a
        // current review that supports it leads (bn-3ski): any other step
        // can wait for it, and an amend first would make the review stale.
        steps.sort_by_key(|a| (!a.validates_on_review(), a.step, a.sort));
        Self {
            status: FinishingStatus::Draft,
            answers,
            steps,
        }
    }
}

/// What one answer of the case answers and leaves open.
struct Answer<'a> {
    record: &'a Record,
    /// The questions it answers.
    questions: BTreeSet<Id>,
    /// Hypotheses it names: confirmed, ruled out or named against it.
    named: BTreeSet<Id>,
    /// Validated, or accepted.
    promoted: bool,
}

/// What one live conclusion confirms, rules out and leaves open, read once
/// for the finishing steps and the blindspot audit (bn-bj1g).
struct Reading<'a> {
    account: investigation_view::account::ConclusionAccount,
    confirmed: Vec<Id>,
    ruled_out: Vec<Id>,
    /// Hypotheses it names: confirmed, ruled out, named against it or kept open.
    named: BTreeSet<Id>,
    /// The questions it answers.
    questions: BTreeSet<Id>,
    /// Live explanations of its question it neither confirms, rules out nor
    /// keeps open, and no other current conclusion confirms uncontested,
    /// whatever its status.
    unaddressed: Vec<&'a Record>,
}

/// What a live conclusion leaves open, whatever its status: the predicates
/// of finishing steps 2 (`conclusion.rivals_unaddressed`) and 3
/// (`conclusion.nothing_would_change_it`) without their stop once a review
/// supports the answer. The blindspot audit reads these for a validated
/// conclusion, which those steps no longer ask to amend (bn-bj1g).
#[derive(Clone, Debug, Eq, PartialEq)]
pub(crate) struct AnswerOpenings {
    pub(crate) conclusion: RevisionRef,
    /// Live explanations of its question it does not address, at their
    /// current revisions.
    pub(crate) unaddressed: Vec<RevisionRef>,
    /// It records no would_change, no confidence.what_would_change_it and no
    /// falsifier on an explanation it confirms.
    pub(crate) nothing_would_change: bool,
}

/// [`AnswerOpenings`] of every live conclusion of `case_id`, in creation order.
pub(crate) fn answer_openings(state: &State, case_id: Id) -> Vec<AnswerOpenings> {
    let Some(case) = state
        .current(case_id)
        .filter(|record| record.header.case_id == case_id)
    else {
        return Vec::new();
    };
    let facts = Case::new(state, case, &[]);
    let account_records = facts.account_records();
    let accounts = accounts(&account_records);
    facts
        .conclusions
        .iter()
        .map(|conclusion| {
            let reading = facts.read_answer(&accounts, conclusion);
            AnswerOpenings {
                conclusion: conclusion.reference(),
                unaddressed: reading
                    .unaddressed
                    .iter()
                    .map(|record| record.reference())
                    .collect(),
                nothing_would_change: reading.account.would_change.is_empty(),
            }
        })
        .collect()
}

fn accounts<'r>(records: &'r [(String, &'r Record)]) -> investigation_view::account::Records<'r> {
    investigation_view::account::Records::new(records.iter().map(|(id, record)| {
        investigation_view::account::Record {
            id,
            revision: record.header.revision.0,
            body: &record.body,
            visible: true,
        }
    }))
}

impl<'a> Case<'a> {
    fn account_records(&self) -> Vec<(String, &'a Record)> {
        self.records
            .iter()
            .map(|record| (record.header.id.to_string(), *record))
            .collect()
    }

    fn read_answer(
        &self,
        accounts: &investigation_view::account::Records<'_>,
        conclusion: &Record,
    ) -> Reading<'a> {
        let id = conclusion.header.id;
        let account = accounts.account(&id.to_string()).unwrap_or_default();
        let parse = |ids: &[String]| -> BTreeSet<Id> {
            ids.iter().filter_map(|id| id.parse().ok()).collect()
        };
        let confirmed: Vec<Id> = account
            .confirmed
            .iter()
            .filter_map(|explanation| explanation.id.parse().ok())
            .collect();
        let ruled_out: Vec<Id> = account
            .ruled_out
            .iter()
            .filter_map(|explanation| explanation.id.parse().ok())
            .collect();
        let mut named: BTreeSet<Id> = confirmed.iter().chain(&ruled_out).copied().collect();
        named.extend(
            account
                .named_against
                .iter()
                .chain(&account.kept_open)
                .filter_map(|explanation| explanation.id.parse::<Id>().ok()),
        );
        let mut questions = parse(&account.questions);
        if questions.is_empty() {
            questions = self
                .questions
                .iter()
                .filter(|question| {
                    refs_of(content(&question.body), "evidence_refs")
                        .iter()
                        .any(|reference| reference.id == id)
                })
                .map(|question| question.header.id)
                .collect();
        }
        if questions.is_empty() && self.questions.len() == 1 {
            questions.insert(self.questions[0].header.id);
        }
        let unaddressed: Vec<&'a Record> = if account.confirmed.is_empty() {
            // No confirmed explanation names the question: when one
            // question is known, every live hypothesis on it that the
            // answer does not name is open, unless another current
            // conclusion settles it (bn-2uep).
            match questions.iter().collect::<Vec<_>>().as_slice() {
                [question] => self
                    .hypotheses
                    .iter()
                    .copied()
                    .filter(|hypothesis| {
                        is_live(hypothesis)
                            && !named.contains(&hypothesis.header.id)
                            && exact_ref(field(content(&hypothesis.body), "question_ref"))
                                .is_some_and(|reference| reference.id == **question)
                            && !accounts.confirmed_by_another(
                                &id.to_string(),
                                &hypothesis.header.id.to_string(),
                                &mut false,
                            )
                    })
                    .collect(),
                _ => vec![],
            }
        } else {
            let state: &'a State = self.state;
            account
                .unaddressed
                .iter()
                .filter_map(|explanation| explanation.id.parse::<Id>().ok())
                .filter_map(|id| state.current(id))
                .collect()
        };
        Reading {
            account,
            confirmed,
            ruled_out,
            named,
            questions,
            unaddressed,
        }
    }

    fn plan(&self, steps: &mut Vec<Draft>) {
        let account_records = self.account_records();
        let accounts = accounts(&account_records);
        // Hypotheses some answer leaves unaddressed: the conclusion step names
        // them, so the hypothesis step does not name them a second time.
        let mut unaddressed_anywhere = BTreeSet::new();
        let mut answers = Vec::new();
        // Steps 1 to 4 on each answer, by answer ID: they come first.
        let mut earlier: BTreeMap<Id, FinishingStepKind> = BTreeMap::new();
        for conclusion in &self.conclusions {
            let id = conclusion.header.id;
            let Reading {
                account,
                confirmed,
                ruled_out,
                named,
                questions,
                unaddressed: open_explanations,
            } = self.read_answer(&accounts, conclusion);
            let subject = conclusion.reference();
            let sort = self.key(id);
            let sequence = conclusion.header.acceptance_sequence;
            let support = refs_of(&conclusion.body, "support_refs");

            // 1. An explanation it confirms that no assessment supports.
            // Steps 1 to 3 are advice on what the answer says: once a review
            // validated it as it stands, amending it would undo that, so they
            // stop. So they do once a current review supports it (bn-3ski):
            // an amend would make that review stale, so validating on it
            // leads.
            let validated = status_of(conclusion) == "validated";
            let supported = validated || self.supporting_review(conclusion).is_some();
            if !supported
                && !account.confirmed.is_empty()
                && account
                    .confirmed
                    .iter()
                    .all(|explanation| explanation.support.is_empty())
            {
                let hypotheses: Vec<RevisionRef> = confirmed
                    .iter()
                    .filter_map(|id| self.state.current(*id).map(Record::reference))
                    .collect();
                let mut gap_subjects = vec![subject];
                gap_subjects.extend(hypotheses.iter().copied());
                let commands = hypotheses
                    .iter()
                    .map(|hypothesis| {
                        let hypothesis = hypothesis.id.to_string();
                        let evidence: Vec<String> = support
                            .iter()
                            .map(|reference| reference.id.to_string())
                            .collect();
                        let mut argv =
                            vec!["assessment", "add", &hypothesis, "--relation", "supports"];
                        for evidence in &evidence {
                            argv.extend(["--evidence", evidence.as_str()]);
                        }
                        argv.extend(["--reason", TEXT]);
                        command(
                            &argv,
                            "Record why the evidence supports the explanation the answer confirms.",
                        )
                    })
                    .collect();
                // Advice on the answer's content: it ranks first but does
                // not hold back the review, so declining it locks nothing.
                steps.push(Draft {
                    review_routes: None,
                    step: FinishingStepKind::ReasoningMissing,
                    rule_id: REASONING,
                    mapped: false,
                    reopens: false,
                    ready: true,
                    waits_for: None,
                    open_inquiries: vec![],
                    subject_refs: gap_subjects.clone(),
                    gap_subjects,
                    summary: format!(
                        "Conclusion {id} confirms {} but no current assessment supports it: record the reasoning.",
                        ids_text(&hypotheses)
                    ),
                    reason: "The answer confirms an explanation, but no current Assessment records why the evidence supports it, so the answer has no recorded reasoning.".into(),
                    operation: "assessment.add",
                    unresolved: vec!["evidence_refs".into(), "rationale".into()],
                    commands,
                    creation_sequence: sequence,
                    sort,
                });
            }

            // 1b. Support that cites a claim its source later revised
            // (ADR 0037). Advice like step 1: it stops once a review
            // supports the answer.
            if !supported {
                self.revised_step(conclusion, steps);
            }

            // 2. Live explanations of its question it does not address. A
            // validated answer is not asked to amend (as for 1 and 3); a
            // contradicted rival is still disposed of on its own (2b).
            let unaddressed: Vec<&Record> = if supported { vec![] } else { open_explanations };
            if !unaddressed.is_empty() {
                unaddressed_anywhere.extend(unaddressed.iter().map(|record| record.header.id));
                // `--confirms` and `--rules-out` replace their lists, so the
                // command names what the answer already names too.
                let supported_only = |hypothesis: &Record| {
                    let relations: Vec<&str> = self
                        .assessments
                        .get(&hypothesis.header.id)
                        .into_iter()
                        .flatten()
                        .filter_map(|assessment| {
                            field(&assessment.body, "relation").and_then(Value::as_str)
                        })
                        .collect();
                    relations.contains(&"supports") && !relations.contains(&"contradicts")
                };
                let mut confirms: Vec<String> = confirmed.iter().map(Id::to_string).collect();
                let mut rules_out: Vec<String> = ruled_out.iter().map(Id::to_string).collect();
                for hypothesis in &unaddressed {
                    let id = hypothesis.header.id.to_string();
                    if account.confirmed.is_empty() && supported_only(hypothesis) {
                        confirms.push(id);
                    } else {
                        rules_out.push(id);
                    }
                }
                let concl = id.to_string();
                let mut argv = vec!["conclusion", "amend", concl.as_str()];
                for hypothesis in &confirms {
                    argv.extend(["--confirms", hypothesis.as_str()]);
                }
                for hypothesis in &rules_out {
                    argv.extend(["--rules-out", hypothesis.as_str()]);
                }
                argv.extend(["--reason", TEXT]);
                // The other route (bn-39v3): keep each one open with a reason.
                let mut keep_open =
                    vec!["conclusion".to_owned(), "amend".to_owned(), concl.clone()];
                for hypothesis in &unaddressed {
                    keep_open.extend([
                        "--keeps-open".to_owned(),
                        hypothesis.header.id.to_string(),
                        "--open-reason".to_owned(),
                        TEXT.to_owned(),
                    ]);
                }
                keep_open.extend(["--reason".to_owned(), TEXT.to_owned()]);
                let open: Vec<RevisionRef> = unaddressed
                    .iter()
                    .map(|record| record.reference())
                    .collect();
                let mut gap_subjects = vec![subject];
                gap_subjects.extend(open.iter().copied());
                earlier
                    .entry(id)
                    .or_insert(FinishingStepKind::AlternativeOpen);
                steps.push(Draft {
                    review_routes: None,
                    step: FinishingStepKind::AlternativeOpen,
                    rule_id: RIVALS,
                    mapped: false,
                    reopens: false,
                    ready: true,
                    waits_for: None,
                    open_inquiries: vec![],
                    subject_refs: gap_subjects.clone(),
                    gap_subjects,
                    summary: format!(
                        "Conclusion {id} neither confirms nor rules out {}: name what it rules out (the first command), or keep each open and say why (the second, --keeps-open).",
                        ids_text(&open)
                    ),
                    reason: "The answer leaves live explanations of its question unaddressed: it neither confirms nor rules them out, so a reader cannot tell what it set aside.".into(),
                    operation: "conclusion.amend",
                    unresolved: vec!["ruled_out_refs".into(), "reason".into()],
                    commands: vec![
                        command(
                            &argv,
                            "Name the explanations the answer confirms and the rivals it rules out (each flag replaces its list, so it repeats what the answer names now).",
                        ),
                        command(
                            &words(&keep_open),
                            "Or, instead, keep each rival open and say why (bn-39v3): the answer records it as left open, the report prints the reason, and this step ends. Other rivals it keeps open stay.",
                        ),
                    ],
                    creation_sequence: sequence,
                    sort,
                });
            }

            // 3. Nothing would change it.
            if !supported && account.would_change.is_empty() {
                let concl = id.to_string();
                steps.push(Draft {
                    review_routes: None,
                    step: FinishingStepKind::ChangeConditionMissing,
                    rule_id: NOTHING_WOULD_CHANGE,
                    mapped: false,
                    reopens: false,
                    ready: true,
                    waits_for: None,
                    open_inquiries: vec![],
                    subject_refs: vec![subject],
                    gap_subjects: vec![subject],
                    summary: format!(
                        "Conclusion {id} records nothing that would change it: say what observation would."
                    ),
                    reason: "The answer records nothing that would change it: no would_change, no confidence.what_would_change_it, and no falsifier on an explanation it confirms.".into(),
                    operation: "conclusion.amend",
                    unresolved: vec!["would_change".into(), "reason".into()],
                    commands: vec![command(
                        &[
                            "conclusion",
                            "amend",
                            &concl,
                            "--would-change",
                            TEXT,
                            "--reason",
                            TEXT,
                        ],
                        "Record what observation would change the answer.",
                    )],
                    creation_sequence: sequence,
                    sort,
                });
            }

            self.needs_review_step(conclusion, steps, &mut earlier);
            answers.push(Answer {
                record: conclusion,
                questions,
                named,
                promoted: status_of(conclusion) == "validated",
            });
        }
        for decision in &self.decisions {
            self.needs_review_step(decision, steps, &mut earlier);
            if let Some(gap) = self.mapped.get(&(
                "decision.accepted_with_unresolved_hard_cell",
                decision.header.id,
            )) {
                earlier
                    .entry(decision.header.id)
                    .or_insert(FinishingStepKind::HardCriterionUnknown);
                steps.push(mapped_step(
                    FinishingStepKind::HardCriterionUnknown,
                    gap,
                    decision,
                    format!(
                        "Decision {} was accepted with a hard-criterion cell still missing or unknown: record the comparison or keep the choice conditional.",
                        decision.header.id
                    ),
                    vec![],
                    self.key(decision.header.id),
                ));
            }
            let questions = exact_ref(field(content(&decision.body), "question_ref"))
                .map(|reference| reference.id)
                .into_iter()
                .collect();
            answers.push(Answer {
                record: decision,
                questions,
                named: BTreeSet::new(),
                promoted: lifecycle_of(decision) == "accepted",
            });
        }
        self.hard_unknown_steps(steps);

        // 2. Hypotheses every current assessment contradicts, still live.
        // An answer that names one waits for it: disposing it after review
        // would change what the review read.
        for hypothesis in &self.hypotheses {
            let id = hypothesis.header.id;
            if !matches!(lifecycle_of(hypothesis), "proposed" | "active")
                || unaddressed_anywhere.contains(&id)
            {
                continue;
            }
            let current = self.assessments.get(&id).map(Vec::as_slice).unwrap_or(&[]);
            if current.is_empty()
                || !current.iter().all(|assessment| {
                    field(&assessment.body, "relation").and_then(Value::as_str)
                        == Some("contradicts")
                })
            {
                continue;
            }
            let mut evidence: Vec<RevisionRef> = Vec::new();
            for assessment in current {
                for reference in refs_of(&assessment.body, "evidence_refs") {
                    if !evidence.iter().any(|seen| seen.id == reference.id) {
                        evidence.push(reference);
                    }
                }
            }
            for answer in &answers {
                if answer.named.contains(&id) {
                    earlier
                        .entry(answer.record.header.id)
                        .or_insert(FinishingStepKind::AlternativeOpen);
                }
            }
            let hyp = id.to_string();
            // The assessments first: citing them makes the rejection
            // needs_review if one is later retracted or superseded (bn-2bwy).
            let evidence_ids: Vec<String> = current
                .iter()
                .map(|assessment| assessment.header.id.to_string())
                .chain(evidence.iter().map(|r| r.id.to_string()))
                .collect();
            let mut argv = vec![
                "hypothesis",
                "dispose",
                hyp.as_str(),
                "--lifecycle",
                "rejected_within_scope",
                "--reason",
                TEXT,
            ];
            for evidence in &evidence_ids {
                argv.extend(["--evidence", evidence.as_str()]);
            }
            let subject = hypothesis.reference();
            let assessments: Vec<RevisionRef> = current.iter().map(|a| a.reference()).collect();
            let mut subject_refs = vec![subject];
            subject_refs.extend(assessments.iter().copied());
            steps.push(Draft {
                review_routes: None,
                step: FinishingStepKind::AlternativeOpen,
                rule_id: CONTRADICTED,
                mapped: false,
                reopens: false,
                ready: true,
                waits_for: None,
                open_inquiries: vec![],
                subject_refs,
                gap_subjects: vec![subject],
                summary: format!(
                    "Hypothesis {id} is still {} although every current assessment of it ({}) contradicts it: rule it out on those assessments and their evidence.",
                    lifecycle_of(hypothesis),
                    ids_text(&assessments)
                ),
                reason: "Every current Assessment of this live Hypothesis contradicts it, yet it is still proposed or active, so the case still reads it as an open explanation.".into(),
                operation: "hypothesis.disposition",
                unresolved: vec!["rationale".into()],
                commands: vec![command(
                    &argv,
                    "Rule the hypothesis out within this scope, citing the assessments that contradict it and their evidence.",
                )],
                creation_sequence: hypothesis.header.acceptance_sequence,
                sort: self.key(id),
            });
        }

        // 1. Records against an answer that a later one answered (bn-ohe6).
        self.answered_steps(steps);

        // 2. Options of an answered question with no disposition (bn-yni5).
        self.option_steps(
            &answers
                .iter()
                .flat_map(|answer| answer.questions.iter().copied())
                .collect(),
            steps,
        );

        // 6. Answers not yet validated or accepted.
        for answer in &answers {
            let record = answer.record;
            let id = record.header.id;
            if answer.promoted {
                continue;
            }
            let inquiries = self.inquiries_on(&answer.questions);
            let waits_for = earlier.get(&id).copied();
            let ready = waits_for.is_none() && inquiries.is_empty();
            let subject = record.reference();
            let sort = self.key(id);
            let sequence = record.header.acceptance_sequence;
            let target = id.to_string();
            let review = self.supporting_review(record);
            let review_id = review.map(|review| review.id.to_string());
            // A disputed or stale answer's routes are on its review-again
            // step, which comes first (bn-3t9d).
            let routes = if review.is_none() && !self.needs_review_again(id) {
                self.review_routes(record)
            } else {
                None
            };
            let submit = command(
                &[
                    "review",
                    "submit",
                    &target,
                    "--verdict",
                    VERDICT,
                    "--method",
                    TEXT,
                    "--isolation",
                    ISOLATION,
                ],
                "Review the answer against its cited evidence (verdict supports, objects or inconclusive; isolation says how independent the review is).",
            );
            // bn-1ut7: a review is refused while the answer cites an older
            // revision of a record that changed; the re-pin comes first.
            let pins = crate::review_ops::stale_pins(self.state, record, &record.body);
            let repin = (!pins.is_empty()).then(|| {
                let argv = crate::review_ops::repin_args(id, &record.body, &pins);
                (
                    command(
                        &words(&argv),
                        "Cite the current revision of each record that changed since the answer pinned it: a review is refused until then. Read what changed first.",
                    ),
                    format!(
                        " It first cites the current revision of what changed: {}.",
                        pins.iter()
                            .map(crate::review_ops::stale_pin_words)
                            .collect::<Vec<_>>()
                            .join("; ")
                    ),
                )
            });
            let draft = |rule_id, operation, summary: String, reason: &str, commands| Draft {
                review_routes: routes.clone(),
                step: FinishingStepKind::AnswerNotReviewed,
                rule_id,
                mapped: false,
                reopens: false,
                ready,
                waits_for,
                open_inquiries: inquiries.clone(),
                subject_refs: std::iter::once(subject).chain(review).collect(),
                gap_subjects: vec![subject],
                summary,
                reason: reason.into(),
                operation,
                unresolved: vec![],
                commands,
                creation_sequence: sequence,
                sort,
            };
            if id.kind() == Kind::Decision {
                let accept = |review: &str| {
                    command(
                        &["decision", "accept", &target, "--review", review],
                        "Accept the choice on the review.",
                    )
                };
                let commands = match &review_id {
                    Some(review) => vec![accept(review)],
                    None => vec![submit.clone(), accept(REV_ID)],
                };
                steps.push(draft(
                    DECISION_PROPOSED,
                    "decision.accept",
                    format!("Decision {id} is proposed, not accepted: review it, then accept it on the review."),
                    "The choice is proposed but not accepted: no review has accepted it on the recorded comparisons.",
                    commands,
                ));
                continue;
            }
            match status_of(record) {
                "candidate" => {
                    if refs_of(&record.body, "support_refs").is_empty() {
                        continue;
                    }
                    // Review needs a caveat (a promotion input): say so first.
                    let uncaveated = field(&record.body, "caveats")
                        .and_then(Value::as_array)
                        .is_none_or(Vec::is_empty);
                    let mut commands = Vec::new();
                    if let Some((repin, _)) = &repin {
                        commands.push(repin.clone());
                    }
                    if uncaveated {
                        commands.push(command(
                            &[
                                "conclusion",
                                "amend",
                                &target,
                                "--caveat",
                                TEXT,
                                "--reason",
                                TEXT,
                            ],
                            "Record the answer's caveat: a review needs at least one limit stated.",
                        ));
                    }
                    let request = command(
                        &["conclusion", "request-review", &target],
                        "Put the answer up for review.",
                    );
                    // A review of the amended claim already supports it
                    // (bn-1ut7): request review, then validate on it.
                    let reviewed = review_id.as_ref().filter(|_| repin.is_none());
                    match reviewed {
                        Some(review) => commands.extend([
                            request,
                            command(
                                &["conclusion", "validate", &target, "--review", review],
                                "Validate the answer on the review that already supports this claim.",
                            ),
                        ]),
                        None => commands.extend([
                            request,
                            submit,
                            command(
                                &["conclusion", "validate", &target, "--review", REV_ID],
                                "Validate the answer on the review the previous command created.",
                            ),
                        ]),
                    }
                    let tail = repin.as_ref().map(|(_, tail)| tail.as_str()).unwrap_or("");
                    // bn-1sb0: an amend withdrew the review request.
                    let withdrawn = self.request_withdrawn(record);
                    steps.push(draft(
                        CANDIDATE,
                        if uncaveated || repin.is_some() {
                            "conclusion.amend"
                        } else {
                            "conclusion.request_review"
                        },
                        match (uncaveated, reviewed) {
                            (true, _) => format!("Conclusion {id} is a candidate, not reviewed, and states no caveat: add one, request a review, review it and validate it.{tail}"),
                            (false, Some(review)) => format!("Conclusion {id} is a candidate again after an amend, and review {review} supports this claim: request review, then validate it on {review}."),
                            (false, None) if withdrawn => format!("Conclusion {id} was amended after review was requested, so the request is withdrawn and it is a candidate again: request review again, review it and validate it.{tail}"),
                            (false, None) => format!("Conclusion {id} is a candidate, not reviewed: request a review, review it and validate it.{tail}"),
                        },
                        if reviewed.is_some() {
                            "The answer is a candidate with recorded support and a review that supports this claim, but review was not requested, so it cannot be validated yet."
                        } else if repin.is_some() {
                            "The answer is a candidate, and it cites an older revision of a record that changed since, so a review of it is refused until it cites the current one."
                        } else {
                            "The answer is a candidate with recorded support and nothing left to collect on its question, but no review has checked it."
                        },
                        commands,
                    ));
                }
                _ => {
                    let validate = |review: &str| {
                        command(
                            &["conclusion", "validate", &target, "--review", review],
                            "Validate the answer on the review.",
                        )
                    };
                    let (summary, mut commands) = match &review_id {
                        Some(review) => (
                            format!(
                                "Conclusion {id} is ready for review and review {review} supports it: validate it on that review before any amend, which would make the review stale."
                            ),
                            vec![validate(review)],
                        ),
                        None => (
                            format!(
                                "Conclusion {id} is ready for review and has no supporting review: review it, then validate it."
                            ),
                            vec![submit, validate(REV_ID)],
                        ),
                    };
                    let mut summary = summary;
                    if let Some((repin, tail)) = &repin {
                        commands.insert(0, repin.clone());
                        summary.push_str(tail);
                    }
                    steps.push(draft(
                        REVIEW_READY,
                        if review.is_some() {
                            "conclusion.validate"
                        } else {
                            "review.submit"
                        },
                        summary,
                        "The answer is ready for review but not validated.",
                        commands,
                    ));
                }
            }
        }

        // 7. Open questions.
        let mut open_questions = Vec::new();
        for question in &self.questions {
            let id = question.header.id;
            if field(content(&question.body), "disposition").and_then(Value::as_str) != Some("open")
            {
                continue;
            }
            open_questions.push(question.reference());
            let on: Vec<&Answer> = answers
                .iter()
                .filter(|answer| answer.questions.contains(&id))
                .collect();
            let settled: Vec<&Answer> = on
                .iter()
                .copied()
                .filter(|answer| answer.promoted && !earlier.contains_key(&answer.record.header.id))
                .collect();
            let inquiries = self.inquiries_on(&BTreeSet::from([id]));
            let subject = question.reference();
            let target = id.to_string();
            let cited: Vec<&Answer> = if settled.is_empty() {
                on.clone()
            } else {
                settled.clone()
            };
            let cited_refs: Vec<RevisionRef> = cited
                .iter()
                .map(|answer| answer.record.reference())
                .collect();
            let cited_ids: Vec<String> = cited_refs.iter().map(|r| r.id.to_string()).collect();
            let mut argv = vec!["question", "resolve", target.as_str()];
            let commands = if cited.is_empty() {
                argv.extend(["--disposition", DISPOSITION, "--reason", TEXT]);
                vec![command(
                    &argv,
                    "Resolve the question as inconclusive, deferred or superseded, with the reason.",
                )]
            } else {
                argv.extend(["--answer", TEXT]);
                for answer in &cited_ids {
                    argv.extend(["--evidence", answer.as_str()]);
                }
                vec![command(
                    &argv,
                    "Resolve the question with the answer, citing it.",
                )]
            };
            let ready = !settled.is_empty() && inquiries.is_empty();
            // An answer not yet validated waits for its review, which waits
            // for anything earlier; a validated one only for what is left on it.
            let waits_for = if ready || on.is_empty() {
                None
            } else if on.iter().any(|answer| !answer.promoted) {
                Some(FinishingStepKind::AnswerNotReviewed)
            } else {
                on.iter()
                    .filter_map(|answer| earlier.get(&answer.record.header.id).copied())
                    .min()
            };
            let mut gap_subjects = vec![subject];
            gap_subjects.extend(cited_refs.iter().copied());
            steps.push(Draft {
                review_routes: None,
                step: FinishingStepKind::QuestionOpen,
                rule_id: QUESTION_OPEN,
                mapped: false,
                reopens: false,
                ready,
                waits_for,
                open_inquiries: inquiries.clone(),
                subject_refs: gap_subjects.clone(),
                gap_subjects,
                summary: if settled.is_empty() && cited.is_empty() {
                    format!("Question {id} is still open and no answer addresses it: resolve it as inconclusive, deferred or superseded, or record an answer.")
                } else if settled.is_empty() {
                    format!(
                        "Question {id} is still open: once {} is validated or accepted, resolve it with that answer.",
                        alternatives_text(&cited_refs)
                    )
                } else {
                    format!(
                        "Question {id} is still open although {} answers it: resolve it with that answer.",
                        ids_text(&cited_refs)
                    )
                },
                reason: "A validated Conclusion or accepted Decision answers this Question, but the Question is still open.".into(),
                operation: "question.resolve",
                unresolved: vec!["answer".into()],
                commands,
                creation_sequence: question.header.acceptance_sequence,
                sort: self.key(id),
            });
        }

        // 8 and 9. The retrospective and the close.
        let case_id = self.case.header.id;
        let case_ref = self.case.reference();
        let inquiries = self.inquiries_on(&BTreeSet::new());
        // An answer that needs review or is not yet reviewed, and an open
        // question, come before the close; the latest of them is named.
        let pending = |kind| steps.iter().any(|step: &Draft| step.step == kind);
        let before_close = if !open_questions.is_empty() {
            Some(FinishingStepKind::QuestionOpen)
        } else if pending(FinishingStepKind::AnswerNotReviewed) {
            Some(FinishingStepKind::AnswerNotReviewed)
        } else if pending(FinishingStepKind::AnswerNeedsReview) {
            Some(FinishingStepKind::AnswerNeedsReview)
        } else {
            None
        };
        let closable = before_close.is_none() && inquiries.is_empty();
        // An answer still to be reviewed and validated or accepted makes the
        // case material when it is (bn-1ane): the plan asks for the account
        // now, so a close planned after the review does not offer a waiver
        // the core will refuse.
        let material_now =
            !crate::retrospective_ops::material_revisions(self.state, case_id).is_empty();
        let material = material_now || pending(FinishingStepKind::AnswerNotReviewed);
        let retrospective = self
            .records
            .iter()
            .rev()
            .filter(|record| {
                record.header.id.kind() == Kind::Retrospective && status_of(record) == "recorded"
            })
            .find(|record| {
                crate::retrospective_ops::check_retrospective(
                    self.state,
                    case_id,
                    record.reference(),
                )
                .is_ok()
            })
            .map(|record| record.reference());
        let needs_retrospective = material && retrospective.is_none();
        let sequence = self.case.header.acceptance_sequence;
        if needs_retrospective {
            steps.push(Draft {
                review_routes: None,
                step: FinishingStepKind::RetrospectiveMissing,
                rule_id: RETROSPECTIVE,
                mapped: false,
                reopens: false,
                ready: closable,
                waits_for: before_close,
                open_inquiries: inquiries.clone(),
                subject_refs: vec![case_ref],
                gap_subjects: vec![case_ref],
                summary: if material_now {
                    format!(
                        "Case {case_id} has material work and no current retrospective: take the draft and record the account."
                    )
                } else {
                    format!(
                        "Case {case_id} has material work once its answer is validated or accepted, and no current retrospective: then take the draft and record the account."
                    )
                },
                reason: "Every question is resolved and the case records material work, but no current Retrospective records what was tried, what misled and what is still unknown; closing needs one.".into(),
                operation: "retrospective.record",
                unresolved: vec![
                    "methods_attempted".into(),
                    "residual_unknowns".into(),
                    "lessons_or_reason".into(),
                ],
                commands: vec![
                    command(
                        &["retrospective", "draft"],
                        "Print the process digest the account cites.",
                    ),
                    command(
                        &[
                            "retrospective",
                            "record",
                            "--method",
                            NAME,
                            "--worked",
                            TEXT,
                            "--none-misled",
                            WHY,
                            "--residual",
                            TEXT,
                            "--costs",
                            TEXT,
                            "--no-lesson-reason",
                            WHY,
                        ],
                        "Record the account: methods, what worked, what misled (or why nothing did), what is still unknown, the cost, and a lesson or why there is none.",
                    ),
                ],
                creation_sequence: sequence,
                sort: self.key(case_id),
            });
        }
        let outcome = if self.conclusions.is_empty() {
            "chosen"
        } else {
            "answered"
        };
        let retrospective_id = retrospective.map(|reference| reference.id.to_string());
        let mut argv = vec!["case", "close", "--outcome", outcome, "--reason", TEXT];
        let mode = field(&self.case.body, "mode").and_then(Value::as_str);
        if let Some(retrospective) = &retrospective_id {
            argv.extend(["--retrospective-ref", retrospective.as_str()]);
        } else if needs_retrospective {
            argv.extend(["--retrospective-ref", RETRO_ID]);
        } else if mode != Some("record") {
            argv.extend(["--retrospective-waived", WHY]);
        }
        let mut subject_refs = vec![case_ref];
        subject_refs.extend(retrospective);
        steps.push(Draft {
            review_routes: None,
            step: FinishingStepKind::CaseNotClosed,
            rule_id: CLOSE,
            mapped: false,
            reopens: false,
            ready: closable && !needs_retrospective,
            waits_for: if needs_retrospective {
                Some(FinishingStepKind::RetrospectiveMissing)
            } else {
                before_close
            },
            open_inquiries: inquiries,
            subject_refs,
            gap_subjects: vec![case_ref],
            summary: format!("Case {case_id} is answered and not closed: close it."),
            reason: "An answer is recorded, every question is resolved and nothing planned is still open, but the case is not closed.".into(),
            operation: "case.close",
            unresolved: vec!["reason".into()],
            commands: vec![command(
                &argv,
                &format!("Close the case as {outcome}."),
            )],
            creation_sequence: sequence,
            sort: self.key(case_id),
        });
    }

    /// Step 5 for proposed choices: a hard criterion that no option is
    /// known to meet or fail, on a question a proposed decision answers.
    /// One step per criterion, naming the decisions it holds up; it maps
    /// the cell gaps the comparison rules already emit, so it adds no gap.
    /// The decision's acceptance does not wait for it: a choice may be
    /// accepted on conditions, and the accepted one then has its own step.
    fn hard_unknown_steps(&self, steps: &mut Vec<Draft>) {
        let proposed: Vec<&Record> = self
            .decisions
            .iter()
            .copied()
            .filter(|decision| lifecycle_of(decision) == "proposed")
            .collect();
        if proposed.is_empty() {
            return;
        }
        // Each unresolved cell by criterion: its option, its comparison
        // when one is recorded, and the gap that reports it.
        let mut by_criterion: BTreeMap<Id, Vec<Cell<'_>>> = BTreeMap::new();
        for gap in &self.hard_cells {
            let (criterion, option, comparison) = if gap.rule_id == HARD_CELL_UNKNOWN {
                let Some(comparison) = gap
                    .subject_refs
                    .first()
                    .and_then(|reference| self.state.current(reference.id))
                else {
                    continue;
                };
                let (Some(option), Some(criterion)) = (
                    exact_ref(field(&comparison.body, "option_ref")),
                    exact_ref(field(&comparison.body, "criterion_ref")),
                ) else {
                    continue;
                };
                (criterion, option, Some(comparison.reference()))
            } else {
                let [option, criterion] = gap.subject_refs[..] else {
                    continue;
                };
                (criterion, option, None)
            };
            by_criterion
                .entry(criterion.id)
                .or_default()
                .push((option, comparison, gap));
        }
        for (criterion_id, cells) in by_criterion {
            let Some(criterion) = self.state.current(criterion_id) else {
                continue;
            };
            // Some option known to meet or fail it settles nothing for the
            // others, but the criterion is then not unknown for every option.
            let known = self.records.iter().any(|record| {
                record.header.id.kind() == Kind::Comparison
                    && !is_retracted(&record.body)
                    && exact_ref(field(&record.body, "criterion_ref"))
                        .is_some_and(|reference| reference.id == criterion_id)
                    && field(&record.body, "outcome").and_then(Value::as_str) != Some("unknown")
                    && exact_ref(field(&record.body, "option_ref"))
                        .and_then(|reference| self.state.current(reference.id))
                        .is_some_and(|option| {
                            !matches!(
                                lifecycle_of(option),
                                "ruled_out" | "withdrawn" | "superseded"
                            )
                        })
            });
            if known {
                continue;
            }
            let body = content(&criterion.body);
            let question = exact_ref(field(body, "question_ref"))
                .or_else(|| {
                    field(body, "scope").and_then(|scope| exact_ref(field(scope, "question_ref")))
                })
                .map(|reference| reference.id);
            let held: Vec<RevisionRef> = proposed
                .iter()
                .filter(|decision| {
                    question.is_none()
                        || exact_ref(field(content(&decision.body), "question_ref"))
                            .map(|reference| reference.id)
                            == question
                })
                .map(|decision| decision.reference())
                .collect();
            if held.is_empty() {
                continue;
            }
            let target = criterion_id.to_string();
            let commands = cells
                .iter()
                .map(|(option, comparison, _)| {
                    let option = option.id.to_string();
                    match comparison {
                        Some(comparison) => command(
                            &[
                                "comparison",
                                "revise",
                                &comparison.id.to_string(),
                                "--reason",
                                WHY,
                                "--outcome",
                                OUTCOME,
                                "--rationale",
                                TEXT,
                            ],
                            &format!(
                                "Record how option {option} fares against hard criterion {target}: \
                                 add `--evidence` with the observation that measures it, or judge \
                                 the option on what is recorded."
                            ),
                        ),
                        None => command(
                            &[
                                "option",
                                "compare",
                                &option,
                                "--criterion",
                                &target,
                                "--outcome",
                                OUTCOME,
                                "--reason",
                                WHY,
                            ],
                            &format!(
                                "Compare option {option} against hard criterion {target}: add \
                                 `--evidence` with the observation that measures it, or judge the \
                                 option on what is recorded."
                            ),
                        ),
                    }
                })
                .collect();
            let (_, _, first) = cells[0];
            let rule_id = if first.rule_id == HARD_CELL_UNKNOWN {
                HARD_CELL_UNKNOWN
            } else {
                HARD_CELL_MISSING
            };
            let mut subject_refs = vec![criterion.reference()];
            subject_refs.extend(held.iter().copied());
            steps.push(Draft {
                review_routes: None,
                step: FinishingStepKind::HardCriterionUnknown,
                rule_id,
                mapped: true,
                reopens: false,
                ready: true,
                waits_for: None,
                open_inquiries: vec![],
                subject_refs,
                gap_subjects: first.subject_refs.clone(),
                summary: format!(
                    "Hard criterion {target} is unknown for every option of {}: an unknown result \
                     is not a pass. Record the measurement each option needs, or judge each \
                     option against it.",
                    alternatives_text(&held)
                ),
                reason: first.reason.clone(),
                operation: if comparison_recorded(&cells) {
                    "comparison.revise"
                } else {
                    "comparison.add"
                },
                unresolved: vec![],
                commands,
                creation_sequence: criterion.header.acceptance_sequence,
                sort: self.key(criterion_id),
            });
        }
    }

    /// On a closed case (bn-26ba): when an answer has a step 4, an open
    /// objection or a validation that needs review, the first such step
    /// reopens the case first. `case reopen --reason TEXT` leads its
    /// commands and its summary says why. Every other step that could be
    /// taken now waits for it, so no finishing rule reports a gap on a
    /// closed case; step 4 itself is the gap of `conclusion.disputed` or
    /// `freshness.needs_review`, as on an open case. False, with `steps`
    /// as they were, when no answer has a step 4.
    fn lead_with_reopen(&self, steps: &mut [Draft]) -> bool {
        let Some(lead) = steps
            .iter()
            .position(|step| step.mapped && step.step == FinishingStepKind::AnswerNeedsReview)
        else {
            return false;
        };
        for (index, step) in steps.iter_mut().enumerate() {
            if index != lead && step.ready && step.step != FinishingStepKind::AnswerNeedsReview {
                step.ready = false;
                step.waits_for = Some(FinishingStepKind::AnswerNeedsReview);
            }
        }
        let case_id = self.case.header.id;
        let step = &mut steps[lead];
        let Some(answer) = step
            .subject_refs
            .first()
            .and_then(|subject| self.state.current(subject.id))
        else {
            return false;
        };
        let id = answer.header.id;
        let what = format!("{} {id}", kind_word(id).to_lowercase());
        let why = if step.rule_id == "conclusion.disputed" {
            let open = crate::objection_policy::open_objections(self.state, case_id, &[id].into())
                .unwrap_or_default();
            match open.len() {
                0 => format!("{what} is disputed"),
                1 => format!(
                    "{what} has an open objection ({})",
                    open[0].objection_ref.id
                ),
                _ => format!(
                    "{what} has open objections ({})",
                    open.iter()
                        .map(|objection| objection.objection_ref.id.to_string())
                        .collect::<Vec<_>>()
                        .join(", ")
                ),
            }
        } else {
            // The gap's reason: "Effective freshness is LABEL: CAUSES."
            let causes = step
                .reason
                .split_once(": ")
                .map_or(step.reason.as_str(), |(_, causes)| causes)
                .trim_end_matches('.');
            if status_of(answer) == "validated" || lifecycle_of(answer) == "accepted" {
                format!("the validation of {what} is stale: {causes}")
            } else {
                format!("{what} needs review: {causes}")
            }
        };
        let then = if step.commands.len() > 1 {
            // A re-pin comes first (bn-1ut7): the step's own words say so.
            format!("then: {}", step.summary)
        } else {
            "then review the answer again against what the objection says or what changed."
                .to_owned()
        };
        step.summary =
            format!("Case {case_id} is closed, but {why}. Reopen the case to act on it, {then}");
        step.commands.insert(
            0,
            command(
                &["case", "reopen", "--reason", TEXT],
                "Reopen the closed case, saying why: the closed case and its report do not act on \
                 what was recorded after the close. Nothing reopens it on its own.",
            ),
        );
        step.reopens = true;
        true
    }

    /// True when `id` has a step 4: a dispute or freshness gap that asks
    /// for a review again.
    fn needs_review_again(&self, id: Id) -> bool {
        ["conclusion.disputed", "freshness.needs_review"]
            .iter()
            .any(|rule| self.mapped.contains_key(&(*rule, id)))
    }

    /// Step 4 on `record`, from the freshness and dispute gaps.
    fn needs_review_step(
        &self,
        record: &Record,
        steps: &mut Vec<Draft>,
        earlier: &mut BTreeMap<Id, FinishingStepKind>,
    ) {
        let id = record.header.id;
        for rule in ["conclusion.disputed", "freshness.needs_review"] {
            let Some(gap) = self.mapped.get(&(rule, id)) else {
                continue;
            };
            earlier
                .entry(id)
                .or_insert(FinishingStepKind::AnswerNeedsReview);
            let target = id.to_string();
            let what = if rule == "conclusion.disputed" {
                "is disputed"
            } else {
                "needs review"
            };
            let pins = if id.kind() == Kind::Conclusion {
                crate::review_ops::stale_pins(self.state, record, &record.body)
            } else {
                Vec::new()
            };
            let mut commands = Vec::new();
            let mut summary = format!(
                "{} {id} {what}: review it again against what changed.",
                kind_word(id)
            );
            if !pins.is_empty() {
                // bn-1ut7: the review is refused until the pin moves.
                let argv = crate::review_ops::repin_args(id, &record.body, &pins);
                commands.push(command(
                    &words(&argv),
                    "Cite the current revision of each record that changed since the answer pinned it: a review is refused until then. The amend returns the answer to candidate.",
                ));
                summary = format!(
                    "Conclusion {id} {what}: it cites an older revision ({}); re-pin it, then request a review, review it and validate it.",
                    pins.iter()
                        .map(crate::review_ops::stale_pin_words)
                        .collect::<Vec<_>>()
                        .join("; ")
                );
            }
            commands.push(command(
                &[
                    "review",
                    "submit",
                    &target,
                    "--verdict",
                    VERDICT,
                    "--method",
                    TEXT,
                    "--isolation",
                    ISOLATION,
                ],
                "Review it against what changed or what the objection says.",
            ));
            let mut draft = mapped_step(
                FinishingStepKind::AnswerNeedsReview,
                gap,
                record,
                summary,
                commands,
                self.key(id),
            );
            // bn-3t9d: the honest routes to that review, with the open
            // objections it answers.
            draft.review_routes = self.review_routes(record);
            steps.push(draft);
            // One step per answer: a disputed answer is reviewed once.
            break;
        }
    }
}

/// The hypotheses a confirmatory plan predicts an outcome for, live or not.
fn predicted_rivals(inquiry: &Record) -> Vec<RevisionRef> {
    field(content(&inquiry.body), "inquiry")
        .and_then(|mode| mode.get("confirmatory"))
        .and_then(|plan| plan.get("predictions"))
        .and_then(Value::as_array)
        .into_iter()
        .flatten()
        .filter_map(|prediction| exact_ref(prediction.get("rival_ref")))
        .collect()
}

fn kind_word(id: Id) -> &'static str {
    match id.kind() {
        Kind::Decision => "Decision",
        _ => "Conclusion",
    }
}

/// One unresolved hard-criterion cell: its option, its comparison when one
/// is recorded, and the gap that reports it.
type Cell<'g> = (RevisionRef, Option<RevisionRef>, &'g Gap);

/// Whether the first unresolved cell has a comparison to revise.
fn comparison_recorded(cells: &[Cell<'_>]) -> bool {
    cells
        .first()
        .is_some_and(|(_, comparison, _)| comparison.is_some())
}

/// A step another rule reports.
fn mapped_step(
    step: FinishingStepKind,
    gap: &Gap,
    record: &Record,
    summary: String,
    commands: Vec<FinishingCommand>,
    sort: (Kind, usize, Id),
) -> Draft {
    let rule_id = match gap.rule_id.as_str() {
        "conclusion.disputed" => "conclusion.disputed",
        "decision.accepted_with_unresolved_hard_cell" => {
            "decision.accepted_with_unresolved_hard_cell"
        }
        _ => "freshness.needs_review",
    };
    Draft {
        review_routes: None,
        step,
        rule_id,
        mapped: true,
        reopens: false,
        ready: true,
        waits_for: None,
        open_inquiries: vec![],
        subject_refs: gap.subject_refs.clone(),
        gap_subjects: gap.subject_refs.clone(),
        summary,
        reason: gap.reason.clone(),
        operation: "review.submit",
        unresolved: vec![],
        commands,
        creation_sequence: record.header.acceptance_sequence,
        sort,
    }
}

mod answered;
mod options;
mod revised;
#[cfg(test)]
mod tests;

pub use answered::{RELATION, answered_records};
pub use options::{AnsweredOption, answered_options, option_openings};
