//! Replacing a proposed Decision, choosing an option that is not yet
//! eligible, and the accept receipt's uncertain comparisons (bn-30vf, DF.07).
//!
//! A proposal is replaced with `decision.supersede`, as an accepted Decision
//! is: the old one is kept, marked superseded, with the reason and a link to
//! its successor, and a `defer` replacement withdraws the choice. Proposing a
//! choice that is still `proposed` warns, and `decision.accept` refuses it
//! with the order that makes it choosable. Accepting over uncertain
//! comparisons gives one warning that explains them, not one per comparison.

#[path = "support/choice.rs"]
mod choice;

use choice::{ACTOR, Choice, REVIEWER, envelope, reference, run};
use serde_json::{Value, json};

fn warnings(receipt: &Value) -> Vec<String> {
    receipt["warnings"]
        .as_array()
        .unwrap()
        .iter()
        .map(|warning| warning.as_str().unwrap().to_owned())
        .collect()
}

fn supersede(choice: &Choice, key: &str, decision: Value, replacement: Value) -> (i32, Value) {
    choice.record(&envelope(
        key,
        Some(&choice.case),
        ACTOR,
        "decision.supersede",
        json!({"decision_ref":decision,"reason":"The comparisons were taken too early.",
            "replacement":replacement}),
    ))
}

fn defer(choice: &Choice) -> Value {
    json!({"question_ref":reference(&choice.question, 1),
        "choice":{"kind":"defer","reason":"Measure both stores first"},
        "compared_alternatives":choice.options,"comparison_refs":[],"hard_conditions":[],
        "evidence_refs":[],"assumption_refs":[],"tradeoffs":["Nothing is chosen yet"],
        "consequences":["Keep the current store until a trial"],"reopen_trigger":"A trial completes",
        "expected_outcome":null,"check_when":"After a trial","reversal_conditions":[]})
}

#[test]
fn a_proposed_decision_is_replaced_with_a_reason_and_reads_show_only_the_live_one() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "replace");
    let (exit, receipt) = supersede(
        &choice,
        "replace-1",
        reference(&choice.decision, 1),
        defer(&choice),
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let successor = receipt["created"][0]["id"].as_str().unwrap().to_owned();

    let old = choice.show(&choice.decision);
    assert_eq!(old["record"]["body"]["lifecycle"], "superseded", "{old:#}");
    assert_eq!(
        old["record"]["body"]["superseded_by"]["id"],
        successor.as_str()
    );
    assert_eq!(
        old["record"]["body"]["change_reason"],
        "The comparisons were taken too early."
    );
    let new = choice.show(&successor);
    assert_eq!(new["record"]["body"]["lifecycle"], "proposed", "{new:#}");
    assert_eq!(
        new["record"]["body"]["supersedes"]["id"],
        choice.decision.as_str()
    );

    // brief leads with the live proposal; the replaced one follows, marked
    // superseded, and `next` proposes no work on it.
    let (exit, brief) = run(&choice.ws, &["--case", &choice.case, "brief"], None);
    assert_eq!(exit, 0, "{brief:#}");
    let outcomes = brief["outcomes"].as_array().unwrap();
    assert_eq!(outcomes[0]["id"], successor.as_str(), "{brief:#}");
    let old_outcome = outcomes
        .iter()
        .find(|outcome| outcome["id"] == choice.decision.as_str())
        .unwrap_or_else(|| panic!("{brief:#}"));
    assert!(old_outcome.to_string().contains("superseded"), "{brief:#}");
    let (exit, next) = run(&choice.ws, &["--case", &choice.case, "next"], None);
    assert_eq!(exit, 0, "{next:#}");
    assert!(!next.to_string().contains(&choice.decision), "{next:#}");

    // A superseded proposal is not replaced twice.
    let (exit, refusal) = supersede(
        &choice,
        "replace-2",
        reference(&choice.decision, 2),
        defer(&choice),
    );
    assert_eq!(exit, 5, "{refusal:#}");
    assert!(
        refusal["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Supersede its successor"),
        "{refusal:#}"
    );
}

