//! One fixture per finishing rule, fired and not fired, on record images
//! stored directly: the rules read recorded fields only, so the images carry
//! just the fields they read. The full path through real writes, with the
//! commands each step prints, is the pool case of the CLI test
//! `finishing_steps.rs`.

use serde_json::{Value, json};

use super::*;
use crate::{
    catalog::standard_catalog,
    command::Command,
    gap_rules::{FINISHING_RULES, enumerate_gaps},
    header::SystemClock,
    identity::SystemIdSource,
    next_rank::rank_next,
    state::{Acceptance, AcceptedTransaction, validate_and_apply},
    wire::{RecordChange, Snapshot},
};

fn id(prefix: &str, n: u64) -> Id {
    format!("{prefix}-{n:012x}").parse().unwrap()
}

fn reference(record: Id, revision: u64) -> Value {
    json!({"id": record, "revision": revision})
}

/// A case built from record images, one transaction each.
struct Fixture {
    state: State,
    case: Id,
}

impl Fixture {
    fn new() -> Self {
        let command: Command = serde_json::from_value(json!({
            "schema_version": "inv.command.v1", "command_id": "finishing-1",
            "case_id": null, "actor": "agent:test", "preconditions": [],
            "operations": [{"op": "case.create",
                "payload": {"title": "What held the connection?", "mode": "explore"}}],
        }))
        .unwrap();
        let state = State::default();
        let accepted = validate_and_apply(
            &state,
            &command,
            &standard_catalog(),
            Acceptance {
                sequence: 1,
                clock: &mut SystemClock,
                ids: &mut SystemIdSource,
            },
        )
        .unwrap();
        let mut fixture = Self {
            state,
            case: accepted.case_id,
        };
        fixture.state.apply(&accepted).unwrap();
        fixture
            .state
            .note_verified_snapshot(fixture.snapshot())
            .unwrap();
        fixture
    }

    /// Store `body` as the next revision of `record` (the first when new).
    fn put(&mut self, record: Id, body: Value) {
        let sequence = self.state.sequence() + 1;
        let (mut header, change) = match self.state.current(record) {
            Some(current) => {
                let mut header = current.header.clone();
                header.history.push(header.revision);
                header.revision.0 += 1;
                (header, false)
            }
            None => {
                let mut header = self.state.current(self.case).unwrap().header.clone();
                header.id = record;
                header.revision.0 = 1;
                header.history.clear();
                (header, true)
            }
        };
        header.acceptance_sequence = sequence;
        let record = Record { header, body };
        let reference = record.reference();
        let change_record = RecordChange {
            client_ref: None,
            id: reference.id,
            revision: reference.revision,
        };
        let (created, updated) = if change {
            (vec![change_record], vec![])
        } else {
            (vec![], vec![change_record])
        };
        self.state
            .apply(&AcceptedTransaction {
                case_id: self.case,
                sequence,
                records: vec![record],
                created,
                updated,
                warnings: vec![],
            })
            .unwrap();
        self.state.note_verified_snapshot(self.snapshot()).unwrap();
    }

    fn snapshot(&self) -> Snapshot {
        Snapshot {
            sequence: self.state.sequence(),
            head_hash: format!("sha256:{:064x}", self.state.sequence())
                .parse()
                .unwrap(),
        }
    }

    fn gaps(&self) -> Vec<Gap> {
        enumerate_gaps(&self.state, &self.snapshot(), self.case)
            .unwrap()
            .gaps
    }

    fn steps(&self) -> FinishingSteps {
        finishing_steps(&self.state, self.case, &self.gaps())
    }

    /// The finishing gaps, as (rule, subject IDs).
    fn finishing(&self) -> Vec<(String, Vec<Id>)> {
        self.gaps()
            .into_iter()
            .filter(|gap| FINISHING_RULES.contains(&gap.rule_id.as_str()))
            .map(|gap| (gap.rule_id, gap.subject_refs.iter().map(|r| r.id).collect()))
            .collect()
    }

    fn rules(&self) -> Vec<String> {
        self.finishing().into_iter().map(|(rule, _)| rule).collect()
    }

