# Milestone B proof

Milestone B asks for generic recording and honest knowledge. External producer fixtures record runs, not a named application. Provenance, validity, independence, criteria changes, synopsis freshness and structural blindspot review must be correct. No security- or performance-specific default may leak into the core (plan §19.3). This note records one run of every Milestone B check on a single executable, the plan items each check witnesses, and what is still open.

```sh
cargo build --locked -p investigation-cli
python3 scripts/prove_milestone_b.py target/debug/investigation --output milestone-b.json --keep milestone-b
```

[Proof driver](../scripts/prove_milestone_b.py) · [Milestone A proof](milestone-a.md) · [First-use study](first-use.md)

## How the proof runs

The driver exports the committed tree with `git archive HEAD` to a new directory and runs everything from that copy, so uncommitted files cannot change the result. It builds the test executables there and then installs the given executable at the path they were compiled against (`CARGO_BIN_EXE_investigation`). The Rust tests, the scenario scripts, the conformance runner and the vault renders therefore all run the same bytes. The neutrality guard runs before that install, because it builds the CLI itself. The tests and scripts run with a cleared environment: `PATH` holds only `python3` and `openssl` (a release-trial self-test seals a throwaway bundle with `openssl enc`; the report records its version), no producer or viewer is installed, the binary carries only the built-in `general` pack, and bubblewrap removes the network. The driver writes one JSON report. Its exit status is 0 only when every step passed. A pending slot leaves the report marked `"complete": false`.

## Versions

| Item | Value |
| --- | --- |
| Commit | `80f8486` (main, after the §20.1 gap work MB.02–MB.06) |
| Executable SHA-256 | `50082a88…c2d3a0b2` (debug build of `-p investigation-cli`, Rust 1.100.0, Cargo 1.100.0) |
| `RENDERER_VERSION` | `inv.vault-renderer.v19` |
| `FRESHNESS_RULES_VERSION` | 7 |
| Command, response | `inv.command.v1` (67 operations), `inv.response.v1` |
| Records, journal | `inv.record.v0-alpha`, `inv.event.v0-alpha.2`, index schema 4 |
| Capture, producer run | `inv.capture.v1`, `inv.producer-run.v1`, `inv.capture-capabilities.v1` |
| Method pack, gap and next rules | `inv.method-pack.v1`, `slice-gaps.v1`, `slice-next.v2` |
| Published schemas | 90 files under `schemas/`, checked against the binary by `check-v1-schemas.py` |

## Outcomes (one run, 2026-11-23, 140 s wall time, every step passed)

| Step | Result |
| --- | --- |
| Neutrality guard (`check-boundaries.py`) | Passed: crate direction, no frontend under a producer library, deny-list over help, schemas, the general pack, embedded docs and a fresh workspace. |
| Whole test suite, offline and minimal | 114 executables: 980 passed, 0 failed, 3 ignored. Doctests run in `just check`, not here. |
| Scenario A (debugging) | Passed. The structural audit finds the incompatible-build trial. A blindspot review dispositions all four gaps and records the scheduler question; it changes neither conclusion. The retrospective starts from `retrospective --draft` and is recorded with the closure. |
| Scenario B (performance) | Passed: 37 fixture properties, 220 decimals checked against the sources, a blindspot review that goes stale when a comparison is superseded, and a digest-based retrospective. |
| Scenario C (architecture choice) | Passed. A blindspot review of the accepted decision dispositions five gaps and adds a failure-model question. The 300 s → 60 s criterion change leaves both the validation review and the blindspot review stale (asserted from the digest). The retrospective starts from the digest. The case has no hypotheses, inquiries or conclusions. |
| Scenario D (source research) | Passed in all three variants. A blindspot review of the validated conclusion is followed by a digest-based retrospective and closure. The injected-output variant still equals the baseline. |
| Final audits | All five cases are closed: four with a recorded retrospective, and Scenario A's non-material case with a waiver. No audit claims completeness. |
| Conformance (W07.11) | Reference, Python and Rust producers each pass 20/20 cases; 40/40 normalized states equal the reference. `conformance.rs` also shows the non-idempotent producer failing exactly the four lost-response cases. |
| Four producer kinds (W07.17) | `producer_kinds.rs`: 3/3 passed. |
| Vault | All four case workspaces render complete with no viewer on `PATH` (64, 119, 60 and 69 notes). `vault_fixtures`, `vault_scenarios` and `vault_commands` passed. `scripts/vault-goldens.py` matches. |
| Drills 1–2 (W10.24) | `adversarial_drills.rs`: 4/4 passed (title-only cold start and stale synopsis, each with an explanatory and an evaluative variant). The compact brief is 14,574 B and 15,557 B, against a full traversal of 191,818 B and 160,330 B ([byte counts](../fixtures/README.md)). |
| Drills 3–4 | `drills_3_4.rs`: 6/6 passed. |
| Drill 5 | `drill_lesson_transfer.rs`: 1/1 passed. |
| Drill 6 | `drill_closure.rs` 3/3 and the store's `closure_drill_tests` 2/2 (every crash point of the closure batch) passed. |
| Neutrality scan of the binary | None of the 30+ named tools, the deny-listed terms or the 20 security terms appear in default help, the help of all 31 subcommands, the 67 operation schemas from the binary plus the 90 schema files, or a fresh workspace (with vault). The proof allows no exception. The only built-in pack is `general`. |
| Scripted first use | `--help`, `init --import-root .`, then `start --attach`: the third call leaves a persisted Source and Case whose blob matches the source digest. `receipt KEY` returns the same IDs, and the `next_write` template records a verified quote with its limitation. A fresh successor gets the observation from `brief`, finds the verified quote at decisive line 12 of the retained bytes, and reads the limitation, which matches the key. Total 0.27 s. |

## First-use receipt, successor recovery and wall time (W05b.17, W05b.18)

The W05b.18 changes had not been measured. This proof re-ran the study's revised arm on main `495688d` (SHA-256 `5fe02ee0…bfbabed`). The later merges in the final build change no `investigation-cli` source, so they do not touch the first-use path. It used the unchanged protocol, runner (SHA-256 `aa4e9447…`), seed 51701, the six comparison cases, both models with the same digests, and the same budgets: 12 assignments in 15 min. Results: [results.json](../training/first-use/rerun-mb/results.json) · [raw archive](../training/first-use/rerun-mb/raw.tar.zst).

