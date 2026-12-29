//! Answer completeness checks (bn-bj1g, ADR 0031 addendum): whether a
//! recorded answer names its review, its rivals, what would change it and
//! located evidence, and whether its question's resolution agrees with it.
//!
//! These read the predicates that already decide the same things elsewhere,
//! so the audit, `next` and the report agree:
//!
//! - what a conclusion confirms, rules out and leaves open, and whether it
//!   records anything that would change it, is
//!   [`crate::finishing::answer_openings`], the reading of finishing steps 2
//!   and 3 (`investigation_view::account`, ADR 0029);
//! - while those steps can be taken, the audit adopts their gap rules
//!   (`conclusion.rivals_unaddressed`, `conclusion.nothing_would_change_it`)
//!   and keeps the frontier's `gap:` ID; once a conclusion is validated the
//!   steps stop asking for an amend, and `promoted.rivals_unaddressed` and
//!   `promoted.nothing_would_change_it` keep the gap visible;
//! - the step that asks for a review waits for an open rival (ADR 0031
//!   item 2), so `conclusion.not_reviewed` is native: it reports every
//!   unreviewed answer and names the step's gap or what it waits for;
//! - statement-only evidence is the predicate of
//!   `source.claim_without_selector_or_attribution`, which keeps the
//!   promoted records; `conclusion.support_statement_only` reports the others;
//! - an open question that a validated answer addresses is the gap rule
//!   `question.answer_recorded_but_open` (finishing step 7);
//! - an option of an answered choice with no disposition is
//!   [`crate::finishing::option_openings`], the predicate of the finishing
//!   rule `option.unaddressed` (bn-yni5); `option.unaddressed` reads it on a
//!   closed case too and names the frontier gap while the case is open.
//!
//! Every check reads recorded structure only. None says the answer is right,
//! complete or wrong.

use serde_json::Value;

use crate::{
    command::RevisionRef,
    finishing::{FinishingStepKind, answer_openings, finishing_steps, option_openings},
    gap_rules::{content, exact_ref, field, is_live},
    identity::Kind,
    state::Record,
    wire::Failure,
};

use super::{
    AuditContext, CheckSource, CheckSpec, Detection, FindingFact, GapRuleMatch, Severity,
    is_promoted,
    sources::{ended, rests_on, statement_only},
};