    fn question(&mut self, n: u64) -> Id {
        let question = id("q", n);
        self.put(
            question,
            json!({"wording": "What held the connection?", "importance": "normal", "disposition": "open"}),
        );
        question
    }

    fn observation(&mut self, n: u64) -> Id {
        let observation = id("obs", n);
        self.put(
            observation,
            json!({"title": "A log line", "validity": "valid"}),
        );
        observation
    }

    fn hypothesis(&mut self, n: u64, question: Id) -> Id {
        let hypothesis = id("hyp", n);
        self.put(
            hypothesis,
            json!({"statement": format!("Explanation {n}"), "lifecycle": "proposed",
                "question_ref": reference(question, 1),
                "possible_falsifiers": ["A free connection during the wait"]}),
        );
        hypothesis
    }

    fn assess(&mut self, n: u64, hypothesis: Id, relation: &str, evidence: Id) -> Id {
        let assessment = id("assess", n);
        self.put(
            assessment,
            json!({"subject_ref": reference(hypothesis, 1), "relation": relation,
                "status": "current", "evidence_refs": [reference(evidence, 1)],
                "rationale": "The log says so"}),
        );
        assessment
    }

    fn conclude(&mut self, n: u64, support: Id, extra: Value) -> Id {
        let conclusion = id("concl", n);
        let mut body = json!({"statement": "The callback wait held the connection",
            "status": "candidate", "support_refs": [reference(support, 1)],
            "caveats": ["One log"], "scope": "This log"});
        for (key, value) in extra.as_object().unwrap() {
            body[key] = value.clone();
        }
        self.put(conclusion, body);
        conclusion
    }

    fn set(&mut self, record: Id, key: &str, value: Value) {
        let mut body = self.state.current(record).unwrap().body.clone();
        body[key] = value;
        self.put(record, body);
    }
}

/// The pool case: one question, two hypotheses with an assessment each (h1
/// supported, h2 contradicted), and the conclusion `extra` describes.
fn pool(extra: Value) -> (Fixture, [Id; 5]) {
    let mut fixture = Fixture::new();
    let question = fixture.question(2);
    let observation = fixture.observation(3);
    let h1 = fixture.hypothesis(4, question);
    let h2 = fixture.hypothesis(5, question);
    fixture.assess(6, h1, "supports", observation);
    fixture.assess(7, h2, "contradicts", observation);
    let conclusion = fixture.conclude(8, observation, extra);
    (fixture, [question, observation, h1, h2, conclusion])
}

#[test]
fn an_exploring_case_with_no_answer_has_no_finishing_step() {
    let mut fixture = Fixture::new();
    let question = fixture.question(2);
    let observation = fixture.observation(3);
    let h2 = fixture.hypothesis(5, question);
    fixture.assess(7, h2, "contradicts", observation);
    assert!(fixture.rules().is_empty(), "{:?}", fixture.rules());
    let steps = fixture.steps();
    assert_eq!(steps.status, FinishingStatus::NoAnswer);
    assert!(steps.steps.is_empty());
    let inventory = enumerate_gaps(&fixture.state, &fixture.snapshot(), fixture.case).unwrap();
    assert_eq!(rank_next(&fixture.state, &inventory, 3).finishing, None);
}

