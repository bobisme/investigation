//! Deterministic descriptions of the structural gap rules, and explanations of
//! individual gaps by stable `gap_id`.
//!
//! A gap ID spells the rule that emitted it and the subject IDs it covers, so
//! any well-formed gap ID can be explained, including one that the current
//! snapshot no longer emits. A description reports what a rule inspects; it is
//! not evidence, and a changed rule version is not newly acquired evidence.

use schemars::JsonSchema;
use serde::Serialize;
use serde_json::json;

use crate::{
    gap_rules::{GAP_RULE_VERSION, Gap, GapInventory, GapStatus},
    identity::{Id, Kind},
    state::State,
    wire::{ErrorCode, Failure, Snapshot},
};

pub const GAP_EXPLANATION_VERSION: &str = "inv.gap_explanation.v1";

struct RuleSpec {
    rule_id: &'static str,
    subject_kinds: &'static [Kind],
    status: GapStatus,
    condition: &'static str,
    inspected_fields: &'static [&'static str],
    suggested_operation: Option<&'static str>,
    persistence: &'static str,
}

/// Every rule emitted by `GAP_RULE_VERSION`, in rule ID order. A test checks
/// this table against the rule engine source so the two cannot drift.
const RULES: &[RuleSpec] = &[
    RuleSpec {
        rule_id: "artifact.repeated_identical_bytes",
        subject_kinds: &[Kind::Artifact],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is active, not in record mode, and has an open Question or no Question at all. 3 or more current Artifacts that no Run lists in artifact_refs and that are not withdrawn or retracted share one digest, were first recorded across 3 or more distinct transactions, and no consequence was recorded at or after the last of them. Threshold identical_acquisitions = 3 (stall.v2).",
        inspected_fields: &[
            "digest, status and source of each Artifact",
            "artifact_refs of each Run",
            "acceptance sequence of every revision in the case",
        ],
        suggested_operation: None,
        persistence: "Stops when a consequence is recorded at or after the last counted transaction (a discriminating Assessment, a known Comparison outcome, any Conclusion or Decision, a Hypothesis rejected or retired, an Option ruled out, withdrawn or superseded, or an Assumption assessed), or when the case is paused, closed or has every Question resolved.",
    },
    RuleSpec {
        rule_id: "assessment.answered_later",
        subject_kinds: &[Kind::Assessment],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed and records a live Conclusion (candidate, review_ready or validated). A current Assessment contradicts a Hypothesis the Conclusion affirms (confirmed_refs or causal_factors; with none, the one supported Hypothesis it keeps open), or supports a rival it keeps open (support for a rival it rules out is not reported: an Assessment that contradicts that rival exists, so the answer has weighed it); another current Assessment of the same Hypothesis has the opposite relation (supports against contradicts) and weighs newer evidence: an Observation whose source was acquired after every source of the first one's evidence, or, recorded after it, the first one's own evidence; and the Conclusion's contradiction_refs name neither the Assessment nor its evidence. One gap per Assessment. No text is read and nothing is dismissed: the Assessment still counts against the answer. A finishing rule (ADR 0031, ADR 0030 addendum, bn-ohe6).",
        inspected_fields: &[
            "confirmed_refs, causal_factors, kept_open, ruled_out_refs and contradiction_refs of the Conclusion",
            "status, subject_ref, relation and evidence_refs of each Assessment, and the sequence of its first revision",
            "the sources each cited Observation's basis Artifact traces to, and the sequence of each source's first revision",
        ],
        suggested_operation: Some("assessment.supersede"),
        persistence: "Stops when the Assessment is superseded or retracted, the later ones are, the Conclusion names it or its evidence in contradiction_refs, the Conclusion no longer affirms or names the Hypothesis as it did, no live Conclusion remains, or the case closes.",
    },
    RuleSpec {
        rule_id: "case.answered_not_closed",
        subject_kinds: &[Kind::Case],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed and records an answer: a Conclusion with status candidate, review_ready or validated, or a Decision proposed or accepted. Every current Question is resolved (or the case has none), every answer is validated or accepted and needs no review, no Inquiry is open (draft or frozen with no Run of it that ended), and the case needs no Retrospective or has a current one. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "lifecycle and mode of the Case",
            "status of each Conclusion and lifecycle of each Decision",
            "disposition of each Question",
            "lifecycle of each Inquiry and execution_status of the Runs that executed it",
            "material work and the status and snapshot of each Retrospective",
        ],
        suggested_operation: Some("case.close"),
        persistence: "Stops when the case is closed, a Question opens, or the answer is withdrawn.",
    },
    RuleSpec {
        rule_id: "case.blockers_unchanged",
        subject_kinds: &[Kind::Case],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is active, not in record mode, and has an open Question or no Question at all. A blocker stays unchanged while 5 or more transactions are accepted after both its last change and the last consequence. Blockers are Observations emitted by observation.invalid_or_missing_source_match and Runs with execution_status blocked. Threshold unchanged_transactions = 5 (stall.v2).",
        inspected_fields: &[
            "observation.invalid_or_missing_source_match gaps and the revisions they read",
            "execution_status of each Run",
            "acceptance sequence of every revision in the case",
        ],
        suggested_operation: None,
        persistence: "Stops when every listed blocker is revised, or a consequence is recorded so that fewer than 5 transactions follow it; also when the case is paused, closed or has every Question resolved.",
    },
    RuleSpec {
        rule_id: "case.collection_without_consequence",
        subject_kinds: &[Kind::Case],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is active, not in record mode, and has an open Question or no Question at all. The most recent 4 or more transactions that created an Observation, Run, Source or Artifact have no transaction after or among them that records a consequence; a Review or Objection that read an Observation, Run, Source or Artifact is one (stall.v2). This is the definition the case.collection_without_consequence blindspot check uses. Threshold collection_transactions = 4 (stall.v2).",
        inspected_fields: &[
            "acceptance sequence and revision of every record revision in the case",
            "relation of each Assessment, outcome of each Comparison, lifecycle of each Hypothesis and Option, status of each Assumption",
            "lifecycle and mode of the Case, disposition of each Question",
        ],
        suggested_operation: None,
        persistence: "Stops when a consequence is recorded at or after the last counted transaction (a discriminating Assessment, a known Comparison outcome, any Conclusion or Decision, a Hypothesis rejected or retired, an Option ruled out, withdrawn or superseded, or an Assumption assessed), or when the case is paused, closed or has every Question resolved.",
    },
    RuleSpec {
        rule_id: "case.planned_inquiries_exhausted",
        subject_kinds: &[Kind::Case],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is active, not in record mode, and has an open Question or no Question at all. The case has 2 or more current Inquiry plans (a plan replaced by an amended successor is not counted), and every one is retired or has at least one Run and only Runs that failed, were cancelled or blocked, have missing evidence or invalid evidence validity, or were completed and cited only by inconclusive or non_diagnostic Assessments. No consequence was recorded at or after the last of them. Threshold exhausted_plans = 2 (stall.v2).",
        inspected_fields: &[
            "lifecycle and predecessor_ref of each Inquiry",
            "intent.plan_ref, execution_status, evidence_completeness and evidence_validity of each Run",
            "run_ref of each Observation",
            "evidence_refs and relation of each Assessment",
        ],
        suggested_operation: None,
        persistence: "Stops when a consequence is recorded at or after the last counted transaction (a discriminating Assessment, a known Comparison outcome, any Conclusion or Decision, a Hypothesis rejected or retired, an Option ruled out, withdrawn or superseded, or an Assumption assessed), or when the case is paused, closed or has every Question resolved.",
    },
    RuleSpec {
        rule_id: "case.preserve_declared_time_sensitive_source",
        subject_kinds: &[Kind::Case],
        status: GapStatus::RequiresSource,
        condition: "The case header sets extension inv.time_sensitive_preservation to true or sets a non-null inv.preservation_deadline.",
        inspected_fields: &[
            "header.extensions.inv.time_sensitive_preservation",
            "header.extensions.inv.preservation_deadline",
        ],
        suggested_operation: Some("source.add"),
        persistence: "Emitted while the declaration stands; this rule version reads only the declaration and does not check for a linked source.",
    },
    RuleSpec {
        rule_id: "case.ready_to_close_without_retrospective",
        subject_kinds: &[Kind::Case],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed and records an answer: a Conclusion with status candidate, review_ready or validated, or a Decision proposed or accepted. Every current Question is resolved (or the case has none), every answer is validated or accepted and needs no review, no Inquiry is open, the case records material work that case.close needs a Retrospective for, and no Retrospective is recorded whose snapshot covers that work. A finishing rule (ADR 0031); slice-gaps.v2 read the extension inv.closure_ready instead.",
        inspected_fields: &[
            "lifecycle of the Case",
            "status of each Conclusion and lifecycle of each Decision",
            "disposition of each Question",
            "lifecycle of each Inquiry and execution_status of the Runs that executed it",
            "material work and the status and snapshot of each Retrospective",
        ],
        suggested_operation: Some("retrospective.record"),
        persistence: "Stops when a current Retrospective covers the material work, the case closes, a Question opens, or the answer is withdrawn.",
    },
    RuleSpec {
        rule_id: "comparison.stale_dependency_revision",
        subject_kinds: &[Kind::Comparison],
        status: GapStatus::StaleDueToRevision,
        condition: "A non-retracted Comparison names an option_ref or criterion_ref revision older than the current revision of that record.",
        inspected_fields: &["retracted", "option_ref", "criterion_ref"],
        suggested_operation: Some("comparison.revise"),
        persistence: "Stops when the Comparison names the current Option and Criterion revisions or is retracted.",
    },
    RuleSpec {
        rule_id: "conclusion.candidate_not_in_review",
        subject_kinds: &[Kind::Conclusion],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed. A Conclusion with status candidate cites support, no Inquiry is open on a question it answers, and no earlier finishing step that changes what a review reads is left on it: an open alternative (conclusion.rivals_unaddressed, or hypothesis.contradicted_still_live on a hypothesis it names) or a review it needs (freshness.needs_review, conclusion.disputed). A candidate with no caveat is first asked to state one, which conclusion.request_review requires. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "status and support_refs of the Conclusion",
            "what it confirms, rules out and leaves open (the conclusion account of ADR 0029)",
            "lifecycle of each Inquiry and the hypotheses its predictions name",
            "effective freshness and open Objections of the Conclusion",
        ],
        suggested_operation: Some("conclusion.request_review"),
        persistence: "Stops when the Conclusion is put up for review, validated, rejected, retracted or superseded, or the case closes.",
    },
    RuleSpec {
        rule_id: "conclusion.causal_claim_without_rival_account",
        subject_kinds: &[Kind::Conclusion],
        status: GapStatus::RequiresSource,
        condition: "A live Conclusion lists causal_factors, no Hypothesis named by those factors records rival_refs, and the Conclusion gives no alternatives_not_useful_reason.",
        inspected_fields: &[
            "lifecycle",
            "causal_factors[].hypothesis_ref",
            "rival_refs of each named Hypothesis",
            "alternatives_not_useful_reason",
        ],
        suggested_operation: Some("hypothesis.create"),
        persistence: "Stops when a named Hypothesis records a rival, the Conclusion records a bounded reason, or the Conclusion is no longer live.",
    },
    RuleSpec {
        rule_id: "conclusion.disputed",
        subject_kinds: &[Kind::Conclusion],
        status: GapStatus::StaleDueToRevision,
        condition: "A live Conclusion has effective_disposition or status disputed, or an open Objection names it as subject_ref.",
        inspected_fields: &[
            "lifecycle",
            "effective_disposition",
            "status",
            "subject_ref and status of each Objection",
        ],
        suggested_operation: Some("review.submit"),
        persistence: "Stops when no disputed disposition or open Objection remains, or the Conclusion is no longer live.",
    },
    RuleSpec {
        rule_id: "conclusion.no_recorded_reasoning",
        subject_kinds: &[Kind::Conclusion, Kind::Hypothesis],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed. A Conclusion with status candidate or review_ready confirms explanations (confirmed_refs or causal_factors) and no current Assessment supports any of them. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "confirmed_refs and causal_factors of the Conclusion",
            "relation, status and subject_ref of each Assessment",
        ],
        suggested_operation: Some("assessment.add"),
        persistence: "Stops when a current supporting Assessment of a confirmed explanation is recorded, the Conclusion confirms none, or it is no longer live.",
    },
    RuleSpec {
        rule_id: "conclusion.nothing_would_change_it",
        subject_kinds: &[Kind::Conclusion],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed. A Conclusion with status candidate or review_ready records no would_change, no confidence.what_would_change_it, and confirms no explanation with a falsifier. A validated Conclusion is not asked: amending it would undo the validation. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "would_change and confidence.what_would_change_it of the Conclusion",
            "possible_falsifiers of each Hypothesis it confirms",
        ],
        suggested_operation: Some("conclusion.amend"),
        persistence: "Stops when the Conclusion or an explanation it confirms records what would change it, or the Conclusion is no longer live.",
    },
    RuleSpec {
        rule_id: "conclusion.rests_on_revised_claim",
        subject_kinds: &[Kind::Conclusion],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed and records a live Conclusion (candidate or review_ready, not yet supported by a current review). Its support_refs cite an Observation that another current, unretracted Observation of the same case revises (a `revises` link), and the Conclusion neither cites the reviser in support_refs or contradiction_refs nor names the reviser's ID in a caveat. One gap per Conclusion. No text is read beyond the caveat's use of the reviser's ID, and the link does not say which passage is right: both stay evidence of what the source said. A finishing rule (ADR 0037, bn-dae3).",
        inspected_fields: &[
            "support_refs, contradiction_refs and caveats of the Conclusion",
            "the revises links (observation_ref) and status of each Observation of the case",
        ],
        suggested_operation: Some("conclusion.amend"),
        persistence: "Stops when the Conclusion cites the reviser, a caveat names the reviser's ID, the Conclusion no longer cites the revised Observation, the reviser is retracted, a current review supports the Conclusion, the Conclusion is no longer live, or the case closes.",
    },
    RuleSpec {
        rule_id: "conclusion.review_ready_not_validated",
        subject_kinds: &[Kind::Conclusion],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed. A Conclusion with status review_ready is not validated, no Inquiry is open on a question it answers, and no open alternative or needed review is left on it. The suggested operation is conclusion.validate when a submitted supporting validation Review of its current revision exists, else review.submit. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "status of the Conclusion",
            "kind, status, verdict and subject_ref of each Review",
            "lifecycle of each Inquiry and the hypotheses its predictions name",
            "effective freshness and open Objections of the Conclusion",
        ],
        suggested_operation: Some("review.submit"),
        persistence: "Stops when the Conclusion is validated, rejected, retracted or superseded, or the case closes.",
    },
    RuleSpec {
        rule_id: "conclusion.rivals_unaddressed",
        subject_kinds: &[Kind::Conclusion, Kind::Hypothesis],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed. A Conclusion with status candidate or review_ready leaves live (proposed or active) Hypotheses of the question it answers unaddressed: it neither confirms them, rules them out, keeps them open with a reason (kept_open) nor names them in contradiction_refs, and no other current Conclusion confirms them. One that confirms does not count when a current Conclusion rules the Hypothesis out, keeps it open or names it against itself. The question is that of an explanation it confirms (ADR 0029); with none confirmed, the case's only Question. One gap per Conclusion naming every such Hypothesis. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "status, confirmed_refs, ruled_out_refs, kept_open, contradiction_refs and causal_factors of each Conclusion",
            "lifecycle and question_ref of each Hypothesis",
            "the Questions of the case",
        ],
        suggested_operation: Some("conclusion.amend"),
        persistence: "Stops when the Conclusion confirms, rules out, keeps open or names each such Hypothesis, another current Conclusion confirms it and none contests it, each is rejected or retired, or the Conclusion is no longer live.",
    },
    RuleSpec {
        rule_id: "decision.accepted_with_unresolved_hard_cell",
        subject_kinds: &[Kind::Decision],
        status: GapStatus::StaleDueToRevision,
        condition: "A Decision has lifecycle accepted while the same rule version emits any decision.hard_criterion_cell_missing or decision.hard_criterion_cell_unknown gap in the case.",
        inspected_fields: &["lifecycle", "hard-criterion cell gaps in the case"],
        suggested_operation: Some("decision.propose"),
        persistence: "Stops when no hard-criterion cell gap remains in the case or the Decision is no longer accepted.",
    },
    RuleSpec {
        rule_id: "decision.hard_criterion_cell_missing",
        subject_kinds: &[Kind::Option, Kind::Criterion],
        status: GapStatus::RequiresSource,
        condition: "An active hard Criterion and an applicable Option (same question when the Criterion names one, inside the Criterion's option_refs when present, and not ruled_out, withdrawn or superseded) have no non-retracted Comparison for the pair.",
        inspected_fields: &[
            "Criterion kind, lifecycle, question_ref, scope.question_ref and option_refs",
            "Option question_ref and lifecycle",
            "option_ref, criterion_ref and retracted of each Comparison",
        ],
        suggested_operation: Some("comparison.add"),
        persistence: "Stops when a Comparison covers the pair, or the Option or Criterion leaves scope.",
    },
    RuleSpec {
        rule_id: "decision.hard_criterion_cell_unknown",
        subject_kinds: &[Kind::Comparison],
        status: GapStatus::RequiresSource,
        condition: "A non-retracted Comparison whose dependencies are current refers to a hard Criterion and records outcome unknown.",
        inspected_fields: &["retracted", "criterion_ref", "Criterion kind", "outcome"],
        suggested_operation: Some("comparison.revise"),
        persistence: "Stops when the Comparison records a known outcome or is retracted. An unknown outcome is never read as a pass or a fail.",
    },
    RuleSpec {
        rule_id: "decision.option_criterion_cell_missing",
        subject_kinds: &[Kind::Option, Kind::Criterion],
        status: GapStatus::RequiresSource,
        condition: "An active Criterion that is not hard and an applicable Option (same question when the Criterion names one, inside the Criterion's option_refs when present, and not ruled_out, withdrawn or superseded) have no non-retracted Comparison for the pair.",
        inspected_fields: &[
            "Criterion kind, lifecycle, question_ref, scope.question_ref and option_refs",
            "Option question_ref and lifecycle",
            "option_ref, criterion_ref and retracted of each Comparison",
        ],
        suggested_operation: Some("comparison.add"),
        persistence: "Stops when a Comparison covers the pair, or the Option or Criterion leaves scope.",
    },
    RuleSpec {
        rule_id: "decision.proposed_not_accepted",
        subject_kinds: &[Kind::Decision],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed. A Decision is proposed, no Inquiry is open on its question, and no earlier finishing step (needs review, an unresolved hard cell) is left on it. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "lifecycle and question_ref of the Decision",
            "kind, status, verdict and subject_ref of each Review",
            "lifecycle of each Inquiry",
        ],
        suggested_operation: Some("decision.accept"),
        persistence: "Stops when the Decision is accepted or superseded, or the case closes.",
    },
    RuleSpec {
        rule_id: "freshness.needs_review",
        subject_kinds: &[
            Kind::Assessment,
            Kind::Comparison,
            Kind::Conclusion,
            Kind::Decision,
        ],
        status: GapStatus::StaleDueToRevision,
        condition: "A live Assessment, Comparison, Conclusion or Decision has effective freshness needs_review in the dependency index: a record it relies on, directly or transitively, was withdrawn, retracted, retired, rejected or superseded, was materially revised, became invalid or less valid, or was newly judged doubtful, or a reviewed membership or closure changed. Lifecycle-only and benign judgment revisions do not emit it.",
        inspected_fields: &[
            "every exact revision reference in the record body and the records it cites",
            "substantive basis of each cited record",
            "withdrawals, source_assessment and effective measurement validity of cited records",
            "validation review memberships and read_set",
        ],
        suggested_operation: None,
        persistence: "Stops when the record is replaced, retracted or superseded, or the change it relies on is reverted; the reason lists each cause and the dependency path to it.",
    },
    RuleSpec {
        rule_id: "hypothesis.contradicted_still_live",
        subject_kinds: &[Kind::Hypothesis],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed and records an answer: a Conclusion with status candidate, review_ready or validated, or a Decision proposed or accepted. A Hypothesis is proposed or active, has at least one current Assessment, every current Assessment of it contradicts it, and no live Conclusion already reports it under conclusion.rivals_unaddressed. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "lifecycle of the Hypothesis",
            "relation, status, subject_ref and evidence_refs of each Assessment",
            "what each live Conclusion leaves unaddressed",
        ],
        suggested_operation: Some("hypothesis.disposition"),
        persistence: "Stops when the Hypothesis is rejected or retired, a current Assessment that does not contradict it is recorded, or the case closes.",
    },
    RuleSpec {
        rule_id: "hypothesis.disposition_needs_review",
        subject_kinds: &[Kind::Hypothesis],
        status: GapStatus::StaleDueToRevision,
        condition: "A Hypothesis is rejected_within_scope or retired and its effective freshness is needs_review in the dependency index: an assessment or evidence its disposition cites was retracted, superseded or withdrawn, or another record it relies on changed (bn-2bwy).",
        inspected_fields: &[
            "lifecycle of the Hypothesis",
            "evidence_refs of its disposition and the records they cite",
        ],
        suggested_operation: Some("hypothesis.disposition"),
        persistence: "Stops when the Hypothesis is reopened (lifecycle active), which records reopened_from and keeps the earlier revisions readable.",
    },
    RuleSpec {
        rule_id: "hypothesis.no_assessment",
        subject_kinds: &[Kind::Hypothesis],
        status: GapStatus::RequiresSource,
        condition: "A live Hypothesis (not retired, rejected, retracted or superseded) is not the exact subject_ref revision of any Assessment.",
        inspected_fields: &["lifecycle", "status", "subject_ref of each Assessment"],
        suggested_operation: Some("assessment.add"),
        persistence: "Stops when an Assessment names the current Hypothesis revision or the Hypothesis is no longer live. Amending the Hypothesis reopens it.",
    },
    RuleSpec {
        rule_id: "inquiry.confirmatory_plan_unfrozen",
        subject_kinds: &[Kind::Inquiry],
        status: GapStatus::ReadyToAnalyze,
        condition: "An Inquiry in confirmatory mode has a lifecycle other than frozen or retired; a missing lifecycle reads as draft.",
        inspected_fields: &["inquiry.mode", "lifecycle"],
        suggested_operation: Some("inquiry.freeze"),
        persistence: "Stops when the Inquiry is frozen or retired.",
    },
    RuleSpec {
        rule_id: "observation.invalid_or_missing_source_match",
        subject_kinds: &[Kind::Observation],
        status: GapStatus::BlockedByQuality,
        condition: "A non-retracted Observation has effective measurement validity invalid, or its basis selector validation or text quote state is not_found.",
        inspected_fields: &[
            "status, retracted and lifecycle",
            "effective measurement validity",
            "basis.selector.validation",
            "basis.text_quote.state",
        ],
        suggested_operation: Some("observation.correct"),
        persistence: "Stops when the Observation is retracted, or its effective validity is no longer invalid and neither source match is not_found.",
    },
    RuleSpec {
        rule_id: "observation.validity_context_missing",
        subject_kinds: &[Kind::Observation],
        status: GapStatus::BlockedByQuality,
        condition: "A non-retracted Observation that records a measurement (a measurement value, measurement fields, a run_ref or an interventional evidence kind) and is not flagged by observation.invalid_or_missing_source_match has unknown effective measurement validity or no measurement_assessment. A text or binary Observation with none of those is an extracted statement, such as a quote or a code reading, and is not read by this rule.",
        inspected_fields: &[
            "status, retracted and lifecycle",
            "value.kind, measurement, run_ref and evidence_kind",
            "effective measurement validity",
            "measurement_assessment",
        ],
        suggested_operation: Some("measurement.assess"),
        persistence: "Stops when the Observation has a measurement_assessment and a known effective validity, or it is retracted. Validity recorded with observation.add is the recorder's own statement and does not stop it.",
    },
    RuleSpec {
        rule_id: "option.unaddressed",
        subject_kinds: &[Kind::Option],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed and records an answer: a Conclusion with status candidate, review_ready or validated, or a Decision proposed or accepted. An Option of a Question that a live answer answers (the question of an explanation a Conclusion confirms, the case's only Question, or a Decision's question_ref) has lifecycle proposed and is not the option a live Decision selects. One gap per Option. A finishing rule (ADR 0031, bn-yni5).",
        inspected_fields: &[
            "lifecycle and question_ref of the Option",
            "choice of each live Decision",
            "the questions each live answer answers",
            "outcome of each Comparison of the Option, for the criterion its rule-out can cite",
        ],
        suggested_operation: Some("option.disposition"),
        persistence: "Stops when the Option is disposed of (eligible, ruled_out, withdrawn or superseded), a live Decision selects it, no live answer answers its question, or the case closes.",
    },
    RuleSpec {
        rule_id: "question.answer_recorded_but_open",
        subject_kinds: &[Kind::Question, Kind::Conclusion, Kind::Decision],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is not closed. An open Question is answered by a validated Conclusion or an accepted Decision with no earlier finishing step left on it, and no Inquiry is open on the Question. A Conclusion answers the question of an explanation it confirms, else a Question that cites it in evidence_refs, else the case's only Question; a Decision answers its question_ref. A finishing rule (ADR 0031).",
        inspected_fields: &[
            "disposition and evidence_refs of the Question",
            "status of each Conclusion and lifecycle and question_ref of each Decision",
            "what each Conclusion confirms (ADR 0029)",
            "lifecycle of each Inquiry",
        ],
        suggested_operation: Some("question.resolve"),
        persistence: "Stops when the Question is resolved, or the answer is no longer validated or accepted.",
    },
    RuleSpec {
        rule_id: "review.stale_read_set",
        subject_kinds: &[Kind::Review],
        status: GapStatus::StaleDueToRevision,
        condition: "A Review's read_set names a revision older than the current revision of that record, and the change since is not benign under the freshness index's predicate (lifecycle metadata, a concern-free Source judgment or a measurement judgment that keeps effective validity are benign).",
        inspected_fields: &["read_set"],
        suggested_operation: Some("review.submit"),
        persistence: "Emitted while this Review's read_set names revisions with non-benign successors; a fresh Review over current revisions does not carry it.",
    },
    RuleSpec {
        rule_id: "run.outcome_incomplete_or_unknown",
        subject_kinds: &[Kind::Run],
        status: GapStatus::RequiresExternalAction,
        condition: "A Run has execution_status declared, running, unknown or absent, or evidence_completeness partial, missing, unknown or absent. A Run with a terminal status that an Observation cites through run_ref is not listed: its result is recorded.",
        inspected_fields: &["execution_status", "evidence_completeness"],
        suggested_operation: Some("run.reconcile"),
        persistence: "Stops when the Run records a terminal status with complete evidence, or, for a Run with a terminal status, when an Observation cites it. A process status is never read as evidence validity.",
    },
    RuleSpec {
        rule_id: "run.repeated_same_failure",
        subject_kinds: &[Kind::Inquiry, Kind::Run],
        status: GapStatus::ReadyToAnalyze,
        condition: "The case is active, not in record mode, and has an open Question or no Question at all. The last 3 or more Runs of one plan (intent.plan_ref) or one exploration intent (the same trimmed intent text) each ended with the same failed prerequisite: execution_status failed, cancelled or blocked, evidence_completeness missing, evidence_validity invalid, or completed and cited only by inconclusive or non_diagnostic Assessments. The plan is not retired, and no consequence was recorded at or after the last of them. The subject is the plan, or the first Run of the exploration intent. Threshold consecutive_failed_runs = 3 (stall.v2).",
        inspected_fields: &[
            "intent, execution_status, evidence_completeness, evidence_validity and artifact_refs of each Run",
            "lifecycle of the plan",
            "run_ref of each Observation",
            "evidence_refs and relation of each Assessment",
        ],
        suggested_operation: None,
        persistence: "Stops when a consequence is recorded at or after the last counted transaction (a discriminating Assessment, a known Comparison outcome, any Conclusion or Decision, a Hypothesis rejected or retired, an Option ruled out, withdrawn or superseded, or an Assumption assessed), or when the case is paused, closed or has every Question resolved.",
    },
];