pub(super) const CHECKS: &[CheckSpec] = &[
    CheckSpec {
        check_id: "conclusion.not_reviewed",
        version: "v1",
        subject_kinds: &[Kind::Conclusion],
        reads: &[
            "status and retracted of each Conclusion",
            "kind, status and subject_ref of each Review",
            "the finishing step that asks for the review (inv.finishing.v1)",
        ],
        condition: "A live Conclusion is candidate or review_ready, and no submitted validation Review names it at any revision. The facts give its status and, while the case is open, the frontier gap of the finishing step that asks for the review or the step that step waits for.",
        why: "The answer has no recorded review: nobody has checked it against its cited evidence.",
        severity: Severity::Material,
        severity_reason: "An unreviewed answer is the record a reader is most likely to rely on, and no challenge of it is recorded.",
        suggested_schema: Some("conclusion.request_review"),
        guide: Some("review"),
        source: CheckSource::Native(not_reviewed),
    },
    CheckSpec {
        check_id: "conclusion.nothing_would_change_it",
        version: "v1",
        subject_kinds: &[Kind::Conclusion],
        reads: &[
            "would_change and confidence.what_would_change_it of the Conclusion",
            "possible_falsifiers of each Hypothesis it confirms",
        ],
        condition: "The gap rule conclusion.nothing_would_change_it (finishing step 3) emits a gap: a live Conclusion that is not validated and that no current review supports records nothing that would change it.",
        why: "The answer records no condition that would change it and no falsifier on an explanation it confirms.",
        severity: Severity::Advisory,
        severity_reason: "Without a stated invalidating observation, a reader cannot tell what evidence would overturn the answer.",
        suggested_schema: Some("conclusion.amend"),
        guide: Some("premortem"),
        source: CheckSource::GapRules {
            rules: GapRuleMatch::Exact(&["conclusion.nothing_would_change_it"]),
            rule_versions: &[],
        },
    },
    CheckSpec {
        check_id: "conclusion.rivals_unaddressed",
        version: "v1",
        subject_kinds: &[Kind::Conclusion, Kind::Hypothesis],
        reads: &[
            "status, confirmed_refs, ruled_out_refs, kept_open, contradiction_refs and causal_factors of each Conclusion",
            "lifecycle and question_ref of each Hypothesis",
        ],
        condition: "The gap rule conclusion.rivals_unaddressed (finishing step 2) emits a gap: a live Conclusion that is not validated and that no current review supports neither confirms, rules out nor keeps open a live Hypothesis of its question that no other current Conclusion confirms uncontested.",
        why: "The answer leaves live explanations of its question unaddressed, so a reader cannot tell what it set aside.",
        severity: Severity::Material,
        severity_reason: "An unaddressed rival could account for the same evidence.",
        suggested_schema: Some("conclusion.amend"),
        guide: Some("alternatives"),
        source: CheckSource::GapRules {
            rules: GapRuleMatch::Exact(&["conclusion.rivals_unaddressed"]),
            rule_versions: &[],
        },
    },
    CheckSpec {
        check_id: "conclusion.support_statement_only",
        version: "v1",
        subject_kinds: &[Kind::Conclusion],
        reads: &[
            "status and retracted of each Conclusion",
            "the subject read set of the Conclusion",
            "basis.kind and run_ref of each Observation revision in it",
        ],
        condition: "A live Conclusion that is not validated rests on an Observation whose basis is an assertion (no source selector or quote) and that names no Run. A validated one is reported by source.claim_without_selector_or_attribution.",
        why: "Evidence the answer rests on is a statement only: it locates no passage of a source and names no producer.",
        severity: Severity::Material,
        severity_reason: "A reviewer cannot check a statement-only observation against anything recorded.",
        suggested_schema: Some("observation.add"),
        guide: Some("source-quality"),
        source: CheckSource::Native(support_statement_only),
    },
    CheckSpec {
        check_id: "option.unaddressed",
        version: "v1",
        subject_kinds: &[Kind::Option],
        reads: &[
            "lifecycle and question_ref of each Option",
            "choice and question_ref of each live Decision",
            "the questions each live Conclusion answers",
            "outcome and criterion_ref of each Comparison of the Option",
        ],
        condition: "An Option of a Question that a live Conclusion or Decision answers is still proposed (no disposition recorded) and no live Decision selects it: the predicate of the finishing rule option.unaddressed (bn-yni5), read whether or not the case is closed. The facts give its question, the active criteria a current Comparison says it fails, and, while the case is open, the frontier gap.",
        why: "An option of an answered choice was never disposed of, so the record does not say whether it was set aside or is still a contender.",
        severity: Severity::Material,
        severity_reason: "In a choice each option is a rival of the answer; one that is neither ruled out nor kept with a reason can be left out of the report unnoticed.",
        suggested_schema: Some("option.disposition"),
        guide: Some("alternatives"),
        source: CheckSource::Native(options_unaddressed),
    },
    CheckSpec {
        check_id: "promoted.nothing_would_change_it",
        version: "v1",
        subject_kinds: &[Kind::Conclusion],
        reads: &[
            "status of each Conclusion",
            "would_change and confidence.what_would_change_it of the Conclusion",
            "possible_falsifiers of each Hypothesis it confirms",
        ],
        condition: "A validated Conclusion records no would_change, no confidence.what_would_change_it and no falsifier on a Hypothesis it confirms (the predicate of finishing step 3, which stops asking once the answer is validated).",
        why: "A validated answer records no condition that would change it.",
        severity: Severity::Advisory,
        severity_reason: "Without a stated invalidating observation, a reader cannot tell what evidence would overturn a relied-on answer.",
        suggested_schema: Some("conclusion.amend"),
        guide: Some("premortem"),
        source: CheckSource::Native(promoted_nothing_would_change_it),
    },
    CheckSpec {
        check_id: "promoted.rivals_unaddressed",
        // v2 (bn-2uep): a Hypothesis another current conclusion confirms is
        // not reported.
        version: "v2",
        subject_kinds: &[Kind::Conclusion, Kind::Hypothesis],
        reads: &[
            "status of each Conclusion",
            "status, confirmed_refs, ruled_out_refs, kept_open, contradiction_refs and causal_factors of each Conclusion",
            "lifecycle and question_ref of each Hypothesis",
        ],
        condition: "A validated Conclusion neither confirms, rules out nor keeps open a live Hypothesis of its question that no other current Conclusion confirms uncontested (the predicate of finishing step 2, which stops asking once the answer is validated). One finding names the Conclusion and each such Hypothesis.",
        why: "A validated answer leaves live explanations of its question unaddressed.",
        severity: Severity::Material,
        severity_reason: "An unaddressed rival could account for the evidence a relied-on answer rests on.",
        suggested_schema: Some("hypothesis.disposition"),
        guide: Some("alternatives"),
        source: CheckSource::Native(promoted_rivals_unaddressed),
    },
    CheckSpec {
        check_id: "question.answer_recorded_but_open",
        version: "v1",
        subject_kinds: &[Kind::Question],
        reads: &[
            "disposition of each Question",
            "the validated Conclusions and accepted Decisions that address it",
            "open inquiries on it",
        ],
        condition: "The gap rule question.answer_recorded_but_open (finishing step 7) emits a gap: an open Question is addressed by a validated Conclusion or an accepted Decision, and no inquiry on it is open.",
        why: "The question is still open although a validated answer addresses it, so the case and its answer disagree.",
        severity: Severity::Advisory,
        severity_reason: "A reader of the question sees no answer although one is relied on.",
        suggested_schema: Some("question.resolve"),
        guide: Some("close"),
        source: CheckSource::GapRules {
            rules: GapRuleMatch::Exact(&["question.answer_recorded_but_open"]),
            rule_versions: &[],
        },
    },
    CheckSpec {
        check_id: "question.answered_without_evidence",
        version: "v1",
        subject_kinds: &[Kind::Question],
        reads: &[
            "disposition and evidence_refs of each Question",
            "status, lifecycle and retracted of each record it cites, as it stands now",
        ],
        condition: "A Question has disposition answered, and its evidence_refs cite no record, or every record they cite is now retracted, withdrawn, superseded, retired or rejected. question.resolve refuses an answer with no evidence, so the first form can come only from a journal recorded without that refusal.",
        why: "The question records an answer that cites no record still in evidentiary use.",
        severity: Severity::Material,
        severity_reason: "An answer with no cited basis cannot be traced to the work that supports it.",
        suggested_schema: Some("question.resolve"),
        guide: Some("close"),
        source: CheckSource::Native(answered_without_evidence),
    },
];