#[test]
fn a_choice_still_proposed_warns_at_propose_and_the_accept_refusal_gives_the_order() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "eligible");
    let option = choice.create(
        "option.create",
        json!({"question_ref":reference(&choice.question, 1),"description":"Adopt a third store",
            "dependencies":[],"tradeoff_notes":[]}),
    );
    let comparison = choice.create(
        "comparison.add",
        json!({"option_ref":reference(&option, 1),"criterion_ref":reference(&choice.criterion, 1),
            "outcome":"unknown","method":"Not measured","value":null,"evidence_refs":[],
            "assumption_refs":[],"uncertainty":"No trial","rationale":"No evidence yet"}),
    );
    let mut alternatives = choice.options.clone();
    alternatives.push(reference(&option, 1));
    let receipt = choice.write(
        "decision.propose",
        json!({"question_ref":reference(&choice.question, 1),
            "choice":{"kind":"select","option_ref":reference(&option, 1)},
            "compared_alternatives":alternatives,"comparison_refs":[reference(&comparison, 1)],
            "hard_conditions":[{"criterion_ref":reference(&choice.criterion, 1),
                "reason":"Verify that no acknowledged write is lost"}],
            "evidence_refs":[],"assumption_refs":[],"tradeoffs":["Nothing is measured yet"],
            "consequences":["Adopt the third store pending a check"],"reopen_trigger":"A trial loses a write",
            "expected_outcome":null,"check_when":"After a trial","reversal_conditions":[]}),
    );
    let decision = receipt["created"][0]["id"].as_str().unwrap().to_owned();
    let warned = warnings(&receipt);
    let eligibility: Vec<&String> = warned
        .iter()
        .filter(|warning| warning.contains("and decision.accept refuses it"))
        .collect();
    assert_eq!(eligibility.len(), 1, "{receipt:#}");
    assert!(eligibility[0].contains(&option), "{receipt:#}");
    // One command, not the five-step order (ADR 0038).
    assert!(
        eligibility[0].contains("Run: decision propose") && !eligibility[0].contains("Order:"),
        "{receipt:#}"
    );
    // The fixture's own proposal for the question is still live: named once.
    assert!(
        warned
            .iter()
            .any(|warning| warning.contains(&choice.decision)
                && warning.contains("decision.supersede")),
        "{receipt:#}"
    );

    let basis = choice.show(&decision)["review_basis"].clone();
    let (exit, review) = choice.record(&envelope(
        "eligible-review",
        Some(&choice.case),
        REVIEWER,
        "review.submit",
        json!({"kind":"validation","subject_ref":reference(&decision, 1),
            "basis_digest":basis["basis_digest"],"read_set":basis["read_set"],
            "method":"Read the comparisons","materials_examined":[],"shared_dependencies":[],
            "objection_refs":[],"verdict":"supports","caveats":["Nothing is measured yet"],
            "context_isolation":"fresh_context_unblinded","context":{
                "saw_original_conclusion":{"state":"unknown"},"gathered_new_evidence":{"state":"unknown"},
                "method_or_source_changes":[],"activity":"Review the choice","dependencies":"unknown",
                "dependence_basis":"No evidence source"}}),
    ));
    assert_eq!(exit, 0, "{review:#}");
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    let (exit, refusal) = choice.record(&envelope(
        "eligible-accept",
        Some(&choice.case),
        ACTOR,
        "decision.accept",
        json!({"decision_ref":reference(&decision, 1),"review_ref":reference(&review, 1)}),
    ));
    assert_eq!(exit, 5, "{refusal:#}");
    let error = &refusal["error"];
    let message = error["message"].as_str().unwrap();
    assert!(
        message.contains(&format!("{option} is proposed")),
        "{refusal:#}"
    );
    assert!(
        message.contains("Make it eligible with the proposal"),
        "{refusal:#}"
    );
    let argv: Vec<&str> = error["repair"]["argv"]
        .as_array()
        .unwrap()
        .iter()
        .filter_map(Value::as_str)
        .collect();
    assert!(
        argv.ends_with(&["schema", "option.disposition", "--format", "json"]),
        "{refusal:#}"
    );
    assert_eq!(error["actual"]["lifecycle"], "proposed", "{refusal:#}");
}

#[test]
fn accepting_over_uncertain_comparisons_gives_one_warning_that_explains_them() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "uncertain");
    let (exit, receipt) = choice.record(&choice.accept("uncertain-accept"));
    assert_eq!(exit, 0, "{receipt:#}");
    let uncertain: Vec<String> = warnings(&receipt)
        .into_iter()
        .filter(|warning| warning.contains("uncertain comparison"))
        .collect();
    assert_eq!(uncertain.len(), 1, "{receipt:#}");
    assert!(
        uncertain[0].contains("cites 2 uncertain comparison(s)"),
        "{receipt:#}"
    );
    assert!(uncertain[0].contains("outcome is unknown"), "{receipt:#}");
    for comparison in &choice.comparisons {
        assert!(uncertain[0].contains(comparison.as_str()), "{receipt:#}");
    }
}

fn validation(choice: &Choice, decision: &str, read_set: Value, objections: Value) -> Value {
    let basis = choice.show(decision)["review_basis"].clone();
    json!({"kind":"validation","subject_ref":reference(decision, 1),
        "basis_digest":basis["basis_digest"],"read_set":read_set,
        "method":"Read the comparisons","materials_examined":[],"shared_dependencies":[],
        "objection_refs":objections,"verdict":"supports","caveats":["Nothing is measured yet"],
        "context_isolation":"fresh_context_unblinded","context":{
            "saw_original_conclusion":{"state":"unknown"},"gathered_new_evidence":{"state":"unknown"},
            "method_or_source_changes":[],"activity":"Review the choice","dependencies":"unknown",
            "dependence_basis":"No evidence source"}})
}