#[test]
fn a_conclusion_that_leaves_a_rival_open_names_it_and_waits_to_be_reviewed() {
    let (fixture, [question, _, h1, h2, conclusion]) =
        pool(json!({"confirmed_refs": [reference(id("hyp", 4), 1)]}));
    assert_eq!(
        fixture.finishing(),
        [(RIVALS.to_owned(), vec![h2, conclusion])],
        "the review, the question and the close wait"
    );
    let steps = fixture.steps();
    assert_eq!(steps.status, FinishingStatus::Draft);
    let kinds: Vec<_> = steps
        .steps
        .iter()
        .map(|step| (step.step, step.ready))
        .collect();
    assert_eq!(
        kinds,
        [
            (FinishingStepKind::AlternativeOpen, true),
            (FinishingStepKind::AnswerNotReviewed, false),
            (FinishingStepKind::QuestionOpen, false),
            // The answer makes the case material once it is validated, so the
            // retrospective is listed from the start (ADR 0032 item 10).
            (FinishingStepKind::RetrospectiveMissing, false),
            (FinishingStepKind::CaseNotClosed, false),
        ]
    );
    let rivals = &steps.steps[0];
    assert_eq!(
        rivals.commands[0].args,
        [
            "conclusion",
            "amend",
            &conclusion.to_string(),
            "--confirms",
            &h1.to_string(),
            "--rules-out",
            &h2.to_string(),
            "--reason",
            "TEXT"
        ]
    );
    assert_eq!(rivals.commands[0].fill, ["TEXT"]);
    assert_eq!(
        rivals.gap_id.as_deref(),
        Some(format!("gap:{RIVALS}:{h2}+{conclusion}").as_str())
    );
    assert_eq!(
        steps.steps[1].waits_for,
        Some(FinishingStepKind::AlternativeOpen)
    );
    assert_eq!(
        steps.steps[2].waits_for,
        Some(FinishingStepKind::AnswerNotReviewed)
    );
    assert_eq!(steps.steps[2].subject_refs[0].id, question);
    assert_eq!(
        steps.steps[3].waits_for,
        Some(FinishingStepKind::QuestionOpen)
    );
    assert_eq!(steps.next_step().unwrap().position, 1);
}

#[test]
fn without_a_confirmed_explanation_the_only_question_names_the_rivals() {
    // The pool recipe of bn-3n92, written before --confirms existed.
    let (fixture, [_, _, h1, h2, conclusion]) = pool(json!({}));
    let steps = fixture.steps();
    let rivals = steps
        .steps
        .iter()
        .find(|step| step.rule_id == RIVALS)
        .unwrap();
    assert_eq!(
        rivals.commands[0].args[3..7],
        [
            "--confirms",
            &h1.to_string(),
            "--rules-out",
            &h2.to_string()
        ]
    );
    // Nothing would change it, either: no confirmed falsifier.
    assert!(fixture.rules().contains(&NOTHING_WOULD_CHANGE.to_owned()));
    assert!(
        fixture
            .finishing()
            .contains(&(NOTHING_WOULD_CHANGE.to_owned(), vec![conclusion]))
    );
}

#[test]
fn a_ruled_out_rival_still_proposed_is_disposed_with_its_evidence() {
    let (mut fixture, [_, observation, h1, h2, conclusion]) = pool(json!({
        "confirmed_refs": [reference(id("hyp", 4), 1)],
        "ruled_out_refs": [reference(id("hyp", 5), 1)],
    }));
    assert_eq!(fixture.finishing(), [(CONTRADICTED.to_owned(), vec![h2])]);
    let steps = fixture.steps();
    assert_eq!(
        steps.steps[0].commands[0].args,
        [
            "hypothesis",
            "dispose",
            &h2.to_string(),
            "--lifecycle",
            "rejected_within_scope",
            "--reason",
            "TEXT",
            "--evidence",
            &id("assess", 7).to_string(),
            "--evidence",
            &observation.to_string()
        ]
    );
    // The review waits: disposing the rival after it would change what it read.
    assert!(!steps.steps[1].ready);
    // Once it is rejected, the review is the next step.
    fixture.set(h2, "lifecycle", json!("rejected_within_scope"));
    assert_eq!(
        fixture.finishing(),
        [(CANDIDATE.to_owned(), vec![conclusion])]
    );
    let steps = fixture.steps();
    let argv: Vec<_> = steps.steps[0]
        .commands
        .iter()
        .map(|command| command.args[..2].join(" "))
        .collect();
    assert_eq!(
        argv,
        [
            "conclusion request-review",
            "review submit",
            "conclusion validate"
        ]
    );
    // A hypothesis that a supporting assessment still backs is not asked.
    let _ = h1;
}

#[test]
fn reasoning_and_change_conditions_are_asked_before_validation_only() {
    let (mut fixture, [_, _, _, h2, conclusion]) = pool(json!({
        "confirmed_refs": [reference(id("hyp", 5), 1)],
        "ruled_out_refs": [reference(id("hyp", 4), 1)],
    }));
    // h2, which it confirms, has only a contradicting assessment; h2 has a
    // falsifier, so something would change it.
    assert!(fixture.rules().contains(&REASONING.to_owned()));
    assert!(!fixture.rules().contains(&NOTHING_WOULD_CHANGE.to_owned()));
    let reasoning = fixture
        .steps()
        .steps
        .into_iter()
        .find(|step| step.rule_id == REASONING)
        .unwrap();
    assert_eq!(
        reasoning.commands[0].args[..3],
        ["assessment", "add", &h2.to_string()]
    );
    fixture.set(conclusion, "status", json!("validated"));
    assert!(!fixture.rules().contains(&REASONING.to_owned()));
}