fn fact(fact: impl Into<String>, refs: Vec<RevisionRef>) -> FindingFact {
    FindingFact {
        fact: fact.into(),
        refs,
    }
}

fn status(record: &Record) -> &str {
    record.body["status"].as_str().unwrap_or_default()
}

/// A Conclusion that can still answer and is not validated.
fn unpromoted_live(record: &Record) -> bool {
    matches!(status(record), "candidate" | "review_ready") && is_live(record)
}

fn not_reviewed(context: &AuditContext<'_>) -> Result<Vec<Detection>, Failure> {
    let reviews = context.current(Kind::Review);
    let steps = finishing_steps(context.state, context.case_id, &context.gaps.gaps);
    let mut detections = Vec::new();
    for conclusion in context.current(Kind::Conclusion) {
        let id = conclusion.header.id;
        if !unpromoted_live(conclusion) {
            continue;
        }
        let reviewed = reviews.iter().any(|review| {
            review.body["kind"] == "validation"
                && review.body["status"] == "submitted"
                && exact_ref(review.body.get("subject_ref")).is_some_and(|subject| subject.id == id)
        });
        if reviewed {
            continue;
        }
        let subject = conclusion.reference();
        let mut facts = vec![
            fact(format!("status:{}", status(conclusion)), vec![subject]),
            fact("validation_reviews:0", Vec::new()),
        ];
        // The finishing step that asks for this review: its gap when it
        // can be taken now, else the step it waits for.
        if let Some(step) = steps.steps.iter().find(|step| {
            step.step == FinishingStepKind::AnswerNotReviewed
                && step
                    .subject_refs
                    .first()
                    .is_some_and(|first| first.id == id)
        }) {
            match (&step.gap_id, step.waits_for) {
                (Some(gap_id), _) => facts.push(fact(format!("frontier_gap:{gap_id}"), vec![])),
                (None, Some(kind)) => {
                    facts.push(fact(
                        format!("finishing_waits_for:{}", kind.as_str()),
                        vec![],
                    ));
                }
                (None, None) if !step.open_inquiry_refs.is_empty() => facts.push(fact(
                    "finishing_waits_for:open_inquiry",
                    step.open_inquiry_refs.clone(),
                )),
                (None, None) => {}
            }
        }
        detections.push(Detection {
            subject_refs: vec![subject],
            related_refs: Vec::new(),
            facts,
        });
    }
    Ok(detections)
}