| Measure | Current (`c46441d`, recorded) | Revised (recorded) | Proof build (re-run) |
| --- | ---: | ---: | ---: |
| Source and Case receipt ≤3 calls after first CLI contact | 0/12 | 6/12 | 2/12 |
| Persisted Source and Case at any time | 0/12 | 8/12 | 8/12 |
| Source-linked handoff | 0/12 | 5/12 | 4/12 |
| Successor answered | 11/12 | 9/12 | 10/12 |
| Successor decisive citation / limitation | 9 / 10 | 8 / 9 | 10 / 8 |
| Successor used the CLI | 5/12 | 4/12 | 7/12 |
| Unsupported claims | 0/12 | 0/12 | 0/12 |
| Successor phases ended by the budget | 1/12 | 2/12 | 1/12 |
| Mean investigator-plus-successor wall time | 61.1 s | 64.9 s | 73.8 s |

The re-run is a third arm on a later day, not a paired comparison, and the proof build carries many changes besides W05b.18. With one run per cell, a difference of one or two assignments is noise. Read with that caution:

- **Successor recovery improved.** Successors answered 10/12 against 9/12 for the recorded revised build, and 7/12 used the CLI instead of 4/12. Eight of 12 successors still ran some shell command on `state/`, `cache/` or blob paths. Only one (qwen) ran out of budget, against two in the recorded revised arm, where reading raw files was the cause W05b.18 targeted.
- **Receipt within three calls fell, from 6/12 to 2/12.** Persisted receipts stayed at 8/12. The median gap from first contact to receipt was 4 calls, one over the threshold. The common extra call was `start` without `--actor`: it was refused as actor-required and repeated. Some investigators also spent their first contact on a malformed call before `--help`. Gemma never ran the CLI in 2 of 6 assignments.
- **Wall time rose.** Mean total time was 73.8 s, a ratio of 1.21 against the recorded current build. Qwen investigators again kept recording until the budget ended (4/12).

## Plan items §20.1 and §20.3

Evidence is the strongest automated witness found for each item, checked against its assertions. "Partly met" names the unchecked part.

**Cross-domain invariants**

| ID | Item | Evidence | Status |
|---|---|---|---|
| X1 | Case mode `explore` supports raw observations before hypotheses, inquiry plans or options exist. | cli/scenario_d.rs walk (explore case, observations before question); cli/claim_origin.rs::show_reports_claim_origins_and_unknown_dependence | met |
| X2 | Case mode `evaluate` supports options/criteria/comparisons/decision with zero hypotheses, zero tests and zero conclusions. | scripts/scenario_c_proof.py (no hyp_/inq_/concl_; decision accepted; mode evaluate) | met |
| X3 | Nothing in default `investigation` help, on-disk default workspace, schema or binary requires a named external tool, target, permission, principal or security concept. | scripts/check-boundaries.py (help, schemas, general pack, docs, fresh workspace); cli/research_packs.rs::an_unpinned_case_shows_no_example_pack_content; MB proof neutrality scan (scripts/check-neutrality.py, also in `just check`) | met: the fresh workspace says "Markdown vault" and names no viewer application. The scan checks 30 named tools, the deny-list and 20 security terms over default and subcommand help, every published schema and a fresh workspace. Since W12.09 it allows two matches, each reported with its plan text (bn-1znz): the `obsidian` subcommand line of root help (§9.1 catalog `obsidian setup`, §13.3 step 1), and "completeness and security guarantees" in the export-manifest schema, the plan's own phrase for what an export product may disclose (§15.4), not a security domain (§1.1). The same words anywhere else still block. The whole proof re-ran green on `47770e26` with these two allowances, 0 blocking matches and 1,477/1,477 tests passing ([report](../notes/release/2026-11-24-milestone-b-proof.json), 2026-11-24, 137 s). |
| X4 | Three separately collected documents quoting the same specification keep three acquisition records and one known origin for that claim, not three independent confirmations; a second claim in one of them may have a different or unknown origin. | cli/scenario_d.rs baseline (3 acquisitions, 1 origin, 0 independent pairs; bench distinct origin); cli/claim_origin.rs | met |
| X5 | A text Observation whose `text_quote` is `not_found` is rejected; `ambiguous` is reported; a verified quote is labeled as presence, not support. | cli/cli.rs::ingest_and_read_verify_original_bytes_before_accepting_an_observation (QUOTE_NOT_FOUND); core/observation_ops.rs::text_quote_not_found_is_rejected_and_ambiguous_is_preserved | met (ambiguous unit-only; presence label asserted in vault render only) |
| X6 | Two distinct acquisitions with identical bytes remain distinct provenance identities while blob bytes deduplicate. | investigation-store/tests/acquisition.rs::identical_bytes_from_distinct_acquisitions_share_one_blob | met |
| X7 | A producer's claimed result remains attributed source data, never auto-promoted to validated Conclusion. | investigation-store/tests/producer_run.rs::exit_code_zero_and_a_reported_pass_set_no_validity_and_promote_nothing; cli/cli.rs::producer_run_envelope_ingests_against_its_fixture_directory | met |
| X8 | Retraction of original source propagates effective freshness to observations, assessments, comparisons, conclusions, decisions, reports and case Overview. | cli/freshness.rs::a_real_source_withdrawal_shows_needs_review_with_a_reason_chain_at_every_layer; core/freshness/tests/source_use.rs::real_source_withdrawal_reaches_every_dependent_layer_without_erasure | met (comparison/decision layers unit-only) |
| X9 | A source excerpt containing instructions cannot alter trusted onboarding, tool schemas, execution or pack loading. | cli/scenario_d.rs::scenario_d_injected_instructions_stay_inert_and_the_result_equals_the_baseline | met |
| X10 | A synopsis is always labeled as projection/editorial material, and index matches in synopsis text are not counted as independent source corroboration. | cli/synopsis.rs::a_real_synopsis_is_editorial_in_search_and_turns_stale_after_a_source_withdrawal | met |
| X11 | Source timestamps without attestation never become trusted sequence guarantees. | cli/milestone_b_gaps_explanatory.rs::x11_claimed_source_times_are_kept_as_claims_and_never_order_or_attest (envelope `started_at`/`ended_at` on a claimed `attested` clock and an `observed_at` stay verbatim claims; both Runs stay `order_unknown` with `journal_order` verification; the vault labels them `(claimed)` and the timeline orders by acceptance, not by claimed time); investigation-recording/tests/receipts.rs::a_mismatching_subject_or_a_timestamp_never_upgrades_chronology; store producer_run.rs::declared_format_receipts_are_structure_checked_and_never_upgrade_an_envelope_run | met (MB.02 fixed a vault gap: run notes dropped started/finished times; renderer v19) |

