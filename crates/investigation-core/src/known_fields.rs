//! The record body fields this program knows, per kind (bn-317n, ADR 0014
//! addendum "a record with fields this program does not know").
//!
//! A newer program may add an optional field to a record body (`kept_open`
//! on a conclusion, `more_quotes` in an observation's basis). An older
//! program still reads such a journal, but a new revision it writes is built
//! from what it understands: an amend rebuilt from its own types drops the
//! field, and a lifecycle change that copies the body keeps a field whose
//! meaning it cannot weigh. Either way the record stops saying what its
//! author said. So this program refuses to write a new revision of a record
//! whose current body has a field it does not know (fail closed), and the
//! refusal says to use the newer program.
//!
//! The lists are this program's whole vocabulary. Debug builds check every
//! body this program creates or revises against them
//! ([`crate::state::OperationContext`]), so the test suite keeps them
//! complete: a change that adds a body field adds it here, or to
//! [`crate::basis::basis_fields`] for a kind with a reviewed basis.

use crate::{
    identity::Kind,
    state::Record,
    wire::{ErrorCode, Failure},
};
use serde_json::{Value, json};

/// The reason code a refusal carries in `error.expected.reason`.
pub const REASON: &str = "RECORD_FIELDS_UNKNOWN";

/// The fields of an observation's `basis`, both variants and the tag.
const OBSERVATION_BASIS: &[&str] = &[
    "kind",
    "artifact_ref",
    "selector",
    "text_quote",
    "more_quotes",
    "assertion",
    "context",
];

/// Whether this program knows top-level body field `key` of a record of
/// `kind`. Kinds this program never writes as records answer `true`.
pub fn knows(kind: Kind, key: &str) -> bool {
    if let Some((substantive, lifecycle)) = crate::basis::basis_fields(kind) {
        return substantive.contains(&key) || lifecycle.contains(&key);
    }
    // The typed fields and the metadata kept beside them, as the operations
    // that read these bodies list them.
    let typed = match kind {
        Kind::Observation => {
            crate::evidence::ObservationBody::FIELDS.contains(&key)
                || crate::observation_ops::OBSERVATION_METADATA.contains(&key)
        }
        Kind::Artifact => crate::evidence::ArtifactBody::FIELDS.contains(&key),
        Kind::Source => crate::source_ops::USE_FIELDS.contains(&key),
        _ => false,
    };
    if typed {
        return true;
    }
    other_fields(kind).is_none_or(|fields| fields.contains(&key))
}

/// The body fields of `body` that this program does not know for `kind`:
/// top-level keys, then keys of an observation's `basis` as `basis.KEY`.
pub fn unknown(kind: Kind, body: &Value) -> Vec<String> {
    let Some(object) = body.as_object() else {
        return Vec::new();
    };
    let mut unknown: Vec<String> = object
        .keys()
        .filter(|key| !knows(kind, key))
        .cloned()
        .collect();
    if kind == Kind::Observation
        && let Some(basis) = object.get("basis").and_then(Value::as_object)
    {
        unknown.extend(
            basis
                .keys()
                .filter(|key| !OBSERVATION_BASIS.contains(&key.as_str()))
                .map(|key| format!("basis.{key}")),
        );
    }
    unknown
}

/// The refusal for a new revision of `record` while its body holds
/// `fields` this program does not know. Nothing is written.
pub fn refusal(record: &Record, fields: &[String]) -> Failure {
    let id = record.header.id;
    let revision = record.header.revision.0;
    let one = fields.len() == 1;
    let names = fields
        .iter()
        .map(|field| format!("`{field}`"))
        .collect::<Vec<_>>()
        .join(", ");
    let (field, them, they) = if one {
        ("field", "it", "it means")
    } else {
        ("fields", "them", "they mean")
    };
    let program = crate::PROGRAM_NAME;
    let mut failure = Failure::new(
        ErrorCode::GateFailed,
        format!(
            "{REASON}: {id} revision {revision} has body {field} {names} that this program does \
             not know; a newer {program} wrote {them}. A new revision written here would drop \
             {them} or keep {them} without weighing what {they}, so nothing was changed. Change \
             {id} with the newer {program}, at least the version that wrote {them}; this program \
             still reads it."
        ),
    );
    failure.error.expected = Some(json!({
        "reason": REASON,
        "program_version": env!("CARGO_PKG_VERSION"),
    }));
    failure.error.actual = Some(json!({
        "record_ref": {"id": id, "revision": revision},
        "unknown_fields": fields,
    }));
    failure
}