fn support_statement_only(context: &AuditContext<'_>) -> Result<Vec<Detection>, Failure> {
    let mut detections = Vec::new();
    for conclusion in context.current(Kind::Conclusion) {
        if !unpromoted_live(conclusion) {
            continue;
        }
        let found: Vec<RevisionRef> = rests_on(context.state, conclusion)
            .into_iter()
            .filter(|basis| statement_only(basis))
            .map(Record::reference)
            .collect();
        if found.is_empty() {
            continue;
        }
        detections.push(Detection {
            subject_refs: vec![conclusion.reference()],
            related_refs: found.clone(),
            facts: vec![fact("observation_basis:assertion_without_run", found)],
        });
    }
    Ok(detections)
}

/// The openings of the validated Conclusions of the case.
fn promoted_openings(context: &AuditContext<'_>) -> Vec<crate::finishing::AnswerOpenings> {
    answer_openings(context.state, context.case_id)
        .into_iter()
        .filter(|opening| {
            context
                .state
                .current(opening.conclusion.id)
                .is_some_and(is_promoted)
        })
        .collect()
}

fn promoted_rivals_unaddressed(context: &AuditContext<'_>) -> Result<Vec<Detection>, Failure> {
    Ok(promoted_openings(context)
        .into_iter()
        .filter(|opening| !opening.unaddressed.is_empty())
        .map(|opening| {
            let mut subjects = vec![opening.conclusion];
            subjects.extend(opening.unaddressed.iter().copied());
            Detection {
                subject_refs: subjects,
                related_refs: Vec::new(),
                facts: vec![fact(
                    format!("unaddressed_explanations:{}", opening.unaddressed.len()),
                    opening.unaddressed,
                )],
            }
        })
        .collect())
}

fn options_unaddressed(context: &AuditContext<'_>) -> Result<Vec<Detection>, Failure> {
    let openings = option_openings(context.state, context.case_id);
    if openings.is_empty() {
        return Ok(Vec::new());
    }
    let steps = finishing_steps(context.state, context.case_id, &context.gaps.gaps);
    Ok(openings
        .into_iter()
        .map(|opening| {
            let subject = opening.option;
            let mut facts = Vec::new();
            if let Some(question) = context.state.current(opening.question) {
                facts.push(fact(
                    format!("question:{}", opening.question),
                    vec![question.reference()],
                ));
            }
            facts.push(fact(
                format!("failed_criteria:{}", opening.failed_criteria.len()),
                opening.failed_criteria.clone(),
            ));
            if let Some(gap_id) = steps
                .steps
                .iter()
                .filter(|step| step.step == FinishingStepKind::AlternativeOpen)
                .find(|step| step.subject_refs.first() == Some(&subject))
                .and_then(|step| step.gap_id.as_ref())
            {
                facts.push(fact(format!("frontier_gap:{gap_id}"), vec![]));
            }
            Detection {
                subject_refs: vec![subject],
                related_refs: opening.failed_criteria,
                facts,
            }
        })
        .collect())
}

fn promoted_nothing_would_change_it(context: &AuditContext<'_>) -> Result<Vec<Detection>, Failure> {
    Ok(promoted_openings(context)
        .into_iter()
        .filter(|opening| opening.nothing_would_change)
        .map(|opening| Detection {
            subject_refs: vec![opening.conclusion],
            related_refs: Vec::new(),
            facts: vec![fact("would_change:none_recorded", vec![opening.conclusion])],
        })
        .collect())
}

fn answered_without_evidence(context: &AuditContext<'_>) -> Result<Vec<Detection>, Failure> {
    let state = context.state;
    let mut detections = Vec::new();
    for question in context.current(Kind::Question) {
        let body = content(&question.body);
        if field(body, "disposition").and_then(Value::as_str) != Some("answered") {
            continue;
        }
        let cited: Vec<RevisionRef> = field(body, "evidence_refs")
            .and_then(Value::as_array)
            .into_iter()
            .flatten()
            .filter_map(|item| exact_ref(Some(item)))
            .collect();
        // Each cited record as it stands now: an answer whose every cited
        // record is retracted, rejected or superseded cites nothing in use.
        let ended: Vec<RevisionRef> = cited
            .iter()
            .filter_map(|reference| state.current(reference.id))
            .filter(|record| ended(record))
            .map(Record::reference)
            .collect();
        let subject = question.reference();
        let facts = if cited.is_empty() {
            vec![fact("evidence_refs:none", vec![subject])]
        } else if ended.len() == cited.len() {
            vec![fact("evidence_refs:all_out_of_use", ended.clone())]
        } else {
            continue;
        };
        detections.push(Detection {
            subject_refs: vec![subject],
            related_refs: ended,
            facts,
        });
    }
    Ok(detections)
}