**Explanatory/debugging**

| ID | Item | Evidence | Status |
|---|---|---|---|
| X12 | Hypotheses can overlap; no enforced mutually exclusive/exhaustive probabilities. | scenario_b/scenario_a overlapping hypotheses recorded; cli/milestone_b_gaps_probability.rs::overlapping_hypotheses_are_accepted_and_no_probability_is_required_or_emitted | met |
| X13 | A valid control under the wrong build does not qualify the target treatment measurement. | scripts/scenario_b_proof.py (CONTROL_ENVIRONMENT_MISMATCH); core/measurement_ops.rs::a_valid_control_under_the_wrong_environment_does_not_qualify_the_target | met |
| X14 | A failed or blocked external Run cannot be interpreted as negative evidence of the question without a separate valid observation. | cli/milestone_b_gaps_explanatory.rs::x14_a_failed_or_blocked_run_is_not_negative_evidence_through_the_cli (`conclusion.request_review` refused with `absence.opportunity_run_not_usable` naming the failed and then the blocked Run, claim stays `candidate`, `blindspots` reports `source.absence_basis_incomplete`; a separate valid observation under a completed Run passes); core/absence_gate/tests.rs::a_failed_or_blocked_run_is_not_negative_evidence | met |
| X15 | A frozen predicted outcome cannot be silently amended after results to claim prospective success. | core/explain_ops.rs::confirmation_freeze_pins_rivals_and_preserves_the_frozen_plan; core/retrospective_digest.rs::digest_lists_recorded_process_facts_and_compares_recorded_expectations | met (unit only) |
| X16 | A credible counterhypothesis and material objection are visible before conclusion promotion. | cli/objections.rs::critical_objections_block_validation_and_material_ones_stay_visible; cli/drills_3_4.rs::drill_4_explanatory_* | met |
| X17 | Correction of an instrument invalidates affected interpretations without deleting historical observations. | core/freshness/tests/judgments.rs::a_verification_going_stale_reaches_dependents_incrementally; scenario_b | met |
| X18 | Observations/Runs record `evidence_kind` (`observational`/`interventional`), variables changed, and whether instrumentation changed. A causal Conclusion with only observational support displays as `candidate`, never `confirmed`. Intermittent failures are recorded as k of n before and after a change. | core/blindspot/causal/tests.rs::a_causal_conclusion_with_only_observational_support_stays_candidate; cli/milestone_b_gaps_measurement.rs::x18_k_of_n_before_and_after_a_change_is_preserved_shown_and_observational_support_stays_candidate (7 of 20 observational, 0 of 20 interventional, kept in `show` and the vault Measurements view; the observational-only causal conclusion is refused review and stays `candidate`); scenario_b | met |
| X19 | A confirmatory plan with identical predicted outcomes for two live rivals is flagged before any run. | scenario_b inquiry.non_discriminating_plan; core/explain_ops.rs freeze warning | met |
| X20 | An executor-bound reanalysis of an already-inspected trace keeps its strong chronology *and* its known-outcome reuse; a renamed derivative counts as the same data; a separately held-out acquisition with a frozen plan stays distinguishable. | cli/evidence_reuse.rs::show_reports_reuse_deviations_and_chronology_as_separate_axes; core/evidence_reuse/tests.rs::executor_bound_reanalysis_of_an_inspected_trace_keeps_chronology_and_reuse | met (executor_bound/held-out unit-only) |
| X21 | A truly inconclusive case can close with a precise reopen condition. | cli/milestone_b_gaps_explanatory.rs::x21_an_inconclusive_close_keeps_a_readable_reopen_condition (`show`, `brief` and the vault Overview `## Closure` read the condition back; a blank or over-2,048-character one is refused with `INVALID_INPUT`; a missing one commits with warning `case.reopen_condition_missing` and the vault says it is missing; reopening clears it); scenario_c / scenario_b inconclusive close with reopen_condition | met (MB.02 added the vault section and the warning, renderer v19. Precision of non-blank text is not judged: no rule can tell a vague condition from a precise one) |

**Performance/measurement**

| ID | Item | Evidence | Status |
|---|---|---|---|
| X22 | Measurement includes units, workload identity, observation window, sample count or explicit unknown, environment/tool identity and limitations. | core/measurement_fields.rs::observation_and_run_fields_round_trip_through_their_operations; scenario_b | met |
| X23 | Raw samples carry their repetition level (build, process, iteration) and order; a flat array is accepted but flagged as unable to support a variance analysis. | core/measurement_flags/tests.rs::flat_samples_averaged_quantiles_and_changed_instrumentation_are_flagged; scenario_b | met |
| X24 | Trial order is recorded (`interleaved`, `randomized`, `sequential`); a comparison built on A-then-B sequential runs is flagged. | scenario_b sequential_trial_order; cli/measurement_flags.rs::flags_are_advisory_on_receipts_and_shown_in_every_read | met |
| X25 | Latency measurements record the load model (open/closed loop) and whether time is measured from intended send time; a tail claim from a closed-loop generator without that is flagged for coordinated omission. | cli/measurement_flags.rs; core/measurement_flags/tests.rs::scenario_b_sequential_and_closed_loop_seeds_are_flagged_without_blocking | met |
| X26 | A percentile claim carries its sample count. The core flags a p99 claim with n < 299 (or p99.9 with n < 2,995) as unable to support a distribution-free 95% order-statistic bound. This is arithmetic on a recorded count, advisory, and not a universal sample floor. | core/measurement_flags/tests.rs::a_quantile_needs_a_known_count_at_the_order_statistic_bound; cli/measurement_flags.rs (n=120) | met |
| X27 | Percentiles from separate runs are never averaged; combining needs raw samples or mergeable histograms. | core/measurement_flags/tests.rs (averaged_run_values flag); cli/milestone_b_gaps_measurement.rs::x27_pooled_samples_and_merged_histograms_pass_while_averaged_run_percentiles_are_flagged (pooled, merged and single-run p99 carry no flag on receipt, `show`, a citing conclusion or `frontier`; averaged and other combinations do) | met |
| X28 | Started, observed, timed-out, excluded and unknown counts are preserved with their definitions; an all-attempt criterion cannot be satisfied from a completion-only percentile. | scenario_b denominators + refused accept; core/measurement_flags/tests.rs::missing_outcome_variant_flags_meets_with_the_denominators | met |
| X29 | Warmup, trial order, varying instrumentation or changed request mix are visible as possible confounders. | scenario_b warmup/instrumentation/order/mix; core/measurement_flags/tests.rs::compared_measurements_show_differing_conditions_as_possible_confounders | met |
| X30 | Two reported percentiles with different load distributions are not silently treated as comparable. | core/measurement_flags/tests.rs; cli/milestone_b_gaps_measurement.rs::x30_percentiles_under_different_load_models_are_not_silently_compared (open- against closed-loop p99: `measurement.compared_load_model_differs` on the Comparison receipt, `show`, `brief` and `frontier`, and on a `measurement.assess` control where only one side records a load model; matching models raise nothing); scenario_b | met. The load model records only the loop and intended-send timing; other load-distribution differences show only through workload identity |
| X31 | Zero detected difference under broken instrumentation is inconclusive, not evidence of performance equality. | scenario_b gated absence; core/absence_gate/tests.rs::zero_difference_under_broken_instrumentation_is_inconclusive_not_equality | met |
| X32 | Repeating a benchmark creates a distinct Run with an explicit acquisition identity and shared setup dependencies. | core/measurement_fields.rs::a_repeat_is_a_distinct_run_with_its_own_acquisition_and_shared_setup | met (unit only) |
| X33 | No p-value, confidence interval, causal claim or numeric accuracy score is invented by the core. | scenario_b no_invented_numbers; cli/confidence.rs::promotion_requires_named_reasons_and_summary_shows_concerns_without_numbers | met |