#[test]
fn a_candidate_without_a_caveat_is_asked_for_one_before_review() {
    let mut fixture = Fixture::new();
    fixture.question(2);
    let observation = fixture.observation(3);
    let conclusion = fixture.conclude(8, observation, json!({"caveats": []}));
    let step = fixture
        .steps()
        .steps
        .into_iter()
        .find(|step| step.rule_id == CANDIDATE)
        .unwrap();
    assert!(step.ready);
    assert_eq!(
        step.commands[0].args,
        [
            "conclusion",
            "amend",
            &conclusion.to_string(),
            "--caveat",
            "TEXT",
            "--reason",
            "TEXT"
        ]
    );
}

#[test]
fn a_review_ready_conclusion_with_a_supporting_review_names_it() {
    let (mut fixture, [_, _, _, _, conclusion]) = pool(json!({
        "confirmed_refs": [reference(id("hyp", 4), 1)],
        "ruled_out_refs": [reference(id("hyp", 5), 1)],
    }));
    fixture.set(id("hyp", 5), "lifecycle", json!("rejected_within_scope"));
    fixture.set(conclusion, "status", json!("review_ready"));
    assert_eq!(fixture.rules(), [REVIEW_READY]);
    let review = id("rev", 9);
    fixture.put(
        review,
        json!({"kind": "validation", "status": "submitted", "verdict": "supports",
            "subject_ref": reference(conclusion, 2)}),
    );
    let step = fixture.steps().steps.into_iter().next().unwrap();
    assert_eq!(
        step.commands[0].args,
        [
            "conclusion",
            "validate",
            &conclusion.to_string(),
            "--review",
            &review.to_string()
        ]
    );
    assert!(step.commands[0].fill.is_empty(), "fully runnable");
}

#[test]
fn a_validated_answer_leads_to_the_question_then_the_close_then_nothing() {
    let (mut fixture, [question, _, _, h2, conclusion]) = pool(json!({
        "confirmed_refs": [reference(id("hyp", 4), 1)],
        "ruled_out_refs": [reference(id("hyp", 5), 1)],
        "status": "validated",
    }));
    fixture.set(h2, "lifecycle", json!("rejected_within_scope"));
    assert_eq!(
        fixture.finishing(),
        [(QUESTION_OPEN.to_owned(), vec![question, conclusion])]
    );
    let steps = fixture.steps();
    assert_eq!(
        steps.steps[0].commands[0].args,
        [
            "question",
            "resolve",
            &question.to_string(),
            "--answer",
            "TEXT",
            "--evidence",
            &conclusion.to_string()
        ]
    );
    fixture.set(question, "disposition", json!("answered"));
    // Disposing of h2 was material work: a retrospective comes before the close.
    assert_eq!(
        fixture.finishing(),
        [(RETROSPECTIVE.to_owned(), vec![fixture.case])]
    );
    let steps = fixture.steps();
    assert_eq!(steps.steps[0].commands[0].args, ["retrospective", "draft"]);
    assert_eq!(
        steps.steps[1].waits_for,
        Some(FinishingStepKind::RetrospectiveMissing)
    );
    assert_eq!(
        steps.steps[1].commands[0].args[6..],
        ["--retrospective-ref", "RETRO_ID"]
    );
    let retrospective = id("retro", 10);
    let snapshot = fixture.snapshot();
    fixture.put(
        retrospective,
        json!({"status": "recorded", "snapshot": snapshot}),
    );
    assert_eq!(
        fixture.finishing(),
        [(CLOSE.to_owned(), vec![fixture.case])]
    );
    let close = fixture.steps().steps.into_iter().next().unwrap();
    assert_eq!(
        close.commands[0].args,
        [
            "case",
            "close",
            "--outcome",
            "answered",
            "--reason",
            "TEXT",
            "--retrospective-ref",
            &retrospective.to_string()
        ]
    );
    let case = fixture.case;
    fixture.set(case, "lifecycle", json!("closed"));
    assert!(fixture.rules().is_empty());
    let steps = fixture.steps();
    assert_eq!(steps.status, FinishingStatus::Final);
    assert!(steps.steps.is_empty());
}