/// What one rule inspects and when it emits a gap.
#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GapRuleDescription {
    pub rule_id: String,
    pub rule_version: String,
    /// Record kind prefixes of the subjects a gap from this rule covers.
    pub subject_kinds: Vec<String>,
    pub emitted_status: GapStatus,
    pub condition: String,
    pub inspected_fields: Vec<String>,
    pub suggested_operation: Option<String>,
    /// When the rule stops emitting the gap.
    pub persistence: String,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GapSubjectState {
    pub id: Id,
    /// The subject's revision at the snapshot, or null when the case has no such record.
    pub current_revision: Option<u64>,
}

#[derive(Clone, Debug, Eq, PartialEq, Serialize, JsonSchema)]
#[serde(deny_unknown_fields)]
pub struct GapExplanation {
    pub schema_version: String,
    pub case_id: Id,
    pub snapshot: Snapshot,
    pub rule_version: String,
    pub gap_id: String,
    /// Whether the rule emits this gap at `snapshot`.
    pub emitted: bool,
    pub rule: GapRuleDescription,
    pub subjects: Vec<GapSubjectState>,
    /// The emitted gap, when `emitted` is true.
    pub gap: Option<Gap>,
    pub limits: Vec<String>,
}

fn describe(spec: &RuleSpec) -> GapRuleDescription {
    GapRuleDescription {
        rule_id: spec.rule_id.into(),
        rule_version: GAP_RULE_VERSION.into(),
        subject_kinds: spec
            .subject_kinds
            .iter()
            .map(|kind| kind.prefix().to_owned())
            .collect(),
        emitted_status: spec.status,
        condition: spec.condition.into(),
        inspected_fields: spec
            .inspected_fields
            .iter()
            .map(|field| (*field).to_owned())
            .collect(),
        suggested_operation: spec.suggested_operation.map(str::to_owned),
        persistence: spec.persistence.into(),
    }
}