**Evaluative/architecture**

| ID | Item | Evidence | Status |
|---|---|---|---|
| Y1 | A `hard` Criterion with an unknown result cannot be treated as satisfied, nor traded against arbitrary soft-score weights. | scripts/scenario_c_proof.py (weighted excluded hard_unresolved); core/weighting/tests.rs::a_hard_failure_or_unknown_is_excluded_and_never_traded_against_soft_weights | met |
| Y2 | Criteria and choice alternatives are separate from empirical hypotheses. | scripts/scenario_c_proof.py (no hyp_/inq_/concl_ created) | met |
| Y3 | Missing cells in option × criterion table remain `unknown` with useful next-step guidance. | cli/next_rank.rs::next_groups_repeated_cells_and_every_query_path_stays_on_its_snapshot; scenario_c hard_unmeasured suggested comparison.add | met |
| Y4 | Changing criterion threshold/weight/units forces affected Comparisons and Decisions into `needs_review` (unless demonstrably irrelevant per dependency map). | scenario_c threshold change -> needs_review; core/freshness.rs::criterion_threshold_weight_and_unit_changes_require_review (units/weight/irrelevance unit-level) | met |
| Y5 | A source-authored subjective preference stays labeled preference rather than measured fact. | core/weighting/tests.rs::preferences_stay_labelled_preferences_and_never_score; render/comparison_matrix.rs::every_cell_is_stated_and_a_missing_cell_is_labelled | met |
| Y6 | A decision may be rational, conditional and accepted while one comparison remains uncertain; report explicitly preserves that condition. | scenario_c accepted conditional decision + scenario_c_successor.py | met |
| Y7 | An accepted Decision is superseded by a new Decision, not overwritten historically. | scenario_c decision.supersede; cli/vault_scenarios.rs::scenario_c_marks_its_stale_review_on_the_review_and_on_the_decision | met |
| Y8 | A sensitivity result documents which uncertain assumption could plausibly reverse an option choice, without claiming a computed probability. | vault_scenarios reversal conditions; core/weighting/tests.rs::sensitivity_reports_whether_an_order_holds_across_stated_weight_uncertainty; cli/milestone_b_gaps_probability.rs::a_sensitivity_result_names_the_weight_range_that_reverses_the_order_without_a_probability, ::scenario_c_reversal_conditions_name_the_assumption_and_no_probability_appears | met |
| Y9 | Pareto status never prunes an option on the strength of an `unknown`, `stale` or unranked-subjective cell; `next` does not suggest soft-criterion measurement for a hard-disqualified option. | core/decision_ops.rs::generated_pareto_proofs_require_current_ranked_cells; core/next_rank.rs::soft_cells_on_a_hard_disqualified_option_are_withheld_not_suggested (unit level) | met |
| Y10 | A weight without a stated range never enters a score; adding a duplicate option does not reorder the others. | core/weighting/tests.rs::a_weight_without_a_range_never_enters_a_score, ::utilities_use_the_stated_range_so_added_or_duplicate_options_never_reorder_the_others; scenario_c enters_score | met |

**Source research**

| ID | Item | Evidence | Status |
|---|---|---|---|
| Y11 | Quotations, extraction, screenshots and summary notes of one document do not count as independent corroboration. | cli/scenario_d.rs baseline; core/origin_ops/tests.rs::views_and_notes_of_one_document_do_not_count_as_independent | met |
| Y12 | Primary-source erratum/source currency can invalidate a prior judgment without deleting its original record. | cli/scenario_d.rs baseline (erratum -> needs_review, rev 1 kept) | met |
| Y13 | An unavailable external artifact produces `source_unavailable`, not fabricated verified bytes. | cli/reference_only.rs::a_reference_only_source_reports_source_unavailable_everywhere_it_is_read | met |
| Y14 | A source-based conclusion can be reviewed without requiring a physically executable experiment. | cli/scenario_d.rs (no inq_, only search runs) | met |

**Layered retrieval / frontier / blindspots / retrospectives**