/// A record the reviewer cites but left out of read_set is named; a missing
/// member of the dependency closure is not: the repair names the read that
/// lists it (ADR 0018).
#[test]
fn the_read_set_refusal_names_the_cited_records_it_lacks_and_no_closure_member() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "read-set");
    let objection = choice.create(
        "objection.raise",
        json!({"subject_ref":reference(&choice.decision, 1),
            "statement":"The unknown cells hide a known data-loss defect.",
            "scope":"The comparison of the current store.","severity":"material",
            "evidence_refs":{"state":"unknown"},
            "would_settle":"A second reading of the record."}),
    );
    let basis = choice.show(&choice.decision)["review_basis"].clone();
    let closure: Vec<Value> = basis["read_set"]
        .as_array()
        .unwrap()
        .iter()
        .filter(|reference| reference["id"] != objection.as_str())
        .cloned()
        .collect();
    let submit = |key: &str, read_set: Value| {
        choice.record(&envelope(
            key,
            Some(&choice.case),
            REVIEWER,
            "review.submit",
            validation(
                &choice,
                &choice.decision,
                read_set,
                json!([reference(&objection, 1)]),
            ),
        ))
    };
    let (exit, refusal) = submit("read-set-1", json!(closure));
    assert_eq!(exit, 5, "{refusal:#}");
    assert_eq!(refusal["error"]["path"], "/operations/0/payload/read_set");
    assert_eq!(
        refusal["error"]["actual"]["records"],
        json!([objection]),
        "{refusal:#}"
    );
    assert!(
        refusal["error"]["message"]
            .as_str()
            .unwrap()
            .contains("objection_refs, materials_examined"),
        "{refusal:#}"
    );

    // Leave out a closure member as well: the refusal names the cited
    // objection, not the closure member, and points at review-packet.
    let mut partial = closure.clone();
    let dropped = partial.pop().unwrap();
    partial.push(reference(&objection, 1));
    let (exit, refusal) = submit("read-set-2", json!(partial));
    assert_eq!(exit, 5, "{refusal:#}");
    assert!(
        !refusal["error"]
            .to_string()
            .contains(dropped["id"].as_str().unwrap()),
        "{refusal:#}"
    );
    assert!(refusal["error"]["actual"].is_null(), "{refusal:#}");
    let argv = refusal["error"]["repair"]["argv"].to_string();
    assert!(argv.contains(r#""review","packet""#), "{refusal:#}");
}

/// The decision record leads with the accepted Decision, whatever its age,
/// and a proposal that was never replaced follows it.
#[test]
fn the_decision_record_leads_with_the_accepted_decision() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "record");
    let comparisons: Vec<Value> = choice
        .comparisons
        .iter()
        .map(|id| reference(id, 1))
        .collect();
    let later = choice.create(
        "decision.propose",
        json!({"question_ref":reference(&choice.question, 1),
            "choice":{"kind":"select","option_ref":choice.options[1]},
            "compared_alternatives":choice.options,"comparison_refs":comparisons,
            "hard_conditions":[{"criterion_ref":reference(&choice.criterion, 1),
                "reason":"Verify that no acknowledged write is lost"}],
            "evidence_refs":[],"assumption_refs":[],"tradeoffs":["Nothing is measured yet"],
            "consequences":["Adopt the new store pending a check"],"reopen_trigger":"A trial loses a write",
            "expected_outcome":"No lost writes","check_when":"After a trial","reversal_conditions":[]}),
    );
    let read_set = choice.show(&later)["review_basis"]["read_set"].clone();
    let (exit, review) = choice.record(&envelope(
        "record-review",
        Some(&choice.case),
        REVIEWER,
        "review.submit",
        validation(&choice, &later, read_set, json!([])),
    ));
    assert_eq!(exit, 0, "{review:#}");
    let review = review["created"][0]["id"].as_str().unwrap().to_owned();
    let (exit, accepted) = choice.record(&envelope(
        "record-accept",
        Some(&choice.case),
        ACTOR,
        "decision.accept",
        json!({"decision_ref":reference(&later, 1),"review_ref":reference(&review, 1)}),
    ));
    assert_eq!(exit, 0, "{accepted:#}");

    let out = root.path().join("record-export");
    let (exit, exported) = run(
        &choice.ws,
        &[
            "--case",
            &choice.case,
            "export",
            "--kind",
            "decision-record",
            "--audience",
            "internal",
            "--out",
            out.to_str().unwrap(),
        ],
        None,
    );
    assert_eq!(exit, 0, "{exported:#}");
    let text = std::fs::read_to_string(out.join("decision-record.md")).unwrap();
    // The accepted decision is Choice 1 and the proposal Choice 2; the
    // appendix gives each label its record.
    assert!(text.contains("\n## Choice 1\n"), "{text}");
    assert!(text.contains("\n## Choice 2\n"), "{text}");
    assert!(
        text.contains(&format!("- Choice 1: `{later}` revision ")),
        "{text}"
    );
    assert!(
        text.contains(&format!("- Choice 2: `{}` revision ", choice.decision)),
        "{text}"
    );
    let first = text.find("\n## Choice 1\n").unwrap();
    let second = text.find("\n## Choice 2\n").unwrap();
    assert!(
        text[first..second].contains(" Accepted"),
        "the accepted one leads\n{text}"
    );
}

