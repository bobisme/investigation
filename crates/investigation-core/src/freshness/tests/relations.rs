//! Rules version 11 (bn-327l, ADR 0030): what a conclusion confirms and rules
//! out (ADR 0029) are change-only edges. A confirmed hypothesis that changes
//! its claim or ends, a ruled-out rival that changes its claim or is live
//! again, and a later assessment against either relation make the conclusion
//! `needs_review`. Disposing the ruled-out rival, the expected follow-up,
//! does not.

use super::*;

struct Relations {
    conclusion: RevisionRef,
    explanation: RevisionRef,
    rival: RevisionRef,
}

fn rival(case: &mut Case, f: &Fixture) -> RevisionRef {
    case.one(
        "hypothesis.create",
        json!({
            "question_ref":f.question,"statement":"The self-hosted queue meets the limit.",
            "applicability":"Projected load","assumption_refs":[],
            "possible_falsifiers":["p99 above 25 ms"],"rival_refs":[]
        }),
    )
}

/// A conclusion that confirms the fixture hypothesis and rules out `rival`.
fn conclude(case: &mut Case, f: &Fixture, rival: RevisionRef) -> Relations {
    let explanation = case.current(f.hypothesis);
    let conclusion = case.one(
        "conclusion.create",
        json!({
            "statement":"The managed queue carries the jobs.","scope":"The recorded benchmark.",
            "significance":"Settles the queue choice.","support_refs":[f.observation],
            "contradiction_refs":[],"caveats":["One benchmark."],
            "confirmed_refs":[explanation],"ruled_out_refs":[rival]
        }),
    );
    let result = case.freshness(conclusion);
    assert_eq!(result.freshness, Freshness::Current, "{result:#?}");
    Relations {
        conclusion,
        explanation,
        rival,
    }
}

fn setup() -> (Case, Fixture, Relations) {
    let mut case = Case::new();
    let f = case.fixture();
    let rival = rival(&mut case, &f);
    let relations = conclude(&mut case, &f, rival);
    (case, f, relations)
}

/// A disposition on the fixture observation.
fn dispose(case: &mut Case, f: &Fixture, hypothesis: RevisionRef, lifecycle: &str) -> RevisionRef {
    let current = case.current(hypothesis);
    let evidence = case.current(f.observation);
    case.one(
        "hypothesis.disposition",
        json!({
            "hypothesis_ref":current,"lifecycle":lifecycle,
            "rationale":"Judged on the benchmark.","evidence_refs":[evidence]
        }),
    )
}

fn assess(case: &mut Case, f: &Fixture, subject: RevisionRef, relation: &str) -> RevisionRef {
    let subject = case.current(subject);
    case.one(
        "assessment.add",
        json!({
            "subject_ref":subject,"evidence_refs":[f.observation],"relation":relation,
            "rival_expectations":[],"rationale":"Read against the benchmark."
        }),
    )
}

/// The conclusion's reasons through `field`.
fn through<'a>(case: &'a Case, r: &Relations, field: &str) -> Vec<&'a FreshnessReason> {
    case.freshness(r.conclusion)
        .reasons
        .iter()
        .filter(|reason| reason.path.first().is_some_and(|step| step.field == field))
        .collect()
}

fn current(case: &Case, r: &Relations) {
    let result = case.freshness(r.conclusion);
    assert_eq!(result.freshness, Freshness::Current, "{result:#?}");
}

#[test]
fn disposing_the_ruled_out_rival_is_the_expected_follow_up() {
    for lifecycle in ["rejected_within_scope", "retired"] {
        let (mut case, f, r) = setup();
        dispose(&mut case, &f, r.rival, lifecycle);
        current(&case, &r);
    }
    // Confirming the explanation's own lifecycle is not a change either.
    let (mut case, f, r) = setup();
    dispose(&mut case, &f, r.explanation, "active");
    current(&case, &r);
}

