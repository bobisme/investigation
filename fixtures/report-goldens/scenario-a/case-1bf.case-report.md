# Why does the synthetic lookup stall?

**Final.** Closed as answered on 2026-11-27.

- Closure reason: The synthetic fixture isolates the scoped mechanism.
- Reopen condition: A comparable scheduler-only toggle changes the result.
- Unresolved at closure: Question 1 (Open: not answered yet) and Question 2 (Open: not answered yet).

## Questions

- Question 1: Which factor explains the connection-hold overshoot in the retained workload? Open: not answered yet.
- Question 2: Does the scheduler add to the connection hold under a compatible build? Open: not answered yet.

## Methods

- Plan 1: Compare a slow/control pair and the synthetic toggle sequence. Locked plan.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Run 1: Measure the slow capture. Execution completed; evidence complete; evidence validity valid.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
  - Observations from this run: Observation 2.
- Run 2: Enable release before await. Execution completed; evidence complete; evidence validity valid.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
  - Variables changed: release_before_await
  - Observations from this run: Observation 3.
- Run 3: Read the scheduler-only capture. Execution completed; evidence complete; evidence validity valid.
  - Environment: build-7c2b and bypassed callback queue.
  - Variables changed: bypass_scheduler
  - Observations from this run: Observation 4.
- Run 4: Revert the named toggle. Execution completed; evidence complete; evidence validity valid.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
  - Variables changed: release_before_await
  - Observations from this run: Observation 5.
- Run 5: Inspect trace with an unmapped, jumping clock. Execution completed; evidence complete; evidence validity invalid; its results must not ground claims.
  - Environment: Unaligned wall clock.

## Original observations

- Observation 1: The slow trace records a 28-second callback wait.
  - `trace-slow.json` line 16 (quote verified):

    ```text
    callback returned after 28 seconds
    ```

  - Limitation: One retained request trace.
- Observation 2: Measured `28007` `ms`.
  - `trace-slow.json` the whole file (no quote; selector verified).
  - Limitation: Synthetic workload only.
  - From: Run 1.
- Observation 3: Measured `102` `ms`.
  - `reproduction.json` the whole file (no quote; selector verified).
  - Variables changed: release_before_await
  - Limitation: Synthetic workload only.
  - From: Run 2.
- Observation 4: Measured `0` `count`.
  - `scheduler-only-test.json` the whole file (no quote; selector verified).
  - Variables changed: bypass_scheduler
  - Limitation: Synthetic workload only.
  - From: Run 3.
- Observation 5: Measured `28104` `ms`.
  - `revert-run.json` the whole file (no quote; selector verified).
  - Variables changed: release_before_await
  - Limitation: Synthetic workload only.
  - From: Run 4.

## Alternatives

- Explanation 1: A checked-out connection is held during the asynchronous wait. Still open.
  - Applies to: Sampled synthetic burst.
  - Would rule it out: The failure persists with the supposed factor isolated.
- Explanation 2: Scheduler delay alone accounts for the connection-hold overshoot. Still open.
  - Applies to: Sampled synthetic burst.
  - Would rule it out: The failure persists with the supposed factor isolated.

## Supported conclusions

- Answer 1: **Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.** Candidate: put forward as an answer, not yet reviewed.
  - Scope: Synthetic build family build-7c2a, sampled burst workload and route only. Significance: Release the connection before awaiting the callback in this bounded workload.
  - Review: none accepted it, so it is not validated.
  - Evidence: Observation 2.
  - Confirms Explanation 1: A checked-out connection is held during the asynchronous wait. Still open.
  - Does not rule out Explanation 2: Scheduler delay alone accounts for the connection-hold overshoot. Still open.
  - Recorded caveat: The scheduler may contribute; the incompatible-build trial cannot isolate its effect.
  - Recorded caveat: These synthetic captures do not establish release behavior in production.
  - Would change it: The failure persists with the supposed factor isolated (falsifier of Explanation 1).
  - Named cause, Explanation 1 (role trigger): A checked-out connection is held during the asynchronous wait. Still open.
  - Causal test of `release_before_await`:
    - Before the change: Observation 2.
    - With the change: Observation 4.
    - With the change undone: Observation 5.
    - Fails at: at least `25000` `ms`.
- Answer 2: **Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.** Validated: a review accepted it on the recorded evidence.
  - Scope: Synthetic build family build-7c2a, sampled burst workload and route only. Significance: Release the connection before awaiting the callback in this bounded workload.
  - Reviewed in Review 1: in a separate session that saw the answer; it supports it.
    - Reviewer's caveat: Only the scoped fixture workload was tested.
  - Evidence: Observation 1, Observation 2, Observation 3 and Observation 5.
  - Confirms Explanation 1: A checked-out connection is held during the asynchronous wait. Still open.
  - Does not rule out Explanation 2: Scheduler delay alone accounts for the connection-hold overshoot. Still open.
  - Recorded caveat: The scheduler may contribute; the incompatible-build trial cannot isolate its effect.
  - Recorded caveat: These synthetic captures do not establish release behavior in production.
  - Would change it: The failure persists with the supposed factor isolated (falsifier of Explanation 1).
  - Other review, Review 2: a blindspot review that found gaps.
  - Named cause, Explanation 1 (role trigger): A checked-out connection is held during the asynchronous wait. Still open.
  - Causal test of `release_before_await`:
    - Before the change: Observation 2.
    - With the change: Observation 3.
    - With the change undone: Observation 5.
    - Fails at: at least `25000` `ms`.

## Open issues

- Question 1: Which factor explains the connection-hold overshoot in the retained workload? Open: not answered yet.
- Question 2: Does the scheduler add to the connection hold under a compatible build? Open: not answered yet.
- Still unknown: The scheduler's independent contribution under a compatible build.

## Appendix: records and verification

- Case `case-1bf`, snapshot 30, head `sha256:02d8a71c5f1c3570d7be6531ff3f05b4e4e468e1e7a7c9346dcc9b6ebe88342f`. Rendered as `case-report` by `inv.export.case-report.v10` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-1bf` revision 2, status `closed`, outcome `answered`, mode `explain`.
- Question 1: `q-1dh` revision 1, recorded `open`.
- Question 2: `q-2lg` revision 1, recorded `open`.
- Answer 1: `concl-36q` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Answer 2: `concl-2ul` revision 3, recorded `validated`, accepted with review `rev-1zi` revision 1.
  - Reviewed basis: `sha256:07163ab7fe6121f0f863390d25aae8e9ca65e3e37537902599dea28064b5b7bd`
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
- Run 1: `run-2r7` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `observational`.
- Run 2: `run-1oe` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
- Run 3: `run-jmc` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
- Run 4: `run-3fr` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
- Run 5: `run-23h` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `invalid`, evidence kind `observational`.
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
