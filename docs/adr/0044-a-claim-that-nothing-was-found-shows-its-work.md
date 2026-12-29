# ADR 0044 – A claim that nothing was found shows its work

Accepted with bn-qjv7, 2026-12-28. Builds on the absence gate of plan §6.4 and §17.2. [Gate](../../crates/investigation-core/src/absence_gate.rs) · [Words, warnings and commands](../../crates/investigation-cli/src/nothing_found.rs) · [CLI test](../../crates/investigation-cli/tests/nothing_found.rs)

**Problem.** In a pen test trial, one conclusion said "No security fault was found in sign-in, sessions, roles, jobs, job documents or web pages within the tests run". It passed `report check`. The case held no word on what a fault would have looked like, no result showing that those tests could find one, and no list of what was left out. The core already had a gate for such a claim (`claim_form: absence` over an assessment with an `absence` block), but only through JSON, and only at promotion of a claim marked by hand. Its standard, a minimum window, a sample count or a logged search, fits a measurement and a literature search. It did not fit "we tried it and it was refused".

**Decision.**

1. *Four parts, in fields that exist.* No schema changes.

   | Part | Field of the assessment | Flag of `assessment add` |
   |---|---|---|
   | What a hit would have looked like | `absence.expected_signal` | `--looked-for TEXT` |
   | What was tried | `evidence_refs` | `--evidence ID` |
   | A result that shows the test could succeed, or why none was possible | `absence.opportunity.refs`, or `absence.justified_equivalent` | `--control OBS_ID`, or `--no-control TEXT` |
   | What was not covered | `absence.detection_limit` | `--not-covered TEXT` |

   The conclusion takes `--claim-form absence` and rests on that assessment. `conclusion amend` takes the same flag, with `none` to remove it. The flags ask for every part at once, so a missing one is a usage error. The JSON form still records any absence, complete or not.

2. *A control is an opportunity record that is not an attempt.* The opportunity says what would have shown the signal. A result where the same test did show it is direct evidence of that. `absence-gate.v2` reads an Observation in `opportunity.refs` that is not in `evidence_refs` as a control, and accepts it in place of a window, a count or a search log. It needs at least one attempt in the evidence, and no attempt may be retracted or rest on a failed Run. With no `opportunity`, `justified_equivalent` beside at least one attempt meets the requirement too: v1 already read that field as the substitute for a control judgement. An invalid or partly valid control or attempt still fails, and no stated reason overrides it.

3. *Who reads it.* The write receipt warns. `report draft` prints the four parts and quotes the control first. `report check` refuses when the case lacks a part, and when the report does not say each part (an attempt and the control by ID, the texts by at least half of the words they add to the claim).

4. *Inconclusive, not clean.* A claim whose basis does not hold reads as inconclusive. The report may keep it by calling it "inconclusive" in a paragraph that cites it. What was not tried is "not tested", and is no claim at all.

5. *Unmarked wording.* A conclusion with no `claim_form` whose first sentence leads with "no X was found", "nothing was found", "no evidence of X", "we found no X" or "the tests found no X" is treated as such a claim: the receipt gives the two commands that mark it, and `report check` refuses with the same commands. The match is narrow because it refuses. On copies of the 115 Flint cases (182 conclusions, 187 statements over all revisions) it matches none. Four of those statements do hold a claim of this kind: three in a later sentence ("No other lever at 5% or more ... was found"), and one as "No regression."

6. *The tool does not judge enough.* Each of these places says that the parts are there, and that the tool cannot judge whether the testing was enough.

**Effects.** `absence-gate.v2` accepts all that v1 accepts. An existing assessment or comparison that names a separate Observation as its opportunity with no window or count, or that gives only a justified equivalent, was inconclusive and can now hold; a comparison of that kind then counts for `decision.accept`. The equivalence rules are unchanged and keep `absence-gate.v1` in their stored evaluations. `source.absence_basis_incomplete` and `source.absence_without_search_log` are v2, so the check-set digest changes and an earlier audit review reads as made under another check set. `report check` can refuse a report it passed before, when it is checked again. A submitted report is not read again and stays as it is.

**Rejected.**

