# ADR 0031 – `next` leads a case from its conclusion to its close

Accepted with bn-2p6n, 2026-12-01. Carries the v3 rule-version bump that bn-1kgm asked for. Follows the version discipline of ADR 0023 and the order of ADR 0028 item 8. [Steps](../../crates/investigation-core/src/finishing.rs) · [Gaps](../../crates/investigation-core/src/gap_rules.rs) · [Ranking](../../crates/investigation-core/src/next_rank.rs) · [Explanations](../../crates/investigation-core/src/gap_explain.rs) · [CLI](../../crates/investigation-cli/src/next.rs)

**Problem.** Once a conclusion was recorded, `next` went quiet. On the pool case of bn-3n92 it printed only its counts, although the answer was a candidate nobody had reviewed, the question was open, a rival was still proposed and the case was not closed. Closing took six more commands, and an agent had to know each one and its order from the help text. The draft banner of ADR 0028 (bn-hs4l) needs the same list, in the same order, as data.

**Decision.**

1. *One module computes the finishing steps.* `investigation_core::finishing` reads the case's current records and returns `FinishingSteps`. It derives the answer's account (what it confirms, rules out and leaves open) from `investigation_view::account`, so `investigation-core` now depends on `investigation-view` (the boundary script allows it). The steps are, in the order of the work:

   | # | Step (`step`) | Gap rule | Command |
   |---|---|---|---|
   | 1 | `reasoning_missing` | `conclusion.no_recorded_reasoning` | `assessment add H --relation supports …` |
   | 2 | `alternative_open` | `conclusion.rivals_unaddressed` | `conclusion amend C --confirms … --rules-out …` |
   | 2 | `alternative_open` | `hypothesis.contradicted_still_live` | `hypothesis dispose H --lifecycle rejected_within_scope --evidence …` |
   | 3 | `change_condition_missing` | `conclusion.nothing_would_change_it` | `conclusion amend C --would-change …` |
   | 4 | `answer_needs_review` | `freshness.needs_review`, `conclusion.disputed` (existing) | `review submit` |
   | 5 | `hard_criterion_unknown` | `decision.accepted_with_unresolved_hard_cell` (existing) | the existing gap's command |
   | 5 | `hard_criterion_unknown` | `decision.hard_criterion_cell_unknown`, `decision.hard_criterion_cell_missing` (existing), for a proposed decision on a question where a hard criterion is unknown for every option (bn-hs4l) | `comparison revise CMP --outcome OUTCOME …` or `option compare OPT --criterion CRIT --outcome OUTCOME …`, one per option |
   | 6 | `answer_not_reviewed` | `conclusion.candidate_not_in_review`, `conclusion.review_ready_not_validated`, `decision.proposed_not_accepted` | request review, `review submit`, `conclusion validate` / `decision accept` |
   | 7 | `question_open` | `question.answer_recorded_but_open` | `question resolve Q --answer … --evidence C` |
   | 8 | `retrospective_missing` | `case.ready_to_close_without_retrospective` | `retrospective draft`, `retrospective record …` |
   | 9 | `case_not_closed` | `case.answered_not_closed` | `case close --outcome answered\|chosen …` |

   Every command names the case's real IDs. What only the agent can supply is a placeholder (`TEXT`, `WHY`, `VERDICT`, `ISOLATION`, `NAME`, `DISPOSITION`), listed in the command's `fill`. `REV_ID` and `RETRO_ID` stand for the record the previous command creates; once it exists, the step names it (`conclusion validate C --review rev-…`, `case close … --retrospective-ref retro-…`). `conclusion amend` repeats the lists the answer already names, because each flag replaces its list.