/// Every rule of the current gap rule version, in rule ID order.
pub fn gap_rules() -> Vec<GapRuleDescription> {
    RULES.iter().map(describe).collect()
}

pub fn gap_rule(rule_id: &str) -> Option<GapRuleDescription> {
    RULES
        .iter()
        .find(|spec| spec.rule_id == rule_id)
        .map(describe)
}

pub fn gap_rule_ids() -> impl Iterator<Item = &'static str> {
    RULES.iter().map(|spec| spec.rule_id)
}

fn unknown_rule(rule_id: &str, path: &str) -> Failure {
    let mut failure = Failure::new(
        ErrorCode::UnknownReference,
        format!(
            "Gap rule version {GAP_RULE_VERSION} has no rule {rule_id:?}. A rule from another version is not evidence about this case."
        ),
    )
    .at(path);
    failure.error.expected = Some(json!(gap_rule_ids().collect::<Vec<_>>()));
    failure.error.actual = Some(json!(rule_id));
    failure
}

/// Reject a rule ID that the current rule version does not define.
pub fn require_rule(rule_id: &str, path: &str) -> Result<(), Failure> {
    if RULES.iter().any(|spec| spec.rule_id == rule_id) {
        Ok(())
    } else {
        Err(unknown_rule(rule_id, path))
    }
}

