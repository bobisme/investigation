//! The blindspot audit names the current revision of each record it cites: a
//! Decision that was accepted and then superseded is not cited at its old
//! accepted revision, so a review built from the finding is not refused with
//! a revision conflict (bn-8nao).

#[path = "support/choice.rs"]
mod choice;

use choice::{ACTOR, Choice, envelope, reference, run};
use serde_json::{Value, json};

#[test]
fn a_superseded_decision_is_cited_at_its_successor_and_a_review_built_from_it_commits() {
    let root = tempfile::tempdir().unwrap();
    let choice = Choice::new(root.path(), "aud");
    eprintln!("decision {}", choice.decision);
    let (ex, acc) = choice.record(&choice.accept("acc-1"));
    assert_eq!(ex, 0, "{acc:#}");
    let (exit, receipt) = choice.record(&envelope(
        "sup-1",
        Some(&choice.case),
        ACTOR,
        "decision.supersede",
        json!({"decision_ref":reference(&choice.decision, 2),"reason":"Too early.",
            "replacement":{"question_ref":reference(&choice.question, 1),
        "choice":{"kind":"defer","reason":"Measure first"},
        "compared_alternatives":choice.options,"comparison_refs":[],"hard_conditions":[],
        "evidence_refs":[],"assumption_refs":[],"tradeoffs":["x"],
        "consequences":["Keep"],"reopen_trigger":"t",
        "expected_outcome":null,"check_when":"later","reversal_conditions":[]}}),
    ));
    assert_eq!(exit, 0, "{receipt:#}");
    let succ = receipt["created"][0]["id"].as_str().unwrap().to_owned();
    let basis = choice.show(&succ)["review_basis"].clone();
    let (e, rv) = choice.record(&envelope("rv-s", Some(&choice.case), "agent:reviewer", "review.submit",
        json!({"kind":"validation","subject_ref":reference(&succ, 1),
            "basis_digest":basis["basis_digest"],"caveats":["c"],"read_set":basis["read_set"],
            "method":"Read","materials_examined":[],"shared_dependencies":[],
            "objection_refs":[],"verdict":"supports",
            "context_isolation":"fresh_context_unblinded","context":{
                "saw_original_conclusion":{"state":"unknown"},"gathered_new_evidence":{"state":"unknown"},
                "method_or_source_changes":[],"activity":"Review","dependencies":"unknown",
                "dependence_basis":"none"}})));
    assert_eq!(e, 0, "{rv:#}");
    let rid = rv["created"][0]["id"].as_str().unwrap().to_owned();
    let (e, acc) = choice.record(&envelope(
        "acc-s",
        Some(&choice.case),
        ACTOR,
        "decision.accept",
        json!({"decision_ref":reference(&succ,1),"review_ref":reference(&rid,1)}),
    ));
    assert_eq!(e, 0, "{acc:#}");
    let (_, audit) = run(
        &choice.ws,
        &["--case", &choice.case, "gaps", "audit", "--json"],
        None,
    );
    let finding = audit["checks"]
        .as_array()
        .unwrap()
        .iter()
        .find(|finding| {
            finding["check_id"] == "case.material_closure_without_current_retrospective"
        })
        .unwrap_or_else(|| panic!("{audit:#}"));
    let cited: Vec<Value> = finding["related_refs"].as_array().unwrap().clone();
    // The replaced decision was accepted at revision 2 and is now at 3.
    assert!(
        !cited.contains(&reference(&choice.decision, 2)),
        "{finding:#}"
    );
    assert!(cited.contains(&reference(&succ, 2)), "{finding:#}");
    // A review of the work the finding names, preconditioned on exactly what the finding cites.
    let successor = reference(&succ, 2);
    let basis = choice.show(&succ)["review_basis"].clone();
    let mut command: Value = serde_json::from_slice(&envelope(
        "rv-audit",
        Some(&choice.case),
        "agent:blindspot",
        "review.submit",
        json!({"kind":"validation","subject_ref":successor,
            "basis_digest":basis["basis_digest"],"caveats":["c"],"read_set":basis["read_set"],
            "method":"Read the finding","materials_examined":[],"shared_dependencies":[],
            "objection_refs":[],"verdict":"supports",
            "context_isolation":"fresh_context_unblinded","context":{
                "saw_original_conclusion":{"state":"unknown"},"gathered_new_evidence":{"state":"unknown"},
                "method_or_source_changes":[],"activity":"Review","dependencies":"unknown",
                "dependence_basis":"none"}}),
    ))
    .unwrap();
    command["preconditions"] = json!(cited);
    let (exit, receipt) = choice.record(&serde_json::to_vec(&command).unwrap());
    assert_eq!(exit, 0, "{receipt:#}");
}