/// What a blinded Decision packet supports, and review.submit's read_set and
/// materials_examined rules, are stated where a reviewer looks.
#[test]
fn packet_help_and_the_review_schema_state_what_a_reviewer_must_cite() {
    let root = tempfile::tempdir().unwrap();
    let ws = choice::workspace(root.path(), "help");
    let help = choice::command(&ws, &["review", "packet", "--help"])
        .output()
        .unwrap();
    let help = String::from_utf8(help.stdout).unwrap();
    assert!(help.contains("omits the choice"), "{help}");
    assert!(help.contains("Judging the"), "{help}");
    assert!(help.contains("choice itself needs the Decision"), "{help}");
    let (exit, schema) = run(&ws, &["schema", "review.submit"], None);
    assert_eq!(exit, 0, "{schema:#}");
    let text = schema.to_string();
    assert!(
        text.contains("plus each record cited in `materials_examined` and\\n`objection_refs`"),
        "{schema:#}"
    );
    assert!(
        text.contains(
            "Artifacts, Sources, Runs, Comparisons, Conclusions, and the Hypotheses and Options"
        ),
        "{schema:#}"
    );
}

// ADR 0038: the obvious order reaches an accepted decision.

fn shortcut(choice: &Choice, actor: &str, args: &[&str]) -> (i32, Value) {
    let mut all = vec!["--case", choice.case.as_str(), "--actor", actor];
    all.extend_from_slice(args);
    run(&choice.ws, &all, None)
}

fn written(choice: &Choice, args: &[&str]) -> Value {
    let (exit, receipt) = shortcut(choice, ACTOR, args);
    assert_eq!(exit, 0, "{args:?}: {receipt:#}");
    receipt
}

fn created(receipt: &Value) -> String {
    receipt["created"][0]["id"].as_str().unwrap().to_owned()
}

/// A third option, still `proposed`, and an unknown comparison of it against
/// the fixture's hard criterion, made with the shortcuts.
fn proposed_option(choice: &Choice) -> (String, String) {
    let option = created(&written(choice, &["option", "add", "Adopt a third store"]));
    let comparison = created(&written(
        choice,
        &[
            "option",
            "compare",
            &option,
            "--criterion",
            &choice.criterion,
            "--outcome",
            "unknown",
            "--reason",
            "No trial yet",
        ],
    ));
    (option, comparison)
}

fn propose(choice: &Choice, option: &str, more: &[&str]) -> (i32, Value) {
    let mut args = vec![
        "decision",
        "propose",
        option,
        "--consequence",
        "Adopt it pending a check",
        "--reopen-trigger",
        "A trial loses a write",
    ];
    args.extend_from_slice(more);
    shortcut(choice, ACTOR, &args)
}

fn review_and_accept(choice: &Choice, decision: &str) -> (i32, Value) {
    let (exit, review) = shortcut(
        choice,
        REVIEWER,
        &[
            "review",
            "submit",
            decision,
            "--verdict",
            "supports",
            "--method",
            "Read it",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(exit, 0, "{review:#}");
    let review = created(&review);
    shortcut(
        choice,
        ACTOR,
        &["decision", "accept", decision, "--review", &review],
    )
}

fn waive(choice: &Choice) -> String {
    format!(
        "{}=Verify that no acknowledged write is lost",
        choice.criterion
    )
}

#[test]
fn compare_then_propose_then_review_then_accept_with_no_revise_or_supersede() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "obvious");
    let (option, comparison) = proposed_option(&choice);
    let waiver = waive(&choice);
    let (exit, receipt) = propose(&choice, &option, &["--hard-condition", &waiver]);
    assert_eq!(exit, 0, "{receipt:#}");
    let decision = created(&receipt);
    let notes = warnings(&receipt);
    // The option was made eligible in the proposal's own transaction.
    let made = notes
        .iter()
        .find(|n| n.contains("decision.option_made_eligible"));
    assert!(
        made.is_some_and(|n| n.contains(&option) && n.contains("Chosen by a decision proposal")),
        "{receipt:#}"
    );
    let shown = choice.show(&option);
    assert_eq!(
        shown["record"]["body"]["lifecycle"], "eligible",
        "{shown:#}"
    );
    assert_eq!(
        shown["record"]["body"]["disposition_reason"],
        "Chosen by a decision proposal of this question."
    );
    // The comparison taken before the proposal is cited by default, and the
    // receipt says so.
    let body = choice.show(&decision)["record"]["body"].clone();
    assert_eq!(
        body["comparison_refs"],
        json!([reference(&comparison, 1)]),
        "{body:#}"
    );
    assert_eq!(body["choice"]["option_ref"]["revision"], 2, "{body:#}");
    assert!(
        notes
            .iter()
            .any(|n| n.contains("decision.comparisons_defaulted") && n.contains(&comparison)),
        "{receipt:#}"
    );
    let (exit, accepted) = review_and_accept(&choice, &decision);
    assert_eq!(exit, 0, "{accepted:#}");
    assert_eq!(
        choice.show(&decision)["record"]["body"]["lifecycle"],
        "accepted"
    );
}