/// Split a gap ID into its rule ID and subject IDs. The spelling must be the
/// canonical one the rule engine emits: `gap:RULE_ID:ID[+ID...]` with subject
/// IDs distinct and in [`State::creation_key`] order: by kind, then in the
/// order `state` created them (ADR 0026).
pub fn parse_gap_id(state: &State, gap_id: &str) -> Result<(String, Vec<Id>), Failure> {
    let malformed = || {
        let mut failure = Failure::new(
            ErrorCode::InvalidInput,
            "Supply a gap ID as emitted by frontier or next: gap:RULE_ID:SUBJECT_ID[+SUBJECT_ID...].",
        )
        .at("/gap_id");
        failure.error.actual = Some(json!(gap_id));
        failure
    };
    let rest = gap_id.strip_prefix("gap:").ok_or_else(malformed)?;
    let (rule_id, subjects) = rest.split_once(':').ok_or_else(malformed)?;
    if rule_id.is_empty() || subjects.is_empty() {
        return Err(malformed());
    }
    let ids = subjects
        .split('+')
        .map(str::parse::<Id>)
        .collect::<Result<Vec<_>, _>>()
        .map_err(|_| malformed())?;
    let mut canonical = ids.clone();
    canonical.sort_by_key(|id| state.creation_key(*id));
    canonical.dedup();
    if canonical != ids {
        let mut failure = malformed();
        failure.error.message = "The gap ID lists its subject IDs out of canonical order or more than once; use the spelling frontier emits.".into();
        failure.error.expected = Some(json!(format!(
            "gap:{rule_id}:{}",
            canonical
                .iter()
                .map(ToString::to_string)
                .collect::<Vec<_>>()
                .join("+")
        )));
        return Err(failure);
    }
    Ok((rule_id.to_owned(), ids))
}

