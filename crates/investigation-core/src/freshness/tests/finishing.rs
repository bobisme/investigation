//! Rules version 9 (bn-2lrc): a finishing step does not stale the records it
//! finishes. Answering a question, recording the retrospective, settling an
//! objection and validating on a later review each complete work that other
//! records describe; none of them is a change to those records. Each test
//! also keeps a genuine change visible.

use super::*;

/// The fixture conclusion's create payload, with another statement.
fn amended(statement: &str, observation: RevisionRef) -> Value {
    json!({
        "statement":statement,
        "scope":"The recorded benchmark.","significance":"Informs the queue choice.",
        "support_refs":[observation],"contradiction_refs":[],"caveats":["One benchmark."]
    })
}

/// A second review round: amend the conclusion, request review, review it
/// and validate it on the new review. Returns the validated conclusion and
/// the new review.
fn second_round(case: &mut Case, f: &Fixture, statement: &str) -> (RevisionRef, RevisionRef) {
    let current = case.current(f.conclusion);
    let candidate = case.one(
        "conclusion.amend",
        json!({
            "conclusion_ref":current,"replacement":amended(statement, f.observation),
            "reason":"The reviewer asked for a narrower statement."
        }),
    );
    let mut reads =
        required_read_set(&case.state, case.state.revision(candidate).unwrap()).unwrap();
    reads.push(candidate);
    let ready = case
        .run(
            vec![op(
                "conclusion.request_review",
                json!({"conclusion_ref":candidate}),
            )],
            &reads,
        )
        .records[0]
        .reference();
    let review = case.validate(ready);
    let mut reads = required_read_set(&case.state, case.state.revision(ready).unwrap()).unwrap();
    reads.extend([ready, review]);
    let validated = case
        .run(
            vec![op(
                "conclusion.validate",
                json!({"conclusion_ref":ready,"review_ref":review}),
            )],
            &reads,
        )
        .records[0]
        .reference();
    (validated, review)
}

fn current(case: &Case, reference: RevisionRef) {
    let result = case.freshness(reference);
    assert_eq!(result.freshness, Freshness::Current, "{result:#?}");
}

fn changed_observation(case: &mut Case, f: &Fixture, value: &str) -> RevisionRef {
    let observation = case.current(f.observation);
    let mut body = case.state.revision(observation).unwrap().body.clone();
    body["value"]["value"] = json!(value);
    case.image(Kind::Observation, body, Some(observation))
}

#[test]
fn answering_a_question_is_not_a_change_to_what_addresses_it() {
    let mut case = Case::new();
    let f = case.fixture();
    // Answered with evidence that rests on none of the records that address
    // the question: before rules version 9 the hypothesis and the criteria
    // read `needs_review` here.
    let resolved = case.one(
        "question.resolve",
        json!({
            "question_ref":f.question,"disposition":"answered",
            "answer":"The managed queue met the limit.","reason":"The benchmark settles it.",
            "evidence_refs":[f.observation]
        }),
    );
    for reference in [f.hypothesis, f.option, f.criterion, f.other_criterion] {
        current(&case, reference);
    }
    // A review reads the question with its answer: the version 7 rule still
    // applies to it, and the decision inherits through its review.
    let review = case.freshness(f.decision_review);
    assert!(
        review
            .reasons
            .iter()
            .any(|reason| reason.cause == resolved && reason.path[0].field == "read_set"),
        "{review:#?}"
    );
    assert_eq!(
        only_reason(case.freshness(f.decision)).path[0].field,
        "review_ref"
    );

    // A changed framing is still a change to everything that addresses it.
    let mut body = case.state.revision(resolved).unwrap().body.clone();
    body["wording"] = json!("Which queue should carry the batch jobs?");
    let reframed = case.image(Kind::Question, body, Some(resolved));
    for reference in [f.hypothesis, f.option, f.criterion] {
        let reason = only_reason(case.freshness(reference));
        assert_eq!(reason.trigger, Trigger::MaterialRevision);
        assert_eq!(reason.cause, reframed);
        assert_eq!(reason.path[0].field, "question_ref");
    }
}

