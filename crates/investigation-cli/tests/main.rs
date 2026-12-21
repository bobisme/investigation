//! The CLI integration tests as one binary (bn-3icp). Each module is a former
//! test target and keeps its file, so a test is named `<file>::<test>`: run one
//! file with `cargo nextest run -p investigation-cli -E 'test(/^report::/)'` or
//! `cargo test -p investigation-cli --test cli report::`. A new file in tests/
//! must be listed here; `every_test_file_is_a_module` fails if one is missing.

/// Helpers several modules share, loaded once (a file loaded as two modules is
/// compiled twice and refused by clippy's `duplicate_mod`).
mod support {
    pub mod acceptance;
    pub mod browser;
    pub mod choice;
    pub mod fixtures;
    pub mod pause;
    pub mod restore;
    pub mod tutorial;
    #[path = "../../../investigation-render/tests/support/vault.rs"]
    pub mod vault;
}

mod acceptance_measures;
mod adversarial_drills;
mod advice_feedback;
mod answer_hedge;
mod answered_later;
mod archive_pins;
mod archive_restore;
mod audit_answer;
mod audit_superseded_decision;
mod authored_text;
mod batch;
mod batch_revise_then_cite;
mod bench_smoke;
mod blindspots;
mod bounded_errors;
mod brief;
mod brief_citation;
mod brief_handoff;
mod brief_text;
mod capture;
mod capture_schema;
mod case_named_by_id;
mod case_required;
mod choice_options;
mod citations;
mod cited_by;
mod claim_origin;
mod clean_restore;
mod cli;
mod cli_conventions;
mod closed_case_reopen;
mod commit_kill;
mod concise;
mod conclusion_disposition;
mod conclusion_relations;
mod confidence;
mod config;
mod conformance;
mod coverage;
mod cross_case_refusal;
mod decision_accept_one_step;
mod decision_lifecycle;
mod decision_review_together;
mod decision_title;
mod demo;
mod discover;
mod docs;
mod docs_install;
mod doctor;
mod dogfood_notices;
mod draft_banner;
mod draft_reason;
mod drill_closure;
mod drill_lesson_transfer;
mod drills_3_4;
mod dry_run;
mod evidence_read_whole;
mod evidence_reuse;
mod example_packs;
mod explain;
mod explain_tree;
mod export;
mod export_decision_record;
mod export_handoff;
mod export_leaks;
mod export_review_vault;
mod exposure;
mod finish_batch;
mod finish_freshness;
mod finishing_steps;
mod first_use;
mod first_use_actor;
mod freshness;
mod frontier;
mod gate_content;
mod guardrails;
mod guide;
mod hard_unmeasured;
mod help_examples;
mod hypothesis_reopen;
mod inherited_trust;
mod init_nested;
mod integration_install;
mod journal_repair;
mod late_criterion;
mod layout_repair;
mod lessons;
mod likelihood;
mod lineage;
mod list_paging;
mod local_paths;
mod logging;
mod long_statements;
mod measured_hard_criterion;
mod measurement_assess;
mod measurement_flags;
mod method_pack_safety;
mod method_packs;
mod migration;
mod milestone_b_gaps_explanatory;
mod milestone_b_gaps_layered;
mod milestone_b_gaps_measurement;
mod milestone_b_gaps_probability;
mod more_quotes;
mod multi_case_reads;
mod next_finishing_commands;
mod next_rank;
mod note_on_case;
mod note_snapshot;
mod noun_commands;
mod objection_rounds;
mod objections;
mod observation_revises;
mod obsidian_docs;
mod obsidian_setup;
mod obsidian_ui_adapter;
mod pack_extensions;
mod pack_policy;
mod parallel_reads;
mod printed_repairs;
mod producer_bundle;
mod producer_kinds;
mod promotion_race;
mod question_resolve;
mod question_targeting;
mod quote_hint;
mod quote_number_drift;
mod read_only;
mod reference_only;
mod refusal_messages;
mod release_family_sets;
mod release_install;
mod release_trial;
mod release_trial_analysis;
mod release_trial_finish;
mod release_trial_investigation;
mod release_trial_iterate;
mod report;
mod report_check;
mod report_evidence;
mod research_packs;
mod restore_kill;
mod retention;
mod retrospective;
mod review_independence;
mod review_noun_preconditions;
mod review_queue;
mod review_supersession;
mod rivals;
mod same_standard_before_review;
mod scenario_d;
mod search;
mod search_any_word;
mod selectors;
mod self_review_route;
mod snapshot_pin;
mod stall;
mod start_session;
mod streaming_ingest;
mod synopsis;
mod trial_tasks;
mod trial_tasks_8_10;
mod unequal_discount;
mod unknown_fields;
mod vault_commands;
mod vault_copy_map;
mod vault_existing;
mod vault_fixtures;
mod vault_load_smoke;
mod vault_map;
mod vault_reconcile;
mod vault_scenarios;
mod vault_views;
mod verification_artifact_reads;
mod walkthroughs;
mod web;
mod workspace_archive;

#[test]
fn every_test_file_is_a_module() {
    let root = std::path::Path::new(env!("CARGO_MANIFEST_DIR")).join("tests");
    let listed = include_str!("main.rs");
    let mut missing = Vec::new();
    for entry in std::fs::read_dir(&root).unwrap() {
        let path = entry.unwrap().path();
        let Some(stem) = path.file_stem().and_then(|stem| stem.to_str()) else {
            continue;
        };
        if path.extension().is_some_and(|extension| extension == "rs")
            && stem != "main"
            && !listed.contains(&format!("\nmod {stem};\n"))
        {
            missing.push(stem.to_owned());
        }
    }
    assert!(missing.is_empty(), "add to tests/main.rs: {missing:?}");
}