/// Explain `gap_id` against an inventory enumerated from `state`. The rule is
/// named for any well-formed gap ID of the current rule version, whether or
/// not the inventory emits it.
pub fn explain_gap(
    state: &State,
    inventory: &GapInventory,
    gap_id: &str,
) -> Result<GapExplanation, Failure> {
    let (rule_id, subject_ids) = parse_gap_id(state, gap_id)?;
    let rule = gap_rule(&rule_id).ok_or_else(|| unknown_rule(&rule_id, "/gap_id"))?;
    let gap = inventory
        .gaps
        .iter()
        .find(|gap| gap.gap_id == gap_id)
        .cloned();
    let subjects = subject_ids
        .iter()
        .map(|id| GapSubjectState {
            id: *id,
            current_revision: state
                .current(*id)
                .filter(|record| record.header.case_id == inventory.case_id)
                .map(|record| record.reference().revision),
        })
        .collect();
    let mut limits = vec![
        "The description reports which committed fields the rule reads; it is not evidence and does not judge whether the suggested operation is a good method.".to_owned(),
        "A gap is identified by its rule and subject IDs, so a changed rule version can rename or retire a gap without any new evidence.".to_owned(),
    ];
    if gap.is_none() {
        limits.push(
            "The rule does not emit this gap at this snapshot: its condition does not hold for these subjects, or a subject is absent from the case. Absence is not proof that the underlying question is settled.".into(),
        );
    }
    Ok(GapExplanation {
        schema_version: GAP_EXPLANATION_VERSION.into(),
        case_id: inventory.case_id,
        snapshot: inventory.snapshot.clone(),
        rule_version: inventory.rule_version.clone(),
        gap_id: gap_id.to_owned(),
        emitted: gap.is_some(),
        rule,
        subjects,
        gap,
        limits,
    })
}