#[test]
fn closing_waits_while_another_question_has_an_open_inquiry() {
    let (mut fixture, [question_a, _, _, h2, conclusion]) = pool(json!({
        "confirmed_refs": [reference(id("hyp", 4), 1)],
        "ruled_out_refs": [reference(id("hyp", 5), 1)],
        "status": "validated",
    }));
    fixture.set(h2, "lifecycle", json!("rejected_within_scope"));
    fixture.set(question_a, "disposition", json!("answered"));
    let question_b = fixture.question(20);
    let rival_b = fixture.hypothesis(21, question_b);
    let inquiry = id("inq", 22);
    fixture.put(
        inquiry,
        json!({"purpose": "Check B", "lifecycle": "draft", "inquiry": {"mode": "confirmatory",
            "confirmatory": {"predictions": [{"rival_ref": reference(rival_b, 1),
                "predicted_outcome": "A free connection"}]}}}),
    );
    let rules = fixture.rules();
    assert!(!rules.contains(&CLOSE.to_owned()), "{rules:?}");
    assert!(!rules.contains(&RETROSPECTIVE.to_owned()), "{rules:?}");
    let steps = fixture.steps();
    let question = steps
        .steps
        .iter()
        .find(|step| step.step == FinishingStepKind::QuestionOpen)
        .unwrap();
    assert_eq!(question.subject_refs[0].id, question_b);
    assert!(!question.ready);
    assert_eq!(question.open_inquiry_refs[0].id, inquiry);
    let close = steps.steps.last().unwrap();
    assert_eq!(close.step, FinishingStepKind::CaseNotClosed);
    assert!(!close.ready);
    assert_eq!(close.open_inquiry_refs[0].id, inquiry);
    // The answer to A is not asked again.
    assert!(
        !steps
            .steps
            .iter()
            .any(|step| step.subject_refs.iter().any(|r| r.id == conclusion) && step.ready)
    );
    // An inquiry still open on the conclusion's own question holds its review.
    let mut fixture = pool(json!({
        "confirmed_refs": [reference(id("hyp", 4), 1)],
        "ruled_out_refs": [reference(id("hyp", 5), 1)],
    }))
    .0;
    fixture.set(id("hyp", 5), "lifecycle", json!("rejected_within_scope"));
    fixture.put(
        id("inq", 30),
        json!({"purpose": "More", "lifecycle": "frozen", "inquiry": {"mode": "exploratory"}}),
    );
    assert!(fixture.rules().is_empty(), "{:?}", fixture.rules());
    // The plan's run ending releases it.
    fixture.put(
        id("run", 31),
        json!({"execution_status": "completed", "intent": {"kind": "plan",
            "plan_ref": reference(id("inq", 30), 1)}}),
    );
    assert_eq!(fixture.rules(), [CANDIDATE]);
}

#[test]
fn an_accepted_decision_answers_its_question() {
    let mut fixture = Fixture::new();
    let question = fixture.question(2);
    let decision = id("dec", 9);
    fixture.put(
        decision,
        json!({"question_ref": reference(question, 1), "lifecycle": "proposed"}),
    );
    assert_eq!(fixture.rules(), [DECISION_PROPOSED]);
    let step = fixture.steps().steps.into_iter().next().unwrap();
    assert_eq!(
        step.commands.last().unwrap().args,
        [
            "decision",
            "accept",
            &decision.to_string(),
            "--review",
            "REV_ID"
        ]
    );
    fixture.set(decision, "lifecycle", json!("accepted"));
    assert_eq!(
        fixture.finishing(),
        [(QUESTION_OPEN.to_owned(), vec![question, decision])]
    );
    fixture.set(question, "disposition", json!("answered"));
    let close = fixture.steps().steps.into_iter().last().unwrap();
    assert_eq!(
        close.commands[0].args[..4],
        ["case", "close", "--outcome", "chosen"]
    );
}

