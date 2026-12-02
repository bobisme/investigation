# Why does the synthetic lookup stall?

**Final.** Closed as answered on 2026-11-27.

## Answer 1

**Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.** Validated: a review accepted it on the recorded evidence. Reviewed once: in a separate session that saw the answer.
- Answers: Which factor explains the connection-hold overshoot in the retained workload?
- Scope: Synthetic build family build-7c2a, sampled burst workload and route only. Significance: Release the connection before awaiting the callback in this bounded workload.

### Why

- Confirmed explanation: A checked-out connection is held during the asynchronous wait. Role: trigger.
- Causal test of `release_before_await`: `28007 ms` before the change, `102 ms` with it, `28104 ms` when it was undone. The failure boundary is at least `25000 ms`.
- Reasoning: not recorded.

### Evidence

The slow trace records a 28-second callback wait. `trace-slow.json` line 16, quote verified:
```text
callback returned after 28 seconds
```
- Limitation: One retained request trace.

Measured `28007 ms`. `trace-slow.json` the whole file, no quote; selector verified. How it was read: Read the connection-hold interval in the synthetic capture in milliseconds.
- Limitation: Synthetic workload only.
- Run: Measure the slow capture.

Measured `102 ms`. `reproduction.json` the whole file, no quote; selector verified. How it was read: Read the connection-hold interval in the synthetic capture in milliseconds.
- Changed: `release_before_await`.
- Limitation: Synthetic workload only.
- Run: Enable release before await.

Measured `28104 ms`. `revert-run.json` the whole file, no quote; selector verified. How it was read: Read the connection-hold interval in the synthetic capture in milliseconds.
- Changed: `release_before_await`.
- Limitation: Synthetic workload only.
- Run: Revert the named toggle.

### Alternatives considered

Scheduler delay alone accounts for the connection-hold overshoot. **Still open:** the answer does not rule it out. No assessment counts against it.

### Caveats and what would change this

- Caveat: The scheduler may contribute; the incompatible-build trial cannot isolate its effect.
- Caveat: These synthetic captures do not establish release behavior in production.
- Would change it: The failure persists with the supposed factor isolated.
- Reviewer's caveat: Only the scoped fixture workload was tested.
- A blindspot review found gaps.
- Still unknown: The scheduler's independent contribution under a compatible build.

## Answer 2

**Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.** Candidate: put forward as an answer, not yet reviewed.
- Question, scope, significance and alternatives considered: the same as Answer 1.

### Why

- Confirmed explanation: A checked-out connection is held during the asynchronous wait. Role: trigger.
- Causal test of `release_before_await`: `28007 ms` before the change, `0 count` with it, `28104 ms` when it was undone. The failure boundary is at least `25000 ms`.
- Reasoning: not recorded.

### Evidence

Measured `28007 ms`. `trace-slow.json` the whole file, no quote; selector verified. How it was read: Read the connection-hold interval in the synthetic capture in milliseconds.
- Limitation: Synthetic workload only.
- Run: Measure the slow capture.

### Caveats and what would change this

- Caveat: The scheduler may contribute; the incompatible-build trial cannot isolate its effect.
- Caveat: These synthetic captures do not establish release behavior in production.
- Would change it: The failure persists with the supposed factor isolated.

## Other results

Measured `0 count`. `scheduler-only-test.json` the whole file, no quote; selector verified. How it was read: Read the reported timeout count.
- Changed: `bypass_scheduler`.
- Limitation: Synthetic workload only.
- Run: Read the scheduler-only capture.
- Inspect trace with an unmapped, jumping clock: execution completed, evidence validity invalid. Its results cannot be trusted, so they are not evidence either way.

## Appendix: records and verification

- Case `case-1bf`, snapshot 30, head `sha256:02d8a71c5f1c3570d7be6531ff3f05b4e4e468e1e7a7c9346dcc9b6ebe88342f`. Rendered as `case-report` by `inv.export.case-report.v11` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-1bf` revision 2, status `closed`, outcome `answered`, mode `explain`.
  - Closure reason: The synthetic fixture isolates the scoped mechanism.
  - Reopen condition: A comparable scheduler-only toggle changes the result.
  - Unresolved at closure: `q-1dh` (Open: not answered yet) and `q-2lg` (Open: not answered yet).
- Question 1: `q-1dh` revision 1, recorded `open`.
- Question 2: `q-2lg` revision 1, recorded `open`.
- Answer 1: `concl-2ul` revision 3, recorded `validated`, accepted with review `rev-1zi` revision 1.
  - Reviewed basis: `sha256:07163ab7fe6121f0f863390d25aae8e9ca65e3e37537902599dea28064b5b7bd`
  - Confidence: not assessed.
- Answer 2: `concl-36q` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Explanation 1: `hyp-c0d` revision 1, recorded `proposed`.
- Explanation 2: `hyp-57y` revision 1, recorded `proposed`.
- Observation 1: `obs-3ei` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2ne` revision 1 of source `src-1xe` revision 1.
- Observation 2: `obs-1yi` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2ry` revision 1 of source `src-1xe` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 3: `obs-aav` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-xmg` revision 1 of source `src-2ft` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 4: `obs-2ls` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-1kh` revision 1 of source `src-34j` revision 1.
  - Extraction method: Read the reported timeout count.
- Observation 5: `obs-lw7` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-2td` revision 1 of source `src-1ce` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Plan 1: `inq-w5d` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Compare a slow/control pair and the synthetic toggle sequence.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Run 1: `run-2r7` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `observational`.
  - Purpose: Measure the slow capture.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 2: `run-1oe` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Enable release before await.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 3: `run-jmc` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Read the scheduler-only capture.
  - Environment: build-7c2b and bypassed callback queue.
