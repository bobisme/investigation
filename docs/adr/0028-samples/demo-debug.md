# Why does the synthetic lookup stall?

**Draft.** 6 steps stand between this and a final answer:
1. Answers 1 and 2 have no recorded reasoning: no assessment weighs the evidence for their explanation.
2. One alternative is still open: Scheduler delay alone accounts for the connection-hold overshoot.
3. Answer 2 has not been reviewed.
4. 2 questions are still open.
5. No retrospective is recorded.
6. The case is not closed.

Next step: assess the evidence for the confirmed explanation. `investigation --case case-ykn next` prints the command.

## Answer 1

**Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.** Validated: a review accepted it on the recorded evidence. Reviewed once, in a separate session that saw the answer and shares its captures.
- Answers: Which factor explains the connection-hold overshoot in the retained workload?
- Scope: Synthetic build family build-7c2a, sampled burst workload and route only.
- Significance: Release the connection before awaiting the callback in this bounded workload.

### Why

- Confirmed explanation: A checked-out connection is held during the asynchronous wait. Role: trigger.
- Causal test of `release_before_await`: 28007 ms before the change, 102 ms with it, 28104 ms when it was reverted. The failure boundary is 25000 ms or more.
- Reasoning: not recorded. No assessment weighs the evidence for this explanation.

### Evidence

The slow trace records a 28-second callback wait. `trace-slow.json` line 16, quote verified:
```text
callback returned after 28 seconds
```
- Limitation: One retained request trace.

Three measurements, each read from a whole file, with no quote. How each was read: Read the connection-hold interval in the synthetic capture in milliseconds. Limitation of each: Synthetic workload only.
- 28007 ms, `trace-slow.json`. Run: Measure the slow capture.
- 102 ms, `reproduction.json`, with `release_before_await` changed. Run: Enable release before await.
- 28104 ms, `revert-run.json`, with `release_before_await` changed. Run: Revert the named toggle.

### Alternatives considered

Scheduler delay alone accounts for the connection-hold overshoot. **Still open:** proposed, and no assessment weighs the evidence for or against it.

### Caveats and what would change this

- Caveat: The scheduler may contribute; the incompatible-build trial cannot isolate its effect.
- Caveat: These synthetic captures do not establish release behavior in production.
- Would change it: The failure persists with the supposed factor isolated.
- Reviewer's caveat: Only the scoped fixture workload was tested.
- A challenge found gaps: The synthetic captures record no observation window or sample count. No recorded assessment weighs the scheduler rival against the support. No compatible-build trial isolates the scheduler, so its share is unknown.

## Answer 2

**Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.** Candidate: put forward as an answer, not yet reviewed.
- Question, scope, significance, recorded caveats, what would change it and alternatives: the same as Answer 1.
- Causal test of `release_before_await`: 28007 ms before; with the change, 0 count from `scheduler-only-test.json` (Read the reported timeout count.), where `bypass_scheduler` was changed (run: Read the scheduler-only capture); 28104 ms when reverted.
- Evidence: 28007 ms, `trace-slow.json`, shown under Answer 1.
- A challenge found a gap: No recorded assessment weighs the scheduler rival against the support. It also says: The candidate that used the incompatible-build trial was refused review and never promoted; the validated conclusion cites only same-build captures.

## Other results

- Inspect trace with an unmapped, jumping clock: invalid measurement. The reading cannot be trusted, so it is not evidence either way.

## Open questions

- Which factor explains the connection-hold overshoot in the retained workload? Answer 1 is validated, but the question is not marked answered.
- Does the scheduler add to the connection hold under a compatible build? Raised by the challenge.

## Appendix: records and verification

- Case `case-ykn`, snapshot 29, head `sha256:d796076c6041d9d01de8e9911750e4ce2a2320cf176ff721acb41839513b1f7f`. Rendered by `inv.export.case-report.v7` from this snapshot alone, with no model call.
- Audience: internal. Nothing was withheld.
- Objective: not recorded. Mode: explain.
- Questions: `q-142` r1 and `q-lj2` r1, both open.
- Answer 1 `concl-yge` r3: validated with review `rev-1uf` r1 (verdict supports; fresh context, saw the conclusion, gathered no new evidence; dependencies shared: Shared retained trace and toggle captures). Reviewed basis `sha256:cebc202371f3ac52fcc815eff5bca747bf4edf155f2444b2efdc1d74ded71542`. Confidence: not assessed. Its question comes from its causal factor `hyp-3w3` r1, whose question is `q-142`.
- Answer 2 `concl-23r` r1: candidate. No review. Confidence: not assessed. Causal factor `hyp-3w3` r1.
- Explanations: `hyp-3w3` r1 (confirmed by both answers as a causal factor) and `hyp-3mg` r1 (proposed; named in both answers' `contradiction_refs`). Neither has an assessment.
- Challenge `rev-3mc` r1: blindspot review of `concl-yge` r3, verdict gaps identified, audited snapshot 28; 3 findings accepted, 1 not applicable; new question `q-lj2`.
- Evidence: `obs-1kl` r1 (byte range of `art-1tk` r1, from `src-mjw` r1 `trace-slow.json`); `obs-srf` r1 (`art-36r` r1, `src-mjw` r1); `obs-3f1` r1 (`art-3gy` r1, `src-2kl` r1 `reproduction.json`); `obs-1p5` r1 (`art-2dj` r1, `src-35p` r1 `revert-run.json`); `obs-3q0` r1 (`art-2fu` r1, `src-2kk` r1 `scheduler-only-test.json`). All valid.
- Methods: plan `inq-3tt` r2, locked. Purpose: Compare a slow/control pair and the synthetic toggle sequence. Method: Preserve exact captures and compare the connection hold around the named change. Control: Same workload, route, and dataset. Limit: Offline synthetic captures only. Runs `run-qbp`, `run-2gy`, `run-7wx` and `run-wbk` completed with valid evidence; `run-fyj` completed with invalid evidence.
- Retrospective: none recorded.
- Limits: this report shows what the case records; it does not replace the evidence. A quote shows what the cited bytes say, not that the statement is true. A measurement with no quote names the whole file; the extraction method says which value was read. States were computed on the whole case before anything was withheld.
- To check it: `investigation --case case-ykn brief --snapshot 29 --head-hash sha256:d796076c6041d9d01de8e9911750e4ce2a2320cf176ff721acb41839513b1f7f`

---

Sample notes (not part of the report):

- Built with `investigation demo DIR --scenario debug` (fixture `scenario-a`, 29 transactions). No line here needs bn-1amh: both conclusions name `hyp-3w3` in `causal_factors`, which already gives the confirmed explanation, its falsifier and its question. The rival comes from the question: every other hypothesis on `q-142`.
- Banner items 1 to 3 come from the finishing rules of bn-2p6n; items 4 to 6 come from the close rules. Today `next` ranks the two missing assessments first and the causal-rival gap on `concl-23r` third, so the next step agrees with it.
- The two answers have the same statement. The report does not merge them: each current conclusion gets its own block, the validated one first. A field equal to Answer 1's field is said to be the same, not repeated.
- The measurements are `obs-srf`, `obs-3f1` and `obs-1p5`. They were read from the whole file, so the report gives no line: none is recorded. 28007 ms appears nowhere in `trace-slow.json`; it is the hold interval of lines 14 and 17.
- `run-fyj` is listed because no answer cites it: an invalid run stays visible.
