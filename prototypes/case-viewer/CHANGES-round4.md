# Round 4: the summary in three groups, and the evaluative case

The owner's round-3 page is the base. This round changes the summary view and
the derivations it needs. Record screens of the explanatory case are unchanged:
the embedded `records` JSON is identical to round 3. The other changes are the
`sections` JSON, which gains empty option, criterion and comparison groups that
do not render, and new labels in `STATUS`, which the Status key lists.

## The summary

The summary has three groups. Inside a group the gaps are small. Between
groups there is a large gap and a rule. Labels sit above their content on the
summary only. Record screens keep the label | content columns.

1. **The answer.** The question, then the current conclusion or decision in a
   card. The caveat is inside the card as "But:". For the explanatory case it
   is the brief's `material_caveat.value`, with a link to the recorded
   contradiction. For the evaluative case it is the caveat's `reason` and each
   condition, with a link to the criterion it names. The derived remark sits
   under the question in small type.
2. **How far to trust it.** These lines show only when the case has data for
   them.
   - Tests: the tally as a strip of badges.
   - Comparisons it weighed: the decision's comparisons, counted by their
     recorded `outcome`.
   - Set aside: the records the case set aside, counted by recorded status.
     These are explanations whose state starts with `rejected`, and rejected
     or superseded conclusions, decisions and options. The evaluative case
     also lists the options the decision compared but did not choose, with
     their recorded status (still `eligible`).
   - Reviews, in time order: every review whose `subject_ref` is the answer
     or a record that the answer replaced, ordered by acceptance sequence.
     Each review shows its kind and its verdict. A sentence such as
     "Validated, then challenged twice." sums up the answer's own reviews. It
     is marked derived: "challenged" means a blindspot review with the
     verdict `gaps_identified`, and the product does not state that word.
   - Accepted although: for a decision, the product's own
     `challenges.accepted_over` (hard criteria met only on conditions,
     uncertain comparisons and open objections).
   - Assumptions it rests on: each assumption with its recorded state, for
     example `challenged`.
3. **What is still open.** One list in three tiers. Each record appears once.
   - `next`'s ranked items, in `next`'s order. Each item has its gap status.
     If the gap is about a blocked or failed test, the test's badge is shown
     too.
   - "Also blocked": blocked or unusable items that `next` does not rank. For
     the explanatory case this is the invalid manual reading. `next` reports it
     under "Not ranked (blocked_by_quality)". For the evaluative case these are
     the failed and the blocked test. Each item has its own badge and the
     badge of its gap.
   - The stop-or-defer option, when `next` gives one. It links to the Next
     steps screen, where its commands are.

The old "Blocked or unusable" and "Next step" lines are now this one list.

## What assumed an explanatory case, and how it was generalized

| Assumption | Now |
|---|---|
| The answer is a conclusion (`concl`). | The answer is every current conclusion and every current decision (a `dec` that is not superseded, rejected, retracted or withdrawn). The card label names the kind ("Current decision"). |
| The question is the case objective. | When every answer has the same `question_ref`, the summary shows that question's wording and links to it. Otherwise it shows the case objective. |
| The remark "nothing links the conclusion to a question". | It is shown only when an answer has no `question_ref`. If the question an answer names is still `open`, the remark says that instead. |
| `material_caveat` has `value`. | The summary also reads `reason` and `conditions[]`, which name criteria. |
| "Ruled out" means hypotheses. | Explanations, conclusions, decisions and options are each counted by recorded status, and so are compared options that were not chosen. |
| Reviews are of the conclusion. | The summary reads reviews of the answer and of the records it replaced: `supersedes`, and incoming `successor_ref`. |
| Records are only case, q, hyp, concl, assess, obs, run, inq, src, art, rev, retro and ann. | `dec`, `opt`, `crit`, `cmp` and `asm` have titles, badges and screens of their own. The new `STATUS` labels are accepted, conditional, eligible, challenged, meets, partially meets, fails, hard and soft. A comparison's title is "option — criterion: outcome". `KIND_NAME` gains Criterion, Assumption and Objection. |
| Sections are "Conclusions" and "Explanations". | A case with decisions and no conclusions names the first section "Decisions" and lists current and superseded decisions in it. A case with options and no hypotheses names the second section "Options", with options, criteria, assumptions, objections, and the comparisons collapsed. |
| Gap wording covers the explanatory rules. | `plain_gap()` has plain wording for `decision.accepted_with_unresolved_hard_cell`, `decision.hard_criterion_cell_unknown`, `decision.option_criterion_cell_missing` and `review.stale_read_set`. The decision effect `could_flip_choice` reads "could change which option is chosen". |

These still assume an explanatory case, and this round did not change them:
the "Words used here and in the product" table on the Status key screen lists
only explanatory terms, and the round-1 `page` variant has no evaluative
screens.

## Files

- `variant-a.html` from `dump.json`, and `evaluative-a.html` with its own dump
  `evaluative-dump.json`, in the session scratchpad's `viewer/` folder.
- Screenshots `A4-*` (explanatory) and `E4-*` (evaluative) in `viewer/shots/`.
  Each case has the summary and one detail screen (the failed camera test, and
  the current decision), at 1280 and 400 px, in light and dark.