#[test]
fn finishing_gaps_rank_after_every_other_gap_in_the_order_of_the_work() {
    let (mut fixture, [_, observation, _, _, _]) = pool(json!({}));
    // A third explanation with no assessment: an investigative gap.
    let question = id("q", 2);
    fixture.hypothesis(40, question);
    let _ = observation;
    let inventory = enumerate_gaps(&fixture.state, &fixture.snapshot(), fixture.case).unwrap();
    let response = rank_next(&fixture.state, &inventory, 3);
    let rules: Vec<_> = response
        .recommendations
        .iter()
        .map(|item| item.rule_id.as_str())
        .collect();
    assert_eq!(
        rules,
        ["hypothesis.no_assessment", RIVALS, NOTHING_WOULD_CHANGE],
        "{rules:?}"
    );
    // A finishing step alone never prompts a stop or deferral.
    let (fixture, _) = pool(json!({}));
    let inventory = enumerate_gaps(&fixture.state, &fixture.snapshot(), fixture.case).unwrap();
    let response = rank_next(&fixture.state, &inventory, 3);
    assert_eq!(response.stop_or_defer, None);
    assert!(response.finishing.is_some());
}

/// The same records written in another order give the same finishing gap
/// IDs: an ID spells the rule and its subjects by kind and creation order.
#[test]
fn finishing_gap_ids_are_stable_under_record_reordering() {
    let build = |reorder: bool| {
        let mut fixture = Fixture::new();
        let (question, observation) = if reorder {
            let observation = fixture.observation(3);
            (fixture.question(2), observation)
        } else {
            (fixture.question(2), fixture.observation(3))
        };
        let h1 = fixture.hypothesis(4, question);
        let h2 = fixture.hypothesis(5, question);
        if reorder {
            fixture.assess(7, h2, "contradicts", observation);
            fixture.assess(6, h1, "supports", observation);
        } else {
            fixture.assess(6, h1, "supports", observation);
            fixture.assess(7, h2, "contradicts", observation);
        }
        fixture.conclude(8, observation, json!({}));
        let mut ids: Vec<String> = fixture
            .gaps()
            .into_iter()
            .filter(|gap| FINISHING_RULES.contains(&gap.rule_id.as_str()))
            .map(|gap| gap.gap_id)
            .collect();
        ids.sort();
        // Only the minted case ID differs between two builds.
        let case = fixture.case.to_string();
        let steps = fixture.steps();
        let spelled = serde_json::to_string(&steps)
            .unwrap()
            .replace(&case, "CASE");
        (ids, steps, spelled)
    };
    let (first, steps, spelled) = build(false);
    let (second, _, reordered) = build(true);
    assert!(!first.is_empty());
    assert_eq!(first, second);
    assert_eq!(spelled, reordered, "the same steps in the same order");
    let ready: Vec<String> = steps
        .steps
        .iter()
        .filter_map(|step| step.gap_id.clone())
        .collect();
    let mut sorted = ready.clone();
    sorted.sort();
    assert_eq!(sorted, first, "every ready step names its emitted gap");
}

#[test]
fn every_finishing_rule_has_a_step_kind_and_a_rank() {
    for rule in FINISHING_RULES {
        assert!(step_kind(rule).is_some(), "{rule}");
        assert!(finishing_rank(rule) > 0, "{rule}");
        assert!(crate::gap_explain::gap_rule(rule).is_some(), "{rule}");
    }
    assert_eq!(finishing_rank("hypothesis.no_assessment"), 0);
    assert_eq!(finishing_rank("freshness.needs_review"), 0);
}