#[test]
fn an_eligible_because_reason_replaces_the_default() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "because");
    let (option, _) = proposed_option(&choice);
    let waiver = waive(&choice);
    let (exit, receipt) = propose(
        &choice,
        &option,
        &[
            "--hard-condition",
            &waiver,
            "--eligible-because",
            "Runs on the current hosts",
        ],
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let shown = choice.show(&option);
    assert_eq!(
        shown["record"]["body"]["disposition_reason"], "Runs on the current hosts",
        "{shown:#}"
    );
}

#[test]
fn a_dispose_after_the_comparison_no_longer_blocks_accept() {
    // The agents' sequence: compare, dispose eligible, then propose citing
    // the comparison from its receipt. The dispose gave the option a new
    // revision, and accept refused the comparison as stale before ADR 0038.
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "dispose");
    let (option, comparison) = proposed_option(&choice);
    written(
        &choice,
        &[
            "option",
            "dispose",
            &option,
            "--lifecycle",
            "eligible",
            "--reason",
            "Plausible",
        ],
    );
    let waiver = waive(&choice);
    let (exit, receipt) = propose(
        &choice,
        &option,
        &["--comparison", &comparison, "--hard-condition", &waiver],
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let decision = created(&receipt);
    // An explicit --comparison replaces the default, and nothing is said of one.
    assert!(
        !warnings(&receipt)
            .iter()
            .any(|n| n.contains("comparisons_defaulted")),
        "{receipt:#}"
    );
    let body = choice.show(&decision)["record"]["body"].clone();
    assert_eq!(body["comparison_refs"], json!([reference(&comparison, 1)]));
    let (exit, accepted) = review_and_accept(&choice, &decision);
    assert_eq!(exit, 0, "{accepted:#}");
}

#[test]
fn an_amended_option_still_stales_the_comparison_taken_before() {
    // Control: a change in substance is not benign.
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "amend");
    let (option, comparison) = proposed_option(&choice);
    written(
        &choice,
        &[
            "option",
            "amend",
            &option,
            "--reason",
            "Narrowed",
            "--description",
            "Adopt a third store, hosted",
        ],
    );
    let waiver = waive(&choice);
    let (exit, receipt) = propose(
        &choice,
        &option,
        &["--comparison", &comparison, "--hard-condition", &waiver],
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let decision = created(&receipt);
    // The review cannot read the stale comparison (a material revision of
    // the option it pins), so the proposal never reaches accept.
    let (exit, refusal) = shortcut(
        &choice,
        REVIEWER,
        &[
            "review",
            "submit",
            &decision,
            "--verdict",
            "supports",
            "--method",
            "Read it",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(exit, 4, "{refusal:#}");
    assert!(
        refusal["error"]["message"]
            .as_str()
            .unwrap()
            .contains("material revision"),
        "{refusal:#}"
    );
    assert_eq!(
        choice.show(&decision)["record"]["body"]["lifecycle"],
        "proposed"
    );
    // The default does not cite it either, and says why.
    let (exit, receipt) = propose(&choice, &option, &["--hard-condition", &waiver]);
    assert_eq!(exit, 0, "{receipt:#}");
    assert!(
        warnings(&receipt)
            .iter()
            .any(|n| n.contains("comparisons_skipped") && n.contains(&comparison)),
        "{receipt:#}"
    );
}

#[test]
fn a_disposition_after_the_review_still_stales_it() {
    // Safety control: the review read the option set it saw.
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "stale-review");
    let (option, _) = proposed_option(&choice);
    let waiver = waive(&choice);
    let (_, receipt) = propose(&choice, &option, &["--hard-condition", &waiver]);
    let decision = created(&receipt);
    let (exit, review) = shortcut(
        &choice,
        REVIEWER,
        &[
            "review",
            "submit",
            &decision,
            "--verdict",
            "supports",
            "--method",
            "Read it",
            "--isolation",
            "fresh_context_unblinded",
        ],
    );
    assert_eq!(exit, 0, "{review:#}");
    let review = created(&review);
    // An option of the question is withdrawn after the review read the set.
    let other = choice.options[1]["id"].as_str().unwrap();
    written(
        &choice,
        &[
            "option",
            "dispose",
            other,
            "--lifecycle",
            "withdrawn",
            "--reason",
            "Dropped",
        ],
    );
    let (exit, refusal) = shortcut(
        &choice,
        ACTOR,
        &["decision", "accept", &decision, "--review", &review],
    );
    assert_ne!(exit, 0, "{refusal:#}");
    assert_eq!(
        choice.show(&decision)["record"]["body"]["lifecycle"],
        "proposed"
    );
}

#[test]
fn a_hard_criterion_neither_measured_nor_waived_is_still_refused_at_accept() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "unwaived");
    let (option, _) = proposed_option(&choice);
    let (exit, receipt) = propose(&choice, &option, &[]);
    assert_eq!(exit, 0, "{receipt:#}");
    // One warning, one command.
    let hard: Vec<String> = warnings(&receipt)
        .into_iter()
        .filter(|n| n.contains("no measured Comparison cited"))
        .collect();
    assert_eq!(hard.len(), 1, "{receipt:#}");
    assert!(
        hard[0].contains(&choice.criterion) && hard[0].contains("--hard-condition"),
        "{receipt:#}"
    );
    let decision = created(&receipt);
    let (exit, refusal) = review_and_accept(&choice, &decision);
    assert_eq!(exit, 5, "{refusal:#}");
    assert!(
        refusal["error"]["message"]
            .as_str()
            .unwrap()
            .contains("Acknowledge uncertain hard criterion"),
        "{refusal:#}"
    );
}

