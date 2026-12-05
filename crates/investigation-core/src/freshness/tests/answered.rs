//! Rules version 10 (bn-2zzv, ADR 0030): a supporting review that answers an
//! objection resolves it in the same operation, and that resolution is not a
//! change the review missed. A resolution on another review, a withdrawal and
//! a later objection still reach the review.

use super::*;
use crate::review_ops::validation_review_current;

fn raise(case: &mut Case, f: &Fixture, statement: &str) -> RevisionRef {
    let subject = case.current(f.conclusion);
    case.one(
        "objection.raise",
        json!({
            "subject_ref":subject,"statement":statement,"scope":"The conclusion.",
            "would_settle":"A second reading of the record.","severity":"material","evidence_refs":{"state":"unknown"}
        }),
    )
}

/// A validation review of the fixture conclusion that cites `answers`, with
/// `resolution` when it resolves them.
fn review(
    case: &mut Case,
    f: &Fixture,
    verdict: &str,
    answers: &[RevisionRef],
    resolution: Option<&str>,
) -> Result<AcceptedTransaction, Failure> {
    let subject = case.current(f.conclusion);
    let record = case.state.revision(subject).unwrap();
    let basis = basis_digest(record).unwrap();
    let mut reads = required_read_set(&case.state, record).unwrap();
    reads.extend(answers.iter().copied());
    let mut payload = json!({
        "kind":"validation","subject_ref":subject,"basis_digest":basis,"read_set":reads,
        "method":"Re-read the benchmark against the objection.","materials_examined":[f.observation],
        "shared_dependencies":[],"objection_refs":answers,"verdict":verdict,"caveats":["One fixture."],
        "context_isolation":"fresh_context_unblinded","context":{
            "saw_original_conclusion":{"state":"known","value":true},
            "gathered_new_evidence":{"state":"known","value":false},
            "method_or_source_changes":[],"activity":"Read the recorded basis.",
            "dependencies":"shared","dependence_basis":"Same recorded data."}
    });
    if let Some(resolution) = resolution {
        payload["objection_resolution"] = json!(resolution);
    }
    let accepted = apply(
        &mut case.state,
        Some(case.case),
        vec![op("review.submit", payload)],
        &[],
    )?;
    case.settle();
    Ok(accepted)
}

/// The review is current to the index and to the promotion gate.
fn usable(case: &Case, f: &Fixture, review: RevisionRef) {
    let result = case.freshness(review);
    assert_eq!(result.freshness, Freshness::Current, "{result:#?}");
    let body = serde_json::from_value(case.state.current(review.id).unwrap().body.clone()).unwrap();
    let subject = case.state.current(f.conclusion.id).unwrap();
    validation_review_current(&case.state, subject, review.id, &body).unwrap();
}

/// The review reads `needs_review` for a changed open-objection set, and the
/// promotion gate refuses it.
fn changed_set(case: &Case, f: &Fixture, review: RevisionRef) {
    let result = case.freshness(review);
    assert!(
        result.reasons.iter().any(|reason| reason.trigger
            == Trigger::MembershipChanged {
                rule: MembershipRule::OpenObjections
            }),
        "{result:#?}"
    );
    let body = serde_json::from_value(case.state.current(review.id).unwrap().body.clone()).unwrap();
    let subject = case.state.current(f.conclusion.id).unwrap();
    validation_review_current(&case.state, subject, review.id, &body).unwrap_err();
}