#[test]
fn an_ended_or_amended_explanation_stales_the_conclusion() {
    for (lifecycle, trigger) in [
        ("rejected_within_scope", Trigger::Rejected),
        ("retired", Trigger::Retired),
    ] {
        let (mut case, f, r) = setup();
        let ended = dispose(&mut case, &f, r.explanation, lifecycle);
        let reasons = through(&case, &r, "confirmed_refs");
        assert_eq!(reasons.len(), 1, "{reasons:#?}");
        assert_eq!(reasons[0].trigger, trigger);
        assert_eq!(reasons[0].cause, ended);
    }
    let (mut case, _, r) = setup();
    let mut body = case.state.revision(r.explanation).unwrap().body.clone();
    body["statement"] = json!("The managed queue meets the limit at twice the load.");
    let amended = case.image(Kind::Hypothesis, body, Some(r.explanation));
    let reasons = through(&case, &r, "confirmed_refs");
    assert_eq!(reasons[0].trigger, Trigger::MaterialRevision);
    assert_eq!(reasons[0].cause, amended);
}

#[test]
fn an_amended_or_reopened_rival_stales_the_conclusion() {
    let (mut case, _, r) = setup();
    let mut body = case.state.revision(r.rival).unwrap().body.clone();
    body["statement"] = json!("The self-hosted queue meets the limit with two workers.");
    let amended = case.image(Kind::Hypothesis, body, Some(r.rival));
    let reasons = through(&case, &r, "ruled_out_refs");
    assert_eq!(reasons[0].trigger, Trigger::MaterialRevision);
    assert_eq!(reasons[0].cause, amended);

    // A rival ruled out after it was rejected, then live again (bn-2bwy will
    // add the command; the rule holds for any live lifecycle).
    let mut case = Case::new();
    let f = case.fixture();
    let rival = rival(&mut case, &f);
    let rejected = dispose(&mut case, &f, rival, "rejected_within_scope");
    let r = conclude(&mut case, &f, rejected);
    let mut body = case.state.revision(rejected).unwrap().body.clone();
    body["lifecycle"] = json!("active");
    let reopened = case.image(Kind::Hypothesis, body, Some(rejected));
    let reasons = through(&case, &r, "ruled_out_refs");
    assert_eq!(reasons.len(), 1, "{reasons:#?}");
    assert_eq!(reasons[0].trigger, Trigger::RivalReopened);
    assert_eq!(reasons[0].cause, reopened);
}

#[test]
fn a_later_assessment_against_a_relation_stales_the_conclusion() {
    // Judgments recorded before the conclusion were before its author.
    let mut case = Case::new();
    let f = case.fixture();
    let rival = rival(&mut case, &f);
    assess(&mut case, &f, rival, "supports");
    let r = conclude(&mut case, &f, rival);
    current(&case, &r);

    // A later one is new evidence against its account.
    for (subject, relation, field) in [
        (r.rival, "supports", "ruled_out_refs"),
        (r.explanation, "contradicts", "confirmed_refs"),
    ] {
        let assessment = assess(&mut case, &f, subject, relation);
        let reasons = through(&case, &r, field);
        assert!(
            reasons
                .iter()
                .any(|reason| reason.trigger == Trigger::ContraryAssessment
                    && reason.cause == assessment),
            "{reasons:#?}"
        );
        // Retracting it takes the reason away.
        case.one(
            "assessment.retract",
            json!({"assessment_ref":assessment,"rationale":"Read the wrong run."}),
        );
        current(&case, &r);
    }
    // Agreeing judgments are no concern.
    assess(&mut case, &f, r.explanation, "supports");
    assess(&mut case, &f, r.rival, "contradicts");
    current(&case, &r);
}

#[test]
fn the_conclusion_does_not_inherit_its_hypotheses_bases() {
    let (mut case, f, r) = setup();
    // The rival is rejected on the observation, which is then corrected:
    // the rival needs review, and so does the conclusion that rests on the
    // observation, but nothing reaches it through the relations.
    let current_rival = case.current(r.rival);
    case.one(
        "hypothesis.disposition",
        json!({
            "hypothesis_ref":current_rival,"lifecycle":"rejected_within_scope",
            "rationale":"The benchmark rules it out.","evidence_refs":[f.observation]
        }),
    );
    let observation = case.current(f.observation);
    let mut body = case.state.revision(observation).unwrap().body.clone();
    body["value"]["value"] = json!("24");
    case.image(Kind::Observation, body, Some(observation));
    assert_eq!(
        case.freshness(r.rival).freshness,
        Freshness::NeedsReview,
        "{:#?}",
        case.freshness(r.rival)
    );
    assert!(through(&case, &r, "ruled_out_refs").is_empty());
    assert!(through(&case, &r, "confirmed_refs").is_empty());
    assert!(!through(&case, &r, "support_refs").is_empty());
}