/// The fields of the kinds without a reviewed basis
/// ([`crate::basis::basis_fields`] holds those).
fn other_fields(kind: Kind) -> Option<&'static [&'static str]> {
    let fields: &'static [&'static str] = match kind {
        Kind::Case => &[
            "adopted_method_packs",
            "allowed",
            "closure",
            "closure_outcome",
            "decision_relevance",
            "exclusions",
            "expectations",
            "lifecycle",
            "method_pins",
            "mode",
            "objective",
            "policy_pins",
            "scope",
            "status",
            "stop_condition",
            "title",
            "transition_reason",
        ],
        Kind::Question => &[
            "answer",
            "context",
            "disposition",
            "evidence_refs",
            "importance",
            "parent",
            "resolution_reason",
            "scope",
            "status",
            "text",
            "wording",
        ],
        Kind::Source => &[
            "access",
            "acquisition",
            "acquisition_key",
            "description_digest",
            "identity",
            "metadata",
            "producer",
            "publisher",
            "source_assessment",
            "status",
            "title",
            "verification_limits",
            "withdrawals",
        ],
        Kind::Artifact => &[
            "availability",
            "availability_change",
            "derivation",
            "digest",
            "external",
            "format",
            "integrity",
            "role",
            "sensitivity",
            "size_bytes",
            "source",
            "status",
            "transforms",
            "withdrawals",
        ],
        Kind::Observation => &[
            "basis",
            "claim_origin",
            "corrects",
            "evidence_kind",
            "extraction_method",
            "guardrail",
            "limitations",
            "measurement",
            "measurement_assessment",
            "observed_at",
            "quality",
            "revision_reason",
            "revises",
            "run_ref",
            "status",
            "title",
            "validity",
            "validity_default",
            "value",
            "variables_changed",
        ],
        Kind::Hypothesis => &[
            "alternative_to",
            "applicability",
            "assumption_refs",
            "evidence_refs",
            "lifecycle",
            "possible_falsifiers",
            "question_ref",
            "rationale",
            "reopened_from",
            "rival_refs",
            "statement",
            "status",
        ],
        Kind::Review => &[
            "assumption_refs",
            "audit",
            "audited_snapshot",
            "basis_digest",
            "caveats",
            "checks_considered",
            "context",
            "context_isolation",
            "evidence_refs",
            "gap_dispositions",
            "gaps",
            "kind",
            "limitations",
            "materials_examined",
            "memberships",
            "method",
            "no_gap_reason",
            "novel_gaps",
            "objection_refs",
            "read_set",
            "scope_examined",
            "shared_dependencies",
            "status",
            "subject_ref",
            "supersedes",
            "verdict",
        ],
        Kind::Annotation => &[
            "advice_feedback",
            "classification_change",
            "content",
            "coverage_plan",
            "evidence_refs",
            "evidentiary_status",
            "human_file",
            "lesson",
            "lesson_admission",
            "lesson_consultation",
            "role",
            "selector_attestation",
            "status",
            "subject_refs",
            "subjects",
            "text",
        ],
        Kind::Retrospective => &[
            "case_ref",
            "costs_or_constraints",
            "effective_steps",
            "invalid_or_misleading_steps",
            "lessons",
            "methods_attempted",
            "no_reusable_lesson_reason",
            "none_observed_reason",
            "read_set",
            "residual_unknowns",
            "snapshot",
            "status",
            "successor_ref",
            "superseded_reason",
        ],
        Kind::Inquiry => &[
            "controls",
            "desired_observations",
            "equivalence",
            "inquiry",
            "lifecycle",
            "limits",
            "method",
            "plan_digest",
            "predecessor_ref",
            "prior_exposure",
            "purpose",
            "question_ref",
            "rationale",
            "status",
            "warnings",
        ],
        Kind::Run => &[
            "artifact_refs",
            "capture",
            "capture_finalization",
            "chronology",
            "chronology_verification",
            "declared_at_sequence",
            "environment",
            "evidence_completeness",
            "evidence_kind",
            "evidence_validity",
            "execution_status",
            "external_ref",
            "finished_at",
            "intent",
            "manifest_digest",
            "measurement",
            "ordering_receipt",
            "plan_digest",
            "prior_exposure",
            "producer",
            "producer_run",
            "receipt_checks",
            "reconciliation_reason",
            "repetition",
            "result_assertion",
            "retrospective_plan_ref",
            "search_coverage",
            "started_at",
            "status",
            "tool",
            "variables_changed",
        ],
        _ => return None,
    };
    Some(fields)
}

#[cfg(test)]
mod tests {
    use super::*;

    #[test]
    fn the_fields_this_program_writes_are_known_and_others_are_not() {
        assert!(knows(Kind::Conclusion, "kept_open"));
        assert!(knows(Kind::Conclusion, "status"));
        assert!(knows(Kind::Observation, "basis"));
        assert!(knows(Kind::Hypothesis, "rival_refs"));
        assert!(!knows(Kind::Conclusion, "a_field_from_a_newer_program"));
        assert!(!knows(Kind::Observation, "a_field_from_a_newer_program"));
        // A kind never written as a record claims no vocabulary.
        assert!(knows(Kind::Transaction, "anything"));
    }

    #[test]
    fn an_unknown_key_in_an_observation_basis_is_named_with_its_path() {
        let body = json!({
            "value": "x",
            "basis": {"kind": "source", "selector": {}, "more_quotes": [], "later": 1},
            "newer": true,
        });
        assert_eq!(unknown(Kind::Observation, &body), ["newer", "basis.later"]);
        let known = json!({"basis": {"kind": "assertion", "assertion": "a", "context": null}});
        assert!(unknown(Kind::Observation, &known).is_empty());
        // Only an observation's basis is read below the top level.
        let conclusion = json!({"statement": "s", "support_refs": [{"later": 1}]});
        assert!(unknown(Kind::Conclusion, &conclusion).is_empty());
    }
}