#[test]
fn a_retrospective_acknowledges_what_it_was_written_after() {
    let mut case = Case::new();
    let f = case.fixture();
    // The observation is corrected before the account: the assessment that
    // read it needs review, and the account says so.
    let corrected = changed_observation(&mut case, &f, "24");
    let assessment = only_reason(case.freshness(f.assessment));
    assert_eq!(assessment.cause, corrected);
    let case_ref = case.current(RevisionRef {
        id: case.case,
        revision: 1,
    });
    let account = case.image(
        Kind::Retrospective,
        json!({
            "case_ref":case_ref,"read_set":[f.assessment, f.hypothesis],"status":"recorded",
            "effective_steps":[],"invalid_or_misleading_steps":[],"lessons":[]
        }),
        None,
    );
    current(&case, account);
    assert_eq!(
        case.freshness(f.assessment).freshness,
        Freshness::NeedsReview,
        "the assessment itself still needs review"
    );
    // A change after the account is new to it.
    let again = changed_observation(&mut case, &f, "26");
    let result = case.freshness(account);
    assert_eq!(result.freshness, Freshness::NeedsReview, "{result:#?}");
    assert!(
        result.reasons.iter().all(|reason| reason.cause == again),
        "{result:#?}"
    );
    assert_eq!(result.reasons[0].path[0].field, "read_set");
}

#[test]
fn a_settled_objection_is_not_staled_by_its_subject() {
    let mut case = Case::new();
    let f = case.fixture();
    let raise = |case: &mut Case, statement: &str| {
        let subject = case.current(f.conclusion);
        case.one(
            "objection.raise",
            json!({
                "subject_ref":subject,"statement":statement,"scope":"The conclusion.",
                "would_settle":"A second reading of the record.","severity":"material","evidence_refs":{"state":"unknown"}
            }),
        )
    };
    let settled = raise(&mut case, "One benchmark is thin.");
    let settled = case.one(
        "objection.resolve",
        json!({
            "objection_ref":settled,"reason":"The statement is limited to the benchmark.",
            "evidence_refs":[f.observation]
        }),
    );
    let open = raise(&mut case, "The scope omits the warm-up.");
    let subject = case.current(f.conclusion);
    let amended = case.one(
        "conclusion.amend",
        json!({
            "conclusion_ref":subject,
            "replacement":amended("The managed queue met the limit after warm-up.", f.observation),
            "reason":"The objection names the warm-up."
        }),
    );
    current(&case, settled);
    // An open objection still sees its subject change.
    let reason = only_reason(case.freshness(open));
    assert_eq!(reason.trigger, Trigger::MaterialRevision);
    assert_eq!(reason.cause, amended);
    assert_eq!(reason.path[0].field, "subject_ref");
    // The evidence a resolution rests on is still tracked (rules version 6).
    let corrected = changed_observation(&mut case, &f, "24");
    let result = case.freshness(settled);
    assert!(
        result.reasons.iter().any(|reason| reason.cause == corrected
            && reason.path[0].field == "resolution_evidence_refs"),
        "{result:#?}"
    );
}