2. *A step that can be taken now is a gap; one that waits is not.* A step is `ready` unless it waits for an earlier step (`waits_for`) or for an open inquiry (`open_inquiry_refs`). Only ready steps become gaps, so `gaps audit` and `next` never offer a step whose command would be refused or undone. The waits:
   - The review (6) waits for an open alternative (2) or a needed review (4) on its answer, because either would change what the review read. It does not wait for missing reasoning (1) or a missing change condition (3): those are advice on the answer's content, and declining them locks nothing. A candidate with no caveat is first asked for one, which `conclusion request-review` requires.
   - A question (7) waits until an answer that addresses it is validated or accepted, and while an inquiry is open on it.
   - The retrospective (8) waits for every question to be resolved and every inquiry to end. It is asked only when `case close` would require it (the case records material work and has no current retrospective).
   - The close (9) waits for every answer to be reviewed, every question to be resolved, the retrospective and every inquiry.
   - A validated conclusion is not asked for reasoning (1), to name its rivals (2, `conclusion.rivals_unaddressed`) or for a change condition (3): amending it would undo the validation. A rival every current assessment contradicts is still disposed of on its own (`hypothesis.contradicted_still_live`).
   - `hypothesis.contradicted_still_live` fires only for a hypothesis that no answer leaves unaddressed, so a rival is named once: first by the conclusion that should name it, then, once named, by its own disposition.

   No step fires before a conclusion or decision is live, and none fires once the case is closed. An answer on question A does not lead to the close while question B still has an open inquiry; B's question step names that inquiry.

3. *Finishing gaps rank after every other gap.* `RankKey` gains a component after preservation: 0 for every other rule, the step number for a finishing rule. So an investigative gap (for example `hypothesis.no_assessment`) always comes first, and finishing gaps follow in the order of the work. A finishing gap's status is `ready_to_analyze`, its `decision_effect` is `context_only`, and it never triggers `stop_or_defer`.

4. *The output.* `next --format json` gains an optional `finishing` object (absent when there are no steps): `schema_version` (`inv.finishing.v1`), `rule_version`, `case_id`, `status` (`no_answer`, `draft` or `final`), `answer_refs` and `steps`. Each step has `position` (1-based), `step`, `rule_id`, `ready`, `gap_id` and `gap_status` (when ready), `waits_for`, `open_inquiry_refs`, `subject_refs`, `summary` and `commands`. Each command has `args` (the words after `--workspace` and `--case`; core computes these), `argv` (the whole command line from `investigation` on, which the CLI adds, like every other `argv` in its output), `fill` and `purpose`. A recommendation for a finishing gap carries `finishing_step` (its position) and `commands`. The text output prints each command as a `Run:` line under the recommendation and the whole list as a `Finishing:` block before the counts. A batch receipt's closing `Next:` line names the first ready step and its first command; its JSON carries that step as `next_finishing_step`. The brief keeps its byte budget: it names a finishing step only when one leads, and then only that one (`remaining_recommendations` counts the rest). It leaves out a recommendation that names a record its default audience may not see, as `show` does (ADR 0029 item 3); a disposition step on a restricted rival would otherwise name it.

5. *One version bump, applied once (ADR 0023).* `GAP_RULE_VERSION` becomes `slice-gaps.v3` and `NEXT_RULE_VERSION` becomes `slice-next.v3`. The extension flag `inv.closure_ready` no longer triggers `case.ready_to_close_without_retrospective`; the finishing path does. Its rule ID stays, so the blindspot checks that adopt it move to their v2: seed `case.ready_to_close_without_retrospective` and evaluative `case.material_closure_without_current_retrospective`. The check-set digest changes with the rule version, so the fixtures that hold blindspot reviews were rebuilt once.

**Consequences.**

- The pool case is led from its conclusion to its close by six `next` calls, each naming exactly one step (`crates/investigation-cli/tests/finishing_steps.rs`).
- Every golden that prints a rule version or a gap list of an answered case changed once, in one commit. The check-set digest changed, so the four scenario workspaces were rebuilt (`scripts/vault-goldens.py --rebuild-workspaces`): their record IDs and dates are new, and the report goldens, viewer-map fixtures, `export_reports.rs` and the walkthroughs' pinned head hashes follow. The demo case IDs are derived and did not change.
- The vault renderer is `inv.vault-renderer.v33` (no new layout).
- Method packs may trigger on the finishing rules (`GAP_RULE_TRIGGERS`).
- `investigation-view`'s plain gap wording (`names.rs`) gains the new rules.
- The draft banner (bn-hs4l) reads `finishing.steps` and needs no rules of its own. It added one case to step 5 (2026-12-02): a proposed decision on a question where a hard criterion is unknown for every option is held up by that criterion, as ADR 0028 item 8 lists it. The step maps the existing cell gaps, so the gap inventory and `slice-gaps.v3` do not change, and the decision's acceptance does not wait for it: a choice may be accepted on conditions, and an accepted one keeps its own step.