#[test]
fn a_hard_condition_needs_a_reason_and_a_criterion() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "empty-reason");
    let (option, _) = proposed_option(&choice);
    let bare = format!("{}=", choice.criterion);
    let (exit, refusal) = propose(&choice, &option, &["--hard-condition", &bare]);
    assert_eq!(exit, 2, "{refusal:#}");
    assert!(
        refusal["error"]["message"]
            .as_str()
            .unwrap()
            .contains("needs a reason"),
        "{refusal:#}"
    );
    let (exit, refusal) = propose(
        &choice,
        &option,
        &["--hard-condition", "crit-nonexistent=why"],
    );
    assert_ne!(exit, 0, "{refusal:#}");
}

#[test]
fn two_current_comparisons_for_one_criterion_are_not_guessed() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "two");
    let (option, first) = proposed_option(&choice);
    let second = created(&written(
        &choice,
        &[
            "option",
            "compare",
            &option,
            "--criterion",
            &choice.criterion,
            "--outcome",
            "unknown",
            "--reason",
            "A second look",
        ],
    ));
    let waiver = waive(&choice);
    let (exit, refusal) = propose(&choice, &option, &["--hard-condition", &waiver]);
    assert_ne!(exit, 0, "{refusal:#}");
    let message = refusal["error"]["message"].as_str().unwrap();
    assert!(
        message.contains(&first) && message.contains(&second) && message.contains("--comparison"),
        "{refusal:#}"
    );
    // Naming one is accepted, and nothing is written by the refusal.
    let (exit, receipt) = propose(
        &choice,
        &option,
        &["--hard-condition", &waiver, "--comparison", &second],
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let body = choice.show(&created(&receipt))["record"]["body"].clone();
    assert_eq!(body["comparison_refs"], json!([reference(&second, 1)]));
}

#[test]
fn a_ruled_out_option_is_not_made_eligible_by_a_proposal() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "ruled-out");
    let (option, _) = proposed_option(&choice);
    written(
        &choice,
        &[
            "option",
            "dispose",
            &option,
            "--lifecycle",
            "ruled_out",
            "--reason",
            "Too slow",
            "--criterion",
            &choice.criterion,
        ],
    );
    let waiver = waive(&choice);
    let (exit, receipt) = propose(&choice, &option, &["--hard-condition", &waiver]);
    assert_eq!(exit, 0, "{receipt:#}");
    let notes = warnings(&receipt);
    assert!(
        !notes.iter().any(|n| n.contains("option_made_eligible")),
        "{receipt:#}"
    );
    assert!(
        notes
            .iter()
            .any(|n| n.contains("ruled_out") && n.contains("decision.accept refuses it")),
        "{receipt:#}"
    );
    assert_eq!(
        choice.show(&option)["record"]["body"]["lifecycle"],
        "ruled_out"
    );
}

#[test]
fn a_batch_cites_the_comparison_it_adds_and_makes_the_committed_option_eligible() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "batch");
    let option = created(&written(&choice, &["option", "add", "Adopt a third store"]));
    let batch = format!(
        "c1: option compare {option} --criterion {criterion} --outcome unknown --reason 'No trial'\n\
         d1: decision propose {option} --consequence 'Adopt it' --reopen-trigger 'A write is lost' --hard-condition '{criterion}=No trial yet'\n",
        criterion = choice.criterion
    );
    let (exit, receipt) = run(
        &choice.ws,
        &["--case", &choice.case, "--actor", ACTOR, "batch", "-"],
        Some(batch.as_bytes()),
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let ids: Vec<String> = receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_owned())
        .collect();
    let decision = ids
        .iter()
        .find(|id| id.starts_with("dec-"))
        .unwrap()
        .clone();
    let comparison = ids
        .iter()
        .find(|id| id.starts_with("cmp-"))
        .unwrap()
        .clone();
    let body = choice.show(&decision)["record"]["body"].clone();
    assert_eq!(
        body["comparison_refs"],
        json!([reference(&comparison, 1)]),
        "{receipt:#} {body:#}"
    );
    assert_eq!(body["choice"]["option_ref"]["revision"], 2, "{body:#}");
    let (exit, accepted) = review_and_accept(&choice, &decision);
    assert_eq!(exit, 0, "{accepted:#}");
}