/// bn-3nbw: who may take a step now. A step built by hand: a disputed
/// answer whose routes withhold the self-review (someone else objected).
fn routed_step(first: &[&str], self_review: bool) -> FinishingStep {
    let route = |argv: &[&str]| ReviewRoute {
        commands: vec![command(argv, "Review it.")],
        save_output_to: None,
        recorded_as: String::new(),
        report_says: String::new(),
    };
    let review = [
        "review",
        "submit",
        "concl-1",
        "--verdict",
        VERDICT,
        "--method",
        TEXT,
        "--isolation",
        ISOLATION,
    ];
    let mut commands = Vec::new();
    if !first.is_empty() {
        commands.push(command(first, "First."));
    }
    commands.push(command(&review, "Review it again."));
    FinishingStep {
        position: 1,
        step: FinishingStepKind::AnswerNeedsReview,
        rule_id: "conclusion.disputed".into(),
        ready: true,
        gap_id: Some("gap:conclusion.disputed:concl-1".into()),
        gap_status: None,
        waits_for: None,
        open_inquiry_refs: vec![],
        subject_refs: vec![],
        summary: "Conclusion concl-1 is disputed.".into(),
        commands,
        review_routes: Some(ReviewRoutes {
            author: "agent:investigator".into(),
            summary: String::new(),
            earlier_reviews: vec![],
            answers: vec![],
            independent: route(&["brief"]),
            self_review: self_review.then(|| {
                route(&[
                    "review",
                    "submit",
                    "concl-1",
                    "--isolation",
                    "same_session_self_review",
                ])
            }),
            self_review_withheld: (!self_review).then(|| "Someone else objects.".into()),
            also_review: vec![],
            others_objections: vec![],
        }),
    }
}

#[test]
fn a_step_is_takeable_by_who_can_run_its_first_command() {
    let author = Some("agent:investigator");
    let closer = Some("agent:closer");
    // Waiting on another reviewer: no one here can take it.
    let waiting = routed_step(&[], false);
    assert!(!waiting.takeable_by(author));
    assert!(!waiting.takeable_by(closer));
    // The self-review route is the author's alone, and replaces the review.
    let open = routed_step(&[], true);
    assert!(open.takeable_by(author));
    assert!(!open.takeable_by(closer));
    assert!(!open.takeable_by(None));
    let commands = open.commands_for_taker(author);
    assert_eq!(commands.len(), 1);
    assert!(
        commands[0]
            .args
            .contains(&"same_session_self_review".to_owned())
    );
    assert_eq!(open.commands_for_taker(closer), open.commands);
    // A closed case's reopen lead (bn-26ba) comes first: anyone may start it,
    // whatever the routes say.
    let reopen = routed_step(&["case", "reopen", "--reason", TEXT], false);
    assert!(reopen.takeable_by(author));
    assert!(reopen.takeable_by(closer));
    // Not ready, or deferred: not now.
    let mut later = routed_step(&["case", "reopen", "--reason", TEXT], false);
    later.ready = false;
    assert!(!later.takeable_by(author));
    let mut deferred = routed_step(&[], true);
    deferred.gap_status = Some(GapStatus::Deferred);
    assert!(!deferred.takeable_by(author));
    // A self-review that would settle an objection someone else raised
    // (bn-1xjf): offered, but not the author's to take before a Draft.
    let mut settles = routed_step(&[], true);
    if let Some(routes) = settles.review_routes.as_mut() {
        routes.others_objections = vec![id("obj", 1)];
    }
    assert!(!settles.takeable_by(author));
    assert!(!settles.takeable_by(closer));
    // Its reopen lead stays anyone's (bn-26ba).
    let mut reopen_settles = routed_step(&["case", "reopen", "--reason", TEXT], true);
    if let Some(routes) = reopen_settles.review_routes.as_mut() {
        routes.others_objections = vec![id("obj", 1)];
    }
    assert!(reopen_settles.takeable_by(author));
}