- *A new `control_refs` field on `absence`.* It would tell a control from another opportunity record without the rule of item 2. It is the smallest addition if that rule proves too loose. The existing format carries the claim, so it is not needed now.
- *An "area" record.* One claim per area is guidance. A record type for it would be a taxonomy the tool cannot check.
- *A match anywhere in the statement or in the report's prose.* It would match later sentences of performance conclusions whose main claim is another one, where marking the whole conclusion would be wrong.

**Limits.** An empty gesture can pass: a control that shows something else, or a "not covered" that says little. The gate checks that the records exist, are valid and are not the attempts. It does not check that the control ran the same test. A claim worded another way ("sign-in is secure") is not matched. A review reads those.

## Addendum: a part that says so warns (bn-28gm, 2026-12-28)

**Problem.** The match of item 5 finds none of the real claims in the Flint cases. They stand in a later sentence ("No small change found; left unchanged"), are bare ("No regression."), or name no search ("no remaining lever ... reaches 5%"). Two of the five first listed were later shown wrong or out of date.

**Decision.** A second reading covers every clause of the statement and only warns. The refusing match is unchanged. [Code and word lists](../../crates/investigation-cli/src/empty_search.rs)

- The receipt of an added or amended conclusion quotes the clause, asks what was tried and whether it could have shown the thing, and gives two commands: a caveat `Tried: ... Not tried: ...`, or a conclusion of its own with `--claim-form absence`. `report check` gives the same as a warning, once per cited conclusion.
- A caveat that starts with "Tried:" or "Not tried:" and says something settles the warning, in the receipt, in `report check` and for later amendments. The suggested text with its capitals not filled in does not, nor does any other caveat. The tool does not judge what the caveat says: "Tried: a bit" settles it too.
- There is no warning when the conclusion has a `claim_form`, when it rests on an assessment whose absence basis is complete, or when the match of item 5 already refuses it. A review, which changes only the status, does not repeat it.

**Where the line is.**

| In | Out |
|---|---|
| "No X was found", in any clause | The same as a cause, a condition or a behaviour: "because no row was found", "no row is found in the first shard" |
| No thing one searches for qualifies: "no lever reaches 5%", "offers no cut" | No member of a list that was measured: "no workload rises by more than 0.04%", "none of the three variants paid" |
| "No regression", "did not regress", "did not reproduce" | The same with its bound: "no regression past 0.04%" |
| A test did not show an effect: "no measurable gain", "did not show a repeatable improvement" | A null result or a design property: "saves instructions but no cycles", "with no semantic change", "fuel is unchanged" |

A search has no visible end, so the reader needs to know what was tried. A list measured in full, or a stated bound, already says it. Measured values alone do not: a p99 of 250 ms on both sides can be the top of the histogram. The last kind on the right often is a real claim that a comparison came up empty. The same words state a property of the design, and nothing in them tells the two apart, so it stays out.

**Measured**, by reading each match.

| Statements | Would warn | Real claims | False alarms |
|---|---|---|---|
| Flint, 187 in 182 conclusions; the lists were made from these | 18 | 17 | 1 |
| Another project's casebook, 46 | 1 | 1 | 0 |
| Trial runs, 2,009, less two copies of Flint claims | 19 | 18 | 1 |

All five first listed claims are found. "X did not regress" with its measured values beside it counts as real here. Counted as an ordinary fact instead, the real claims are 14 of 18 in Flint and 9 of 19 in the trial runs, where nine come from one scenario that many agents answered. Three rules changed after a first look at the last two sets (a bound also exempts "shows no X", a phrase of scope may stand before "no" without a comma, the searcher must be the subject), so those sets are not wholly unseen.

**Limits.** Of the 115 unmatched Flint statements with "no", "none", "not", "nothing" or "without", five hold a claim that is missed for its wording ("so no single change closes it", "no variant meets the bar", "without a material instruction change elsewhere", "the best edit found saves 2%", "did not improve both target workloads consistently"), and seven more hold a null result that is out by the rule above. The words are English lists. A caveat that answers the question in other words does not settle the warning, so a later amendment is warned of again. One that starts the right way settles it whatever it says, and for the whole statement, also for a claim of this kind added to it later. A review reads those.