- Run 4: `run-3fr` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Revert the named toggle.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 5: `run-23h` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `invalid`, evidence kind `observational`.
  - Purpose: Inspect trace with an unmapped, jumping clock.
  - Environment: Unaligned wall clock.
- Review 1: `rev-1zi` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-2ul` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read the retained captures for the control, toggle, and reversal.
  - Basis digest: `sha256:07163ab7fe6121f0f863390d25aae8e9ca65e3e37537902599dea28064b5b7bd`
- Review 2: `rev-2mc` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-2ul` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the validated conclusion's captures and their recorded fields.
- Retrospective 1: `retro-jm6` revision 1, describes the case at sequence 29, head `sha256:d4d7df7d76a6f7972453d1039b09102298c4968f4ed0aa406adefdcad37b7ec1`.
  - Method attempted: Compare a slow/control pair and a bounded toggle/reversal
  - Effective step: The compatible toggle and reversal distinguished the connection-hold mechanism. (support `obs-1yi`, `obs-aav`, `obs-lw7`)
  - Invalid or misleading step: The unmapped clock could not order events. (support `run-23h`)
  - Residual unknown: The scheduler's independent contribution under a compatible build.
  - No reusable lesson: The result is scoped to a synthetic workload.
- Source 1: `src-1xe` revision 1, trace-slow.json / trace-slow.json.
  - File 1: `art-2ry` revision 1, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 2: `art-2ne` revision 1, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 3: `art-1j7` revision 1, bytes `sha256:b0ce0d5f632e9b9e444b2e8c6c229088cfaf344b80bc8700c7241fea35a128f7`, 241 bytes.
- Source 2: `src-3qq` revision 1, trace-control.json / trace-control.json; no observation cites it.
  - File 4: `art-3sa` revision 1, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 5: `art-2xc` revision 1, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 6: `art-2sc` revision 1, bytes `sha256:04b76638d39fc8819273cc5bd3b822e2cdc0c33280b0c9873d3087c3eff804d1`, 247 bytes.
- Source 3: `src-c7b` revision 1, pool-telemetry.json / pool-telemetry.json; no observation cites it.
  - File 7: `art-2rn` revision 1, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 8: `art-2mr` revision 1, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 9: `art-6y2` revision 1, bytes `sha256:790ac197b0e62b3c6a030d6780f11109f7bb459849a52048573356e2456dca3d`, 249 bytes.
- Source 4: `src-2ft` revision 1, reproduction.json / reproduction.json.
  - File 10: `art-xmg` revision 1, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 11: `art-2jf` revision 1, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 12: `art-9zw` revision 1, bytes `sha256:8e935cb50bd780f0c8a3b6b8b403611ffb33651899c2b248a002c76fe815b632`, 246 bytes.
- Source 5: `src-34j` revision 1, scheduler-only-test.json / scheduler-only-test.json.
  - File 13: `art-1kh` revision 1, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 14: `art-2no` revision 1, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 15: `art-2go` revision 1, bytes `sha256:38c383d78166fd1fb3ad3746fd849f2a20d9b612cf80c8893e8e80ce19cf73fd`, 260 bytes.
- Source 6: `src-1ce` revision 1, revert-run.json / revert-run.json.
  - File 16: `art-2td` revision 1, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 17: `art-18o` revision 1, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 18: `art-2kk` revision 1, bytes `sha256:8d781d8f4ef187627925311bad02f32d2a5576e48e67aa4e8fada705ebaf0193`, 242 bytes.
- Source 7: `src-c2t` revision 1, trace-unmapped-clock.json / trace-unmapped-clock.json; no observation cites it.
  - File 19: `art-yva` revision 1, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 20: `art-h23` revision 1, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 21: `art-3ir` revision 1, bytes `sha256:ea0d15ae46275e182aac434f23f0563b7a1efe97766e49f2119b9e16705e1b50`, 262 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-1bf brief --snapshot 30 --head-hash sha256:02d8a71c5f1c3570d7be6531ff3f05b4e4e468e1e7a7c9346dcc9b6ebe88342f`