#[cfg(test)]
mod tests {
    use std::collections::BTreeSet;

    use super::*;

    /// Rule IDs spelled in the rule engine: literals on a `rule_id:` line, or a
    /// bare literal on its own line (the hard/soft cell branch).
    fn engine_rule_ids() -> BTreeSet<String> {
        let source = include_str!("gap_rules.rs");
        let engine = source
            .split("#[cfg(test)]")
            .next()
            .expect("rule engine source");
        let mut ids = BTreeSet::new();
        for line in engine.lines() {
            let trimmed = line.trim().trim_end_matches(',');
            let literal = if let Some(rest) = trimmed.strip_prefix("rule_id: ") {
                rest.trim_end_matches(',')
            } else if trimmed.starts_with('"') && trimmed.ends_with('"') {
                trimmed
            } else {
                continue;
            };
            let Some(text) = literal
                .strip_prefix('"')
                .and_then(|text| text.strip_suffix('"'))
            else {
                continue;
            };
            let shaped = text.matches('.').count() == 1
                && !text.ends_with('.')
                && !text.ends_with('_')
                && text
                    .bytes()
                    .all(|byte| byte.is_ascii_lowercase() || matches!(byte, b'.' | b'_'));
            if shaped {
                ids.insert(text.to_owned());
            }
        }
        ids
    }