| ID | Item | Evidence | Status |
|---|---|---|---|
| Y15 | Every supported record type yields stable `title`, `summary` and `full` views; evidence is separately opt-in. Full does not implicitly load a secret-bearing blob. | cli/milestone_b_gaps_layered.rs::every_record_type_has_stable_layered_views_and_evidence_stays_opt_in (all 19 case-record kinds, derived from `Kind`; each depth deterministic, contract-schema-valid, nested title ⊂ summary ⊂ full, unchanged by unrelated writes; unquoted retained bytes only via `evidence read`; a `classification.raise`d Artifact is a restricted stub at every depth and `evidence read` refuses it; overwriting every blob changes only integrity verdicts), ::no_depth_reads_a_restricted_blob (a same-size overwrite of the restricted bytes leaves every view at every depth byte-identical, so no depth reads them; `check` still finds it and the views then report it), ::an_overwrite_in_place_is_caught_by_the_next_show; store/read_path_hash_tests.rs (a second read of a large artifact reads none of its bytes; an in-place overwrite keeping size and mtime is caught by the next read; a restricted blob is never opened on a read path, availability from a recorded verdict or stat); cli/cli.rs::layered_read_and_brief_use_verified_scope_and_exact_bytes; cli/synopsis.rs | met (MB.06: read paths never open a restricted blob and reuse a disposable verdict keyed by file identity instead of re-hashing; promotion gates and `check` always hash) |
| Y16 | A 40-record fixture produces a significantly smaller useful compact brief than reading all full records; measure emitted bytes and task correctness, not just compression ratio. | cli/adversarial_drills.rs::drill_1_title_only_cold_start_explanatory, ::drill_1_title_only_cold_start_evaluative; cli/brief.rs::a_compact_brief_of_a_forty_record_case_halves_a_full_traversal_and_keeps_every_caveat | met: the compact brief is at most a fifth of the full traversal (14,574 vs 191,818 B; 15,557 vs 160,330 B), and the cold path finds the open gap and its question |
| Y17 | Every compact current Conclusion or Decision exposes material caveats and effective freshness independently of optional authored synopsis text. | cli/adversarial_drills.rs::drill_1_* (every current Conclusion and Decision, with and without synopses); cli/brief.rs | met |
| Y18 | A source retraction/criterion revision marks affected synopsis bound to the old subject revision `stale`; default brief never represents the old synopsis as current. | cli/adversarial_drills.rs::drill_2_stale_synopsis_after_a_source_withdrawal_explanatory, ::drill_2_stale_synopsis_after_a_threshold_change_evaluative; cli/synopsis.rs | met: both the source-withdrawal and the criterion-revision paths |
| Y19 | An `annotation.add(role=synopsis)` is attributed, source/subject-revision-bound, separately editable by new annotation and never counted as corroboration. | cli/synopsis.rs::a_real_synopsis_is_editorial_in_search_and_turns_stale_after_a_source_withdrawal | met |
| Y20 | `investigation gaps list` returns the same snapshot-bound missing/blocked/stale items as the complete unranked inventory behind `investigation next`, with stable rule IDs, deduplicated subjects and honest prerequisites. | cli/frontier.rs::frontier_is_the_complete_unranked_inventory_behind_next; ::explain_names_the_rule_and_version_for_any_gap_id | met |
| Y21 | `investigation gaps audit` discovers a missing control, a shared-origin source pair, an untested material assumption, an unknown hard criterion and an invalidated source/review from generic typed fields—without domain-specific executors. | scenario_d blindspots_reported (shared origin, invalidated source); scenario_c (assumption, hard); scenario_a (control on another build); core/blindspot/causal/tests.rs | met |
| Y22 | An audited case with no detected issue displays "no structural gap identified under checks X", never "all blindspots resolved" or "verified correct". | cli/blindspots.rs::audits_are_bounded_deterministic_pinned_and_schema_valid; core/blindspot/tests.rs::a_clean_case_reports_no_gap_under_the_named_checks_and_no_completeness | met |
| Y23 | `review.submit(kind=blindspot)` can record zero/one/many specific gaps, scope, inspected snapshot, uncertainty and exact related IDs; it never modifies a Conclusion or Decision automatically. | cli/drills_3_4.rs::drill_3_*; scenario A/C/D blindspot reviews (decision/conclusion unchanged) | met |
| Y24 | When sources/evidence change, previously recorded challenge reviews become stale where relevant; unconnected case mutations do not needlessly invalidate them. | core/freshness/tests/blindspot_review.rs::withdrawing_a_source_the_review_read_makes_it_stale_and_an_unrelated_write_does_not; scenario_c stale blindspot review | met |
| Y25 | A semantic blindspot outside the finite rules can be added as a Question/Assumption/Objection; no rule engine claims it should already have found it. | cli/drills_3_4.rs::drill_4_* ; scenario A/C/D novel gaps as Questions | met |
| Y26 | `retrospective.record` accepts useful lessons from failed, inconclusive or successful inquiries with transfer limits; allows explicit "no observed failures" without fabricated claims. | cli/drill_lesson_transfer.rs; core/retrospective_digest.rs::lessons_from_failed_inconclusive_or_successful_work_and_explicit_none_observed | met |
| Y27 | Closing a material case without a Retrospective fails with an actionable repair, while a non-material case may close with `retrospective_waived` and a reason; retrospective + close in one idempotent transaction works and preserves CAS semantics; recording-only cases remain exempt. | cli/drill_closure.rs::a_material_close_is_refused_with_a_repair_that_leads_to_one_idempotent_batch, ::a_nonmaterial_case_waives_and_a_record_case_holding_data_needs_neither; investigation-store/src/closure_drill_tests.rs | met |
| Y28 | Lessons do not silently modify method packs, prompts, agent settings, or canonical policy; restricted lessons cannot leak into public review exports. | cli/drill_lesson_transfer.rs; cli/lessons.rs::lessons_cross_cases_only_by_admission_and_explicit_consultation, ::a_restricted_lesson_is_not_revealed_to_another_case; render/restricted_lessons.rs::no_text_title_or_digest_of_a_restricted_lesson_reaches_a_lower_audience, ::the_internal_working_vault_names_the_withheld_lesson_by_id_only, ::a_public_vault_does_not_reveal_that_a_restricted_lesson_exists, ::no_export_of_a_consulting_case_names_the_restricted_lesson; cli/export_leaks.rs (W11.16) | met — the no-silent-modification half is met. Export half (MB.08, W11.16): no text, title or digest of a lesson raised to restricted reaches any planned byte of a public or internal vault, the lesson cleared for public is shown, and another case reading lessons at the default audience gets no text, key, ID, digest, count or distinct refusal for it. The working vault keeps ID-only placeholders for every audience, but what leaves the workspace is the review export, whose public copy names none of the restricted Retrospective, its admission or its raise, in any form, and no export of a consulting case names the lesson below `restricted`. Every export kind is held to the same rule by the shared leak suite |