#[test]
fn several_unaddressed_hard_criteria_give_one_short_warning() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "several");
    let second = created(&written(
        &choice,
        &[
            "option",
            "criterion",
            "Restores within a minute",
            "--kind",
            "hard",
            "--threshold",
            "under a minute",
        ],
    ));
    let (option, _) = proposed_option(&choice);
    let (exit, receipt) = propose(&choice, &option, &[]);
    assert_eq!(exit, 0, "{receipt:#}");
    let hard: Vec<String> = warnings(&receipt)
        .into_iter()
        .filter(|n| n.contains("no measured Comparison cited"))
        .collect();
    assert_eq!(hard.len(), 1, "{receipt:#}");
    assert!(
        hard[0].contains(&second) && hard[0].contains(&choice.criterion),
        "{receipt:#}"
    );
    assert!(
        !warnings(&receipt).iter().any(|n| n.contains("Order:")),
        "{receipt:#}"
    );
}

#[test]
fn four_decisions_in_the_orders_agents_use_all_reach_accepted() {
    // The flint dogfood proposed four decisions and accepted none. Each order
    // below is one an agent used or would use; every one now reaches accepted
    // with no comparison.revise and no decision.supersede.
    let root = tempfile::tempdir().unwrap();
    let mut accepted = 0;
    for (name, order) in [
        "compare-propose",
        "dispose-compare-propose",
        "compare-dispose-propose",
        "batch",
    ]
    .into_iter()
    .enumerate()
    .map(|(n, order)| (format!("flint-{n}"), order))
    {
        let choice = Choice::new(root.path(), &name);
        let option = created(&written(&choice, &["option", "add", "Adopt a third store"]));
        let waiver = waive(&choice);
        let dispose = |choice: &Choice| {
            written(
                choice,
                &[
                    "option",
                    "dispose",
                    &option,
                    "--lifecycle",
                    "eligible",
                    "--reason",
                    "Plausible",
                ],
            )
        };
        let compare = |choice: &Choice| {
            created(&written(
                choice,
                &[
                    "option",
                    "compare",
                    &option,
                    "--criterion",
                    &choice.criterion,
                    "--outcome",
                    "unknown",
                    "--reason",
                    "No trial yet",
                ],
            ))
        };
        let decision = match order {
            "compare-propose" => {
                compare(&choice);
                created(&propose(&choice, &option, &["--hard-condition", &waiver]).1)
            }
            "dispose-compare-propose" => {
                dispose(&choice);
                compare(&choice);
                created(&propose(&choice, &option, &["--hard-condition", &waiver]).1)
            }
            "compare-dispose-propose" => {
                let comparison = compare(&choice);
                dispose(&choice);
                created(
                    &propose(
                        &choice,
                        &option,
                        &["--comparison", &comparison, "--hard-condition", &waiver],
                    )
                    .1,
                )
            }
            _ => {
                let batch = format!(
                    "option compare {option} --criterion {c} --outcome unknown --reason 'No trial'\n\
                     d1: decision propose {option} --consequence 'Adopt it' --reopen-trigger 'A write is lost' --hard-condition '{c}=No trial yet'\n",
                    c = choice.criterion
                );
                let (exit, receipt) = run(
                    &choice.ws,
                    &["--case", &choice.case, "--actor", ACTOR, "batch", "-"],
                    Some(batch.as_bytes()),
                );
                assert_eq!(exit, 0, "{receipt:#}");
                receipt["created"]
                    .as_array()
                    .unwrap()
                    .iter()
                    .map(|c| c["id"].as_str().unwrap())
                    .find(|id| id.starts_with("dec-"))
                    .unwrap()
                    .to_owned()
            }
        };
        let (exit, receipt) = review_and_accept(&choice, &decision);
        assert_eq!(exit, 0, "{order}: {receipt:#}");
        if choice.show(&decision)["record"]["body"]["lifecycle"] == "accepted" {
            accepted += 1;
        }
    }
    assert_eq!(accepted, 4);
}