    #[test]
    fn the_rule_table_matches_every_rule_the_engine_emits() {
        let table: BTreeSet<String> = gap_rule_ids().map(str::to_owned).collect();
        assert_eq!(table.len(), RULES.len(), "rule IDs are unique");
        assert_eq!(engine_rule_ids(), table);
        let ordered: Vec<_> = gap_rule_ids().collect();
        let mut sorted = ordered.clone();
        sorted.sort_unstable();
        assert_eq!(ordered, sorted, "the table is in rule ID order");
        for rule in gap_rules() {
            assert_eq!(rule.rule_version, GAP_RULE_VERSION);
            assert!(!rule.subject_kinds.is_empty());
            assert!(!rule.condition.is_empty() && !rule.persistence.is_empty());
            assert!(!rule.inspected_fields.is_empty());
        }
    }

    #[test]
    fn gap_ids_parse_only_in_their_canonical_spelling() {
        let low = "hyp-000000000001";
        let high = "hyp-000000000002";
        let state = State::default();
        let (rule, ids) =
            parse_gap_id(&state, &format!("gap:hypothesis.no_assessment:{low}")).unwrap();
        assert_eq!(rule, "hypothesis.no_assessment");
        assert_eq!(ids.len(), 1);
        assert_eq!(
            parse_gap_id(&state, &format!("gap:x.y:{low}+{high}"))
                .unwrap()
                .1
                .len(),
            2
        );
        let reversed = parse_gap_id(&state, &format!("gap:x.y:{high}+{low}")).unwrap_err();
        assert_eq!(reversed.error.code, ErrorCode::InvalidInput);
        assert_eq!(
            reversed.error.expected,
            Some(json!(format!("gap:x.y:{low}+{high}")))
        );
        for malformed in [
            "",
            "gap:",
            "gap:rule",
            "gap::hyp-000000000001",
            "gap:rule:",
            "gap:rule:not-an-id",
            "hypothesis.no_assessment:hyp-000000000001",
        ] {
            let failure = parse_gap_id(&state, malformed).unwrap_err();
            assert_eq!(
                failure.error.path.as_deref(),
                Some("/gap_id"),
                "{malformed}"
            );
        }
    }

    #[test]
    fn unknown_rules_are_rejected_with_the_known_list() {
        let failure = require_rule("hypothesis.no_such_rule", "--rule").unwrap_err();
        assert_eq!(failure.error.code, ErrorCode::UnknownReference);
        assert!(failure.error.message.contains(GAP_RULE_VERSION));
        assert_eq!(
            failure.error.expected.unwrap().as_array().unwrap().len(),
            RULES.len()
        );
        assert!(require_rule("review.stale_read_set", "--rule").is_ok());
    }
}