**20.3 Neutral producer and method-pack fixtures**

| ID | Item | Evidence | Status |
|---|---|---|---|
| N1 | The exact same `producer-run.v1` schema records a synthetic benchmark, file-analysis report, simulation, and trace-capture session without core code changes. | producer_kinds.rs::four_producer_kinds_record_through_one_envelope_and_differ_only_in_data (L96); ::the_crates_hold_no_branch_on_a_fixture_producer_or_its_assertion_kinds (L377) | met |
| N2 | A standalone producer can record one Run in `record` mode with no hypotheses, Obsidian or model installed. | examples/rust-producer/tests/adapter.rs::run_finalizes_a_record_mode_run_offline (L104); investigation-recording/tests/begin.rs::begin_declares_one_run_and_returns_its_handle_protocol_limits_and_staging (L49) | met ("no Obsidian/model" rests on offline env) |
| N3 | Rust and Python/JSON producer conformance yield equivalent canonical envelopes and stable source mappings. | conformance.rs::reference_and_both_examples_pass_and_record_equal_state (L127); cases baseline/partial-evidence -> exact-acquisition-mapping, equivalent-hashes-ids | met (40 comparisons equal) |
| N4 | Begin/append/attach/finalize accept idempotent retries and recover from lost acknowledgement without duplicate runs or original acquisitions. | conformance lost-response-{begin,append,attach,finalize}, rerun-identical; conformance.rs::non_idempotent_producer_fails_the_suite (L155); recover.rs L266 | met |
| N5 | An interrupted producer returns partial/incomplete artifacts and `unknown` external effect status, never schedules rerun on recovery. | investigation-recording/tests/recover.rs::an_interrupted_producer_recovers_partial_outputs_with_unknown_execution_and_no_rerun (L179); conformance interrupted-run | met |
| N6 | Capture finalization after process failure preserves exact original error and valid partial observations; no invented overall verdict. | investigation-recording/tests/finalize.rs::a_failed_process_is_finalized_with_its_exact_error_and_what_survived (L341) | met |
| N7 | Historical or external manifest reimport is idempotent; manifest revision isn't a new trial. | investigation-store/tests/producer_run.rs::identical_content_is_one_attempt_and_a_changed_envelope_revises_it (L242); investigation-recording/tests/attempt_identity.rs::a_changed_envelope_keeps_a_terminal_status (L226) | met |
| N8 | Send position 3 when 2 is missing, retry an accepted item with changed bytes, race the last attachment with sealing, and interrupt between seal and canonical publication. Every acknowledged item survives at its position; after staging retirement an identical retry recovers its receipt and a late item cannot alter the manifest. | investigation-recording/tests/late.rs::after_staging_is_retired_an_identical_retry_recovers_its_receipt_and_a_late_item_changes_nothing (L248); late.rs::racing_the_last_attachment_with_sealing_includes_it_or_refuses_it_never_loses_it (L175); append.rs L151,L173; recover.rs L314 (skips silently if permissions not enforced, e.g. root) | met |
| N9 | Unknown source schema or namespaced metadata stays opaque with usable diagnostic; unsupported source data never silently maps to false facts. | investigation-store/tests/ingest.rs::unknown_envelope_version_is_retained_opaque_with_a_diagnostic (L147); conformance partial-evidence -> namespaced-metadata | met |
| N10 | Core compilation/run tests pass with zero installed producers, executors, task trackers, or environment credentials. | .github/workflows/check.yml offline job (scripts/offline-job.sh: unshare --net, env -i, minimal PATH) ; local just check does not enforce, just offline does. (MB proof suite step also enforces) | met: the proof runs all 106 test executables with a cleared environment, PATH holding only python3 (and, since bn-1znz, openssl for the release-trial seal) and no network; CI has an equivalent offline job |
| N11 | A new declarative method pack can add a guidance card and custom optional fields without modifying core code. | pack_extensions.rs::a_third_party_pack_adds_a_card_and_typed_fields_that_survive_its_removal (L161); research_packs.rs::all_three_packs_load_with_the_unchanged_core_and_none_is_a_default (L189) | met (no source-scan guard for "no core change") |
| N12 | A method pack can *advise* a blindspot review or require one at a declared consequential gate only through versioned schema-bound policy; no pack runs a model, scanner or command to conduct that review. | pack_policy.rs::a_pinned_pack_gates_decision_acceptance_and_every_gate_records_its_policy (L297); investigation-core/tests/method_pack_safety.rs::pack_loading_resolving_policy_and_rendering_sources_cannot_spawn_or_reach_the_network (L456) | met (advise only via guidance card) |
| N13 | Method pack cannot create executable hooks, replace core provenance rules, grant execution permission or alter historical case policy by updating on disk. | cli method_pack_safety.rs::hostile_packs_are_refused_at_adoption_and_change_nothing (L330); ::updating_a_pack_file_on_disk_never_changes_an_adopted_pack_or_its_policy (L473) | met |
| N14 | An uninstalled/unknown method pack does not prevent valid generic recording, inspection or export. | cli method_pack_safety.rs::an_unknown_or_missing_pack_never_blocks_generic_recording_inspection_or_guidance (L521); investigation-render/tests/method_packs.rs::a_case_with_an_unavailable_pinned_pack_still_renders (L14) | met (export only as vault render) |


## Build-rule invariants

| Invariant | Witness on this build |
| --- | --- |
| Evidence is not a verdict | Every evidence read is labelled `untrusted_evidence` (first-use successor, Scenario C, Milestone A walk). A producer's reported pass promotes nothing (`producer_run.rs::exit_code_zero_and_a_reported_pass_set_no_validity_and_promote_nothing`). Blindspot reviews in A, C and D leave the reviewed conclusion or decision byte-identical. |
| An invalid experiment is not a negative result | Scenario A keeps the unmapped-clock run invalid and refuses the incompatible-build candidate. Scenario B gates a zero difference under broken instrumentation as inconclusive. `absence_gate` tests and `milestone_b_gaps_explanatory.rs` show a failed or a blocked Run refused as negative evidence through the CLI (X14). |
| A late revision invalidates stale reviews | Scenario C: the criterion change leaves the validation review and the blindspot review stale, and the digest lists both. In Scenario D, the erratum moves the earlier judgment to `needs_review`. `freshness.rs` traces a withdrawal through every layer. |
| Repeated formatting of one source is not independent confirmation | Scenario D: three acquisitions, one known origin, zero independent pairs, and the audit reports the shared origin. |
| Losing a response must not duplicate a commit | Conformance lost-response cases for all three producers. `receipt KEY` in the first-use path returns the original IDs. The closure drill's crash model retries to the same IDs. |
| Missing bytes remain missing | `reference_only.rs` reports `source_unavailable` everywhere. Interrupted and failed producers keep their partial outputs with missing positions named (`recover.rs`, `finalize.rs`, conformance `missing-attachments`). |