/// bn-yni5: the options of an answered choice are its rivals. One still
/// proposed and not selected is a step-2 gap of its own, with the rule-out
/// on the criterion a comparison says it fails; a disposition or a decision
/// that selects it ends it, and nothing is asked before an answer exists.
#[test]
fn an_option_of_an_answered_choice_with_no_disposition_is_an_open_rival() {
    let mut fixture = Fixture::new();
    let question = fixture.question(2);
    let observation = fixture.observation(3);
    let criterion = id("crit", 4);
    fixture.put(
        criterion,
        json!({"name": "No vendor software", "kind": "hard", "lifecycle": "active",
            "question_ref": reference(question, 1)}),
    );
    let option = |n: u64, label: &str| -> (Id, Value) {
        (
            id("opt", n),
            json!({"description": label, "lifecycle": "proposed",
                "question_ref": reference(question, 1), "dependencies": [],
                "tradeoff_notes": []}),
        )
    };
    let [(a, a_body), (b, b_body), (c, c_body)] = [
        option(5, "Option A, plain CSV"),
        option(6, "Option B, Lattice 2"),
        option(7, "Option C, vendor format"),
    ];
    fixture.put(a, a_body);
    fixture.put(b, b_body);
    fixture.put(c, c_body);
    let comparison = id("cmp", 8);
    fixture.put(
        comparison,
        json!({"option_ref": reference(c, 1), "criterion_ref": reference(criterion, 1),
            "outcome": "fails", "retracted": false,
            "evidence_refs": [reference(observation, 1)]}),
    );
    // No answer yet: options are the work, not a finishing step.
    assert!(option_openings(&fixture.state, fixture.case).is_empty());
    assert!(!fixture.rules().iter().any(|rule| rule == OPTIONS));

    // A conclusion answers the case's only question: each option is open.
    fixture.conclude(
        9,
        observation,
        json!({"would_change": ["A failed read test"]}),
    );
    let open: Vec<(String, Vec<Id>)> = fixture
        .finishing()
        .into_iter()
        .filter(|(rule, _)| rule == OPTIONS)
        .collect();
    assert_eq!(
        open,
        [
            (OPTIONS.to_owned(), vec![a]),
            (OPTIONS.to_owned(), vec![b]),
            (OPTIONS.to_owned(), vec![c]),
        ]
    );
    let openings = option_openings(&fixture.state, fixture.case);
    assert_eq!(openings.len(), 3);
    assert_eq!(
        openings[2].failed_criteria,
        [criterion_ref(&fixture, criterion)]
    );
    assert!(openings[0].failed_criteria.is_empty());
    let steps = fixture.steps();
    let step_c = steps
        .steps
        .iter()
        .find(|step| step.rule_id == OPTIONS && step.subject_refs[0].id == c)
        .unwrap();
    assert_eq!(step_c.step, FinishingStepKind::AlternativeOpen);
    assert!(step_c.ready && step_c.gap_id.is_some());
    assert!(
        step_c.summary.contains("Option C, vendor format"),
        "{}",
        step_c.summary
    );
    let (c_text, crit_text) = (c.to_string(), criterion.to_string());
    assert_eq!(
        step_c.commands[0].args,
        [
            "option",
            "dispose",
            &c_text,
            "--lifecycle",
            "ruled_out",
            "--criterion",
            &crit_text,
            "--reason",
            "TEXT"
        ]
    );
    assert_eq!(step_c.commands[0].fill, ["TEXT"]);
    assert_eq!(
        step_c.commands[1].args,
        [
            "option",
            "dispose",
            &c_text,
            "--lifecycle",
            "eligible",
            "--reason",
            "TEXT"
        ]
    );
    // With no failed comparison the rule-out names a placeholder.
    let step_a = steps
        .steps
        .iter()
        .find(|step| step.rule_id == OPTIONS && step.subject_refs[0].id == a)
        .unwrap();
    assert_eq!(step_a.commands[0].args[6], "CRIT_ID");
    assert_eq!(step_a.commands[0].fill, ["CRIT_ID", "TEXT"]);

    // C ruled out, A eligible, B selected by a live decision: none is open.
    fixture.set(c, "lifecycle", json!("ruled_out"));
    fixture.set(a, "lifecycle", json!("eligible"));
    fixture.put(
        id("dec", 10),
        json!({"question_ref": reference(question, 1), "lifecycle": "proposed",
            "choice": {"kind": "select", "option_ref": reference(b, 1)}}),
    );
    assert!(option_openings(&fixture.state, fixture.case).is_empty());
    assert!(!fixture.rules().iter().any(|rule| rule == OPTIONS));
    let answered = answered_options(&fixture.state, fixture.case);
    assert_eq!(answered.len(), 3);
    assert!(
        answered
            .iter()
            .any(|option| option.option.id == b && option.selected)
    );
}

fn criterion_ref(fixture: &Fixture, criterion: Id) -> RevisionRef {
    fixture.state.current(criterion).unwrap().reference()
}
