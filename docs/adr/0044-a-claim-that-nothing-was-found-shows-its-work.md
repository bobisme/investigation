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