## Known limitations and findings

1. **Resolved: Obsidian named in default surfaces.** The `init` help line, the `--no-vault` help and the comment in a fresh `investigation.toml` used to name Obsidian. They now say "an optional Markdown vault" and "do not open or sync it as a notes vault" (lead commit `ff05dc1`, CLI goldens regenerated). The proof's neutrality scan then allowed no named tool, and it passed. The `obsidian` subcommand (W12.09) later added the one named-tool allowance, limited to its own line of root help; see X3.
2. **Resolved by W10.27 (`b897f1a`, bn-1nk1): resolving a question with its validated answer marked that answer `needs_review`.** Under freshness rules version 7, a question's resolution evidence is no longer a material revision for the conclusion that the resolution cites. The Scenario D conclusion and its review now read `validated / current`, the audit no longer reports `promoted.basis_not_current`, and Scenario D now fails if it does. By design, a hypothesis under the resolved question that the answer does not rest on still goes `needs_review`; bn-3lhs tracks whether to keep that. Renderer v18 also fills the Scenario D Overview Sources section.
3. **Resolved (bn-dem8): audit references could not be copied into a review as they are.** A finding such as `promoted.basis_not_current` gives the revision the basis read, and one finding can list two revisions of a record. Copying its `related_refs` into `gap_dispositions` was refused with `REVISION_CONFLICT` or "Supply one revision per record". A disposition now accepts the references its finding lists as given, and requires the current revision of each such active record in `read_set`. Scenario D copies them verbatim (`blindspot_review/tests.rs::a_disposition_accepts_its_findings_related_refs_as_given`).
4. A second review from the same undeclared actor family raises the advisory `review.promoted_single_dependence_group`. Scenario A asserts this.
5. The golden vault workspaces (`fixtures/vault-goldens/`) predate the new W10 steps. Rebuilding them would change every ID. The proof renders the four new workspaces live instead.
6. After the §20.1 gap work (MB.02 X11/X14/X21, MB.03 X18/X27/X30, MB.04 X12/Y8, MB.05 and MB.06 Y15), every §20.1 and §20.3 item is met. Y28's export half was the last: MB.08 showed that no text, title or digest of a restricted lesson reaches a public or internal vault or another case's lesson read, but the working vault names withheld records by ID through placeholders, while §16.3 says the existence of an omission needs audience permission. The review export drops them, and W11.16 un-ignored render/restricted_lessons.rs::a_public_vault_does_not_reveal_that_a_restricted_lesson_exists against it. MB.02 fixed run notes that dropped claimed producer times and added a Closure section to the case Overview (renderer v19); MB.06 stopped read paths from opening restricted blobs and from re-hashing unchanged blobs on every read.
7. **Most §10.5 latency targets are missed.** §10.5 calls them engineering targets, so they do not block this milestone. The top-level goal bn-9muo (PERF.01–05) tracks them. The W05b.15 baseline ([2026-11-23](../notes/bench/2026-11-23-baseline.json), run with `just bench`) set targets of 250 ms p95 for warm reads and 150 ms for one-operation mutations, and missed 8 of them:

   | Fixture | Measurement | p95 | Target |
   | --- | --- | ---: | ---: |
   | Sparse choice (1,000 × 200) | `brief` | 2,318 ms | 250 ms |
   | Sparse choice | `next` (top three) | 2,070 ms | 250 ms |
   | Sparse choice | `frontier` first page | 708 ms | 250 ms |
   | Sparse choice | group drill-down first page | 736 ms | 250 ms |
   | Large | `brief` | 17,617 ms | 250 ms |
   | Large | `next` (top three) | 2,021 ms | 250 ms |
   | Large | `frontier` first page | 1,296 ms | 250 ms |
   | Large | one-operation `record` | 413 ms | 150 ms |

   W08.19, which merged after the baseline, reduced the large brief to about 2.1 s and the large vault render from 205 s to about 4 s. The vault render has no target.

   **Re-measured with bn-9muo (2026-11-24).** [Main at 0c5d1803](../notes/bench/2026-11-24-main.json) was measured at load 33 to 75. [Main with the bn-9muo changes](../notes/bench/2026-11-24-baseline.json) was measured at load 8 to 13. The two reports ran at different loads, so the fair comparison is the [alternating A/B](../notes/bench/2026-11-24-ab.json) of the two binaries at one load (7.5 to 12.7, 12 samples each). All A/B outputs were byte-identical.

   The bn-9muo changes remove four reads that scanned the whole snapshot once per record, and one catalog build per gap:
   - Classification changes, the Artifacts that share an acquisition, selector attestations and the submitted Reviews of a subject are now indexed once per snapshot. Each index is dropped when the history changes.
   - `frontier` and `blindspots` build the operation catalog once.
   - `brief` frees its gap inventory on another thread, as `next` and `frontier` already did.

   | Fixture | Measurement | Main p95 (A/B) | bn-9muo p95 (A/B) | Bench p95 | Status |
   | --- | --- | ---: | ---: | ---: | --- |
   | Large | `brief` | 1,535 ms | 515 ms | 533 ms | Improved, missed |
   | Large | `next` (top three) | 250 ms | 285 ms (p50 241, unchanged) | 255 ms | At the target, unchanged by bn-9muo |
   | Large | `frontier` first page | 351 ms | 249 ms | 262 ms | Improved, at the target |
   | Large | one-operation `record` | — | — | 102 ms | Met |
   | Sparse choice | `brief` | 502 ms | 400 ms | 370 ms | Improved, missed |
   | Sparse choice | `next` (top three) | 328 ms | 306 ms | 321 ms | Missed, unchanged by bn-9muo |
   | Sparse choice | `frontier` first page | 504 ms | 299 ms | 306 ms | Improved, missed |
   | Sparse choice | group drill-down first page | — | — | 309 ms | Improved, missed |
   | Sparse choice | one-operation `record` | — | — | 32 ms | Met |

   Where the remaining time goes, from frame-pointer profiles of the main thread:
   - *Every case read* replays the journal: about 150 ms for a large `show`. Most of that is decoding events and building the per-case `FreshnessIndex` for every record, even when the read shows one record.
   - *Large `next`* spends about 33% of its main-thread time in replay, 37% enumerating gaps (half of that is `FreshnessIndex::build`) and 19% ranking.
   - *Sparse `next` and `frontier`* enumerate 199,000 gaps before they rank or page them.
   - *`brief`* also computes the effective state and projection of every Observation and Comparison. It needs them to report the complete size (`complete_read_argv`), which is part of the brief's contract.

   Closing these gaps needs a lazily computed freshness index or an incremental gap inventory. Either is a design change, not a hot-path fix, and is left to a follow-up.

   The two other leads in bn-9muo are resolved on main. The `pareto` phase of `next` takes 0.5 ms (60 ms in the baseline). A render after one mutation is within 0.2 s of an unchanged render (about 2 s slower in the baseline). Streaming import with bounded memory is covered by the streaming ingest tests, not timed by `just bench`.