#[test]
fn a_review_of_an_earlier_round_leaves_the_overview() {
    let mut case = Case::new();
    let f = case.fixture();
    let before = case.index.overview();
    let (validated, review) = second_round(
        &mut case,
        &f,
        "The managed queue met the latency limit in the recorded benchmark.",
    );
    // The first review judged an earlier revision: it still says so ...
    let old = case.freshness(f.conclusion_review);
    assert_eq!(old.freshness, Freshness::NeedsReview, "{old:#?}");
    // ... but the conclusion now rests on the second review, so the first is
    // history and the case overview does not count it.
    current(&case, validated);
    current(&case, review);
    // Only the fixture's note, which summarised the earlier statement,
    // needs review: the amendment changed what it describes.
    let overview = case.index.overview();
    assert_eq!(
        overview.affected,
        vec![case.current(f.note)],
        "{overview:#?}"
    );
    // The new review replaces the old one in the count; the note moved to
    // needs_review.
    assert_eq!(overview.current, before.current - 1, "{overview:#?}");

    // Genuine staleness: correcting the supporting observation after the
    // second validation reaches the conclusion and the overview.
    let corrected = changed_observation(&mut case, &f, "24");
    let result = case.freshness(validated);
    assert_eq!(result.freshness, Freshness::NeedsReview, "{result:#?}");
    assert!(
        result
            .reasons
            .iter()
            .any(|reason| reason.cause == corrected)
    );
    let overview = case.index.overview();
    assert_eq!(overview.freshness, Freshness::NeedsReview);
    assert!(
        overview
            .affected
            .iter()
            .any(|reference| reference.id == f.conclusion.id)
    );
}

/// A synopsis of the conclusion, bound to its current revision.
fn synopsis(case: &mut Case, f: &Fixture) -> RevisionRef {
    let subject = case.current(f.conclusion);
    case.one(
        "annotation.add",
        json!({
            "subject_refs":[subject],"role":"synopsis",
            "content":{"kind":"text","text":"The managed queue met the limit."}
        }),
    )
}

fn open_objection(case: &mut Case, f: &Fixture) -> RevisionRef {
    let subject = case.current(f.conclusion);
    case.one(
        "objection.raise",
        json!({
            "subject_ref":subject,"statement":"One benchmark is thin.","scope":"The conclusion.",
            "severity":"critical","evidence_refs":{"state":"unknown"}
        }),
    )
}

#[test]
fn a_synopsis_written_after_an_objection_is_current() {
    let mut case = Case::new();
    let f = case.fixture();
    let objection = open_objection(&mut case, &f);
    let written = synopsis(&mut case, &f);
    // The subject stays disputed; the synopsis was written knowing it.
    assert_eq!(case.freshness(f.conclusion).freshness, Freshness::Disputed);
    let result = case.freshness(written);
    assert_eq!(result.freshness, Freshness::Current, "{result:#?}");
    assert!(
        result
            .acknowledged
            .iter()
            .any(|reason| reason.cause == objection),
        "{result:#?}"
    );
    // A change after the synopsis is new to it.
    let corrected = changed_observation(&mut case, &f, "24");
    let result = case.freshness(written);
    assert_eq!(result.freshness, Freshness::NeedsReview, "{result:#?}");
    assert!(
        result
            .reasons
            .iter()
            .all(|reason| reason.cause == corrected),
        "{result:#?}"
    );
}

#[test]
fn a_synopsis_written_before_an_objection_needs_review_not_disputed() {
    let mut case = Case::new();
    let f = case.fixture();
    let written = synopsis(&mut case, &f);
    current(&case, written);
    let objection = open_objection(&mut case, &f);
    assert_eq!(case.freshness(f.conclusion).freshness, Freshness::Disputed);
    let result = case.freshness(written);
    assert_eq!(result.freshness, Freshness::NeedsReview, "{result:#?}");
    assert!(
        result
            .reasons
            .iter()
            .any(|reason| reason.cause == objection),
        "{result:#?}"
    );
}

#[test]
fn a_note_annotation_still_inherits_what_it_was_written_after() {
    let mut case = Case::new();
    let f = case.fixture();
    open_objection(&mut case, &f);
    let subject = case.current(f.conclusion);
    let note = case.one(
        "annotation.add",
        json!({"subject_refs":[subject],"content":{"kind":"text","text":"Context."}}),
    );
    assert_eq!(case.freshness(note).freshness, Freshness::Disputed);
}