#[test]
fn a_supporting_review_resolves_what_it_answers_and_stays_current() {
    let mut case = Case::new();
    let f = case.fixture();
    let objection = raise(&mut case, &f, "One benchmark is thin.");
    let accepted = review(
        &mut case,
        &f,
        "supports",
        &[objection],
        Some("The statement is limited to the benchmark."),
    )
    .unwrap();
    // One operation: the review, then the objection's resolution.
    let review = accepted.records[0].reference();
    let resolved = &accepted.records[1];
    assert_eq!(resolved.header.id, objection.id);
    assert_eq!(resolved.body["status"], "resolved");
    assert_eq!(
        resolved.body["resolution_reason"],
        "The statement is limited to the benchmark."
    );
    assert_eq!(resolved.body["resolution_review_ref"], json!(review));
    assert_eq!(
        resolved.body["resolution_evidence_refs"],
        json!([f.observation])
    );
    usable(&case, &f, review);
    let objection = case.freshness(objection);
    assert_eq!(objection.freshness, Freshness::Current, "{objection:#?}");

    // Genuine: an objection raised after the review disputes it.
    let later = raise(&mut case, &f, "The warm-up is excluded.");
    let result = case.freshness(review);
    assert_eq!(result.freshness, Freshness::Disputed, "{result:#?}");
    assert!(
        result.reasons.iter().any(
            |reason| reason.trigger == Trigger::ObjectionRaisedAfterReview && reason.cause == later
        ),
        "{result:#?}"
    );
}

#[test]
fn a_resolution_naming_the_review_that_answered_it_keeps_that_review_current() {
    let mut case = Case::new();
    let f = case.fixture();
    let objection = raise(&mut case, &f, "One benchmark is thin.");
    // The review cites the objection without resolving it ...
    let review = review(&mut case, &f, "supports", &[objection], None)
        .unwrap()
        .records[0]
        .reference();
    assert_eq!(
        case.state.current(objection.id).unwrap().body["status"],
        "open"
    );
    // ... and a later resolution names it, with no evidence of its own.
    case.one(
        "objection.resolve",
        json!({
            "objection_ref":objection,"reason":"The review answered it.",
            "evidence_refs":[],"review_ref":review
        }),
    );
    usable(&case, &f, review);
}

#[test]
fn a_resolution_on_another_review_still_stales_the_first() {
    let mut case = Case::new();
    let f = case.fixture();
    let objection = raise(&mut case, &f, "One benchmark is thin.");
    let first = review(&mut case, &f, "supports", &[objection], None)
        .unwrap()
        .records[0]
        .reference();
    let second = review(
        &mut case,
        &f,
        "supports",
        &[objection],
        Some("Answered on a second reading."),
    )
    .unwrap()
    .records[0]
        .reference();
    usable(&case, &f, second);
    changed_set(&case, &f, first);
    // A later objection disputes the first review, and its changed set still
    // shows beside the dispute (rules version 10).
    raise(&mut case, &f, "The warm-up is excluded.");
    assert_eq!(case.freshness(first).freshness, Freshness::Disputed);
    changed_set(&case, &f, first);
}

#[test]
fn a_withdrawal_still_stales_the_review_that_answered() {
    let mut case = Case::new();
    let f = case.fixture();
    let objection = raise(&mut case, &f, "One benchmark is thin.");
    let review = review(&mut case, &f, "supports", &[objection], None)
        .unwrap()
        .records[0]
        .reference();
    case.one(
        "objection.withdraw",
        json!({
            "objection_ref":objection,"reason":"It concerned an earlier statement.",
            "evidence_refs":[]
        }),
    );
    changed_set(&case, &f, review);
}

#[test]
fn only_a_supporting_review_that_cites_objections_resolves_them() {
    let mut case = Case::new();
    let f = case.fixture();
    let objection = raise(&mut case, &f, "One benchmark is thin.");
    for (verdict, answers) in [
        ("objects", vec![objection]),
        ("inconclusive", vec![objection]),
        ("supports", vec![]),
    ] {
        let refused = review(&mut case, &f, verdict, &answers, Some("Answered.")).unwrap_err();
        assert_eq!(refused.error.code, ErrorCode::InvalidInput, "{refused:?}");
        assert_eq!(
            refused.error.path.as_deref(),
            Some("/operations/0/payload/objection_resolution"),
            "{refused:?}"
        );
    }
    assert_eq!(
        case.state.current(objection.id).unwrap().body["status"],
        "open"
    );
    // A resolution with neither evidence nor a review is still refused.
    let refused = apply(
        &mut case.state,
        Some(case.case),
        vec![op(
            "objection.resolve",
            json!({"objection_ref":objection,"reason":"Fine.","evidence_refs":[]}),
        )],
        &[],
    )
    .unwrap_err();
    assert_eq!(refused.error.code, ErrorCode::GateFailed, "{refused:?}");
}