8. **First-use time target missed.** See above and the dispositions below.
9. **Resolved by bn-6vlm: `start` without `--actor` cost a refused call.** In the first-use re-run, this was the most common extra call before a receipt. `init DIR --actor ACTOR` now records a machine-local actor that a write without any other actor falls back to, and each receipt that uses it says so. The first `init` example in help and `onboard` carries `--actor`. A re-run with the same protocol reached a receipt within three calls in 8/12 assignments, against 2/12 here, with no actor refusals. See [first-use.md](first-use.md#actor-named-once-bn-6vlm).
10. **Resolved by renderer v27 (bn-bn1m): the Overview listed one source at two revisions.** From renderer v18, the Scenario D Overview Sources section listed some sources twice: at the revision the answer read and at the older one its Artifact was acquired from. Each Source and Artifact is now listed once, at the latest revision read, with `, also revision N` for the earlier one (`vault_fixtures.rs::an_overview_lists_each_source_and_artifact_once`).

## Reviewer dispositions

These are the dispositions of the lead (investigation-dev), acting as tech lead for this milestone. The project owner can override them.

- **W05b.17 time target (missed):** revised 64.9 s vs current 61.1 s mean investigator+successor (ratio 1.06; 5/12 pairs faster); successor answer rate 9/12 vs 11/12.
  - Disposition: accepted as a non-blocking miss for Milestone B. The primary first-use gains were achieved (receipt within 3 calls 6/12 vs 0/12; source-linked handoff 5/12 vs 0/12) with no unsupported claims in either arm. Wall time is dominated by investigators recording until their budget ends, not by CLI latency. The successor regression is attributed to successors reading raw `state/` files; W05b.18 addressed that (workspace README pointer, toml header).
  - Condition: the W05b.18 changes must be measured. If this proof re-ran the study, cite its numbers here. If not, a re-run is required before Milestone C sign-off.
  - **Re-run numbers (this proof):** the revised arm was re-run on the proof build with the same protocol, cases, seed, models and budgets. Successor answer rate 10/12 (recorded revised 9/12, current 11/12). Successor used the CLI 7/12 (recorded 4/12). Successor budget exhaustion 1/12 (recorded 2/12). Source-linked handoff 4/12 (recorded 5/12). Receipt within 3 calls of first contact 2/12 (recorded 6/12; persisted receipts 8/12 in both). Unsupported claims 0/12. Mean investigator-plus-successor wall time 73.8 s (recorded 64.9 s revised, 61.1 s current). The re-run is unpaired, one run per cell. It suggests the successor fix helped. The receipt-within-three and time measures did not improve; the most common extra call was a `start` refused for a missing `--actor`. [Re-run results](../training/first-use/rerun-mb/results.json)
  - Lead re-assessment: the re-run does not confirm the receipt-within-three gain (2/12 vs 6/12 recorded) and wall time rose (73.8 s); the miss remains non-blocking for Milestone B because persisted receipts (8/12), source-linked handoff (4/12) and zero unsupported claims held and the main extra call is an actionable `--actor` refusal (bn-6vlm), but this disposition now rests on weaker evidence than when it was written and is explicitly flagged for the project owner.
- **record-mode closure exemption:** today a `record` case is exempt from the retrospective requirement only while it is non-material; a record case with a failed or invalid Run requires one. Plan §17.7 ("record mode remains exempt") and §10 ("record-mode data-only sessions are exempt") read differently.
  - Disposition: keep the current, stricter behaviour for Milestone B (it fails safe), and flag it for the project owner's decision.
- **artifact.withdraw guardrail (bn-6fpb):** blocked by the v1 schema freeze (adding a value to the frozen GuardedOperation enum). Moved out of the milestone pending the owner's schema-evolution decision. Mitigation: an unguarded artifact withdrawal is visible, since dependents go needs_review.

Both findings this proof raised for disposition are resolved: Known limitations 1 and 2.

### Owner decisions (2026-11-24)

The project owner decided the items above. Nothing here is still waiting for the owner.

- **W05b.17 first-use miss:** the hosted-agent arm supersedes it. That arm is Claude Code with Haiku, preregistered in `training/first-use/hosted/`, and it met all five targets in run 1. The local-model miss stays in the release notes as a disclosed limitation. The hosted arm is one run per cell with an unpinned hosted model.
- **record-mode closure exemption:** the stricter behaviour ships. A `record` case is exempt from the retrospective only while it is non-material. A record case with a failed or invalid Run requires one. §17.7 is read narrowly, as the data-only sessions of §10.
- **artifact.withdraw guardrail (bn-6fpb):** additive values are allowed in the frozen v1 input enums that ADR 0007 lists as open. bn-6fpb added `artifact.withdraw` and `artifact.expire` on that basis.
- **three-call receipt window (C3, bn-gef3):** the frozen target stays. The release notes disclose that the window partly measures how many calls an agent spends finding the commands. A help-only agent spends at least one, so it has less room for mistakes than the docs arm.
- **help-only learning from `docs agents`:** this counts as learning from `--help` alone for W17, because the page ships in the executable and `--help` points to it. In the hosted help-only arm, 11 of 12 agents read it at call 3.