/// bn-306e: a decision records one reopen trigger, so a repeated
/// `--reopen-trigger` is refused with the repair, by the single command and
/// by a batch line, and writes nothing.
#[test]
fn a_repeated_reopen_trigger_is_refused_with_the_repair_and_writes_nothing() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "triggers");
    let (option, _) = proposed_option(&choice);
    let (exit, refusal) = propose(
        &choice,
        &option,
        &["--reopen-trigger", "The vendor ships a fix"],
    );
    assert_ne!(exit, 0, "{refusal:#}");
    let text = refusal.to_string();
    assert!(
        text.contains("--reopen-trigger was given 2 times"),
        "{text}"
    );
    assert!(
        text.contains("A trial loses a write; The vendor ships a fix"),
        "{text}"
    );
    let batch = format!(
        "d1: decision propose {option} --consequence 'Adopt it' --reopen-trigger 'A' --reopen-trigger 'B'\n"
    );
    let (exit, receipt) = run(
        &choice.ws,
        &["--case", &choice.case, "--actor", ACTOR, "batch", "-"],
        Some(batch.as_bytes()),
    );
    assert_ne!(exit, 0, "{receipt:#}");
    let text = receipt.to_string();
    assert!(
        text.contains("--reopen-trigger was given 2 times"),
        "{text}"
    );
    assert!(!text.contains("cannot be used multiple times"), "{text}");
    // The joined trigger is accepted, so the repair works.
    let (exit, ok) = propose(&choice, &option, &[]);
    assert_eq!(exit, 0, "{ok:#}");
}

// bn-3sjq: an option the same batch adds is made eligible by the batch's
// proposal of it, and an option the batch does not propose stays proposed.

fn batch_ids(receipt: &Value) -> Vec<String> {
    receipt["created"]
        .as_array()
        .unwrap()
        .iter()
        .map(|c| c["id"].as_str().unwrap().to_owned())
        .collect()
}

#[test]
fn an_option_added_and_proposed_in_one_batch_is_eligible_and_reaches_accepted() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "one-batch");
    let batch = format!(
        "p1: option add 'Adopt a third store'\n\
         p2: option add 'Keep the second store'\n\
         option compare @p1 --criterion {c} --outcome unknown --reason 'No trial'\n\
         d1: decision propose @p1 --alternative @p2 --consequence 'Adopt it' --reopen-trigger 'A write is lost' --hard-condition '{c}=No trial yet'\n",
        c = choice.criterion
    );
    let (exit, receipt) = run(
        &choice.ws,
        &["--case", &choice.case, "--actor", ACTOR, "batch", "-"],
        Some(batch.as_bytes()),
    );
    assert_eq!(exit, 0, "{receipt:#}");
    assert!(
        warnings(&receipt)
            .iter()
            .any(|n| n.contains("option_made_eligible")),
        "the receipt says the option was made eligible: {receipt:#}"
    );
    assert!(
        !warnings(&receipt)
            .iter()
            .any(|n| n.contains("is proposed, and decision.accept refuses it")),
        "{receipt:#}"
    );
    let ids = batch_ids(&receipt);
    let decision = ids.iter().find(|id| id.starts_with("dec-")).unwrap();
    let options: Vec<&String> = ids.iter().filter(|id| id.starts_with("opt-")).collect();
    assert_eq!(options.len(), 2, "{receipt:#}");
    let body = choice.show(decision)["record"]["body"].clone();
    let chosen = body["choice"]["option_ref"]["id"].as_str().unwrap();
    let chosen_body = choice.show(chosen)["record"]["body"].clone();
    assert_eq!(chosen_body["lifecycle"], "eligible", "{chosen_body:#}");
    let other = options.iter().find(|id| id.as_str() != chosen).unwrap();
    assert_eq!(
        choice.show(other)["record"]["body"]["lifecycle"],
        "proposed",
        "the alternative is not changed"
    );
    // A second invocation reviews and accepts.
    let (exit, accepted) = review_and_accept(&choice, decision);
    assert_eq!(exit, 0, "{accepted:#}");
    assert_eq!(
        choice.show(decision)["record"]["body"]["lifecycle"],
        "accepted"
    );
}

#[test]
fn an_option_the_batch_does_not_propose_stays_proposed() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "control");
    let batch = format!(
        "p1: option add 'Adopt a third store'\n\
         p2: option add 'Keep the second store'\n\
         option compare @p1 --criterion {c} --outcome unknown --reason 'No trial'\n\
         d1: decision propose @p2 --alternative @p1 --consequence 'Keep it' --reopen-trigger 'A write is lost' --hard-condition '{c}=No trial yet'\n",
        c = choice.criterion
    );
    let (exit, receipt) = run(
        &choice.ws,
        &["--case", &choice.case, "--actor", ACTOR, "batch", "-"],
        Some(batch.as_bytes()),
    );
    assert_eq!(exit, 0, "{receipt:#}");
    let ids = batch_ids(&receipt);
    let decision = ids.iter().find(|id| id.starts_with("dec-")).unwrap();
    let body = choice.show(decision)["record"]["body"].clone();
    let alternatives = body["compared_alternatives"].as_array().unwrap();
    let chosen = body["choice"]["option_ref"]["id"].as_str().unwrap();
    for alternative in alternatives {
        let id = alternative["id"].as_str().unwrap();
        let lifecycle = &choice.show(id)["record"]["body"]["lifecycle"];
        if id == chosen {
            assert_eq!(lifecycle, "eligible");
        } else {
            assert_eq!(lifecycle, "proposed", "an option not proposed: {id}");
        }
    }
}
