# Why does the synthetic lookup stall?

**Final.** Closed as answered on 2026-12-02.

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

- Case `case-2yw`, snapshot 30, head `sha256:a11e69ba89b0047bb3d76741cb1ff16eb4e0d74c578988c2b0943de761b810e9`. Rendered as `case-report` by `inv.export.case-report.v12` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-2yw` revision 2, status `closed`, outcome `answered`, mode `explain`.
  - Closure reason: The synthetic fixture isolates the scoped mechanism.
  - Reopen condition: A comparable scheduler-only toggle changes the result.
  - Unresolved at closure: `q-1n6` (Open: not answered yet) and `q-3d2` (Open: not answered yet).
- Question 1: `q-1n6` revision 1, recorded `open`.
- Question 2: `q-3d2` revision 1, recorded `open`.
- Answer 1: `concl-s1z` revision 3, recorded `validated`, accepted with review `rev-2eg` revision 1.
  - Reviewed basis: `sha256:f9ab79844f4e2d605040562aa35cf9dc1b8901d9248def54718a40b8cd51988a`
  - Confidence: not assessed.
- Answer 2: `concl-2sl` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Explanation 1: `hyp-kc2` revision 1, recorded `proposed`.
- Explanation 2: `hyp-2iw` revision 1, recorded `proposed`.
- Observation 1: `obs-228` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3rx` revision 1 of source `src-lzt` revision 1.
- Observation 2: `obs-eoz` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1z8` revision 1 of source `src-lzt` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 3: `obs-30t` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-31b` revision 1 of source `src-3tb` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 4: `obs-4e6` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-3dx` revision 1 of source `src-1am` revision 1.
  - Extraction method: Read the reported timeout count.
- Observation 5: `obs-3l4` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-o77` revision 1 of source `src-3fr` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Plan 1: `inq-32y` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Compare a slow/control pair and the synthetic toggle sequence.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Run 1: `run-2l7` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `observational`.
  - Purpose: Measure the slow capture.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 2: `run-7tp` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Enable release before await.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 3: `run-15j` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Read the scheduler-only capture.
  - Environment: build-7c2b and bypassed callback queue.
- Run 4: `run-3lp` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Revert the named toggle.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 5: `run-19e` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `invalid`, evidence kind `observational`.
  - Purpose: Inspect trace with an unmapped, jumping clock.
  - Environment: Unaligned wall clock.
- Review 1: `rev-2eg` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-s1z` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read the retained captures for the control, toggle, and reversal.
  - Basis digest: `sha256:f9ab79844f4e2d605040562aa35cf9dc1b8901d9248def54718a40b8cd51988a`
- Review 2: `rev-1cl` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-s1z` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the validated conclusion's captures and their recorded fields.
- Retrospective 1: `retro-jws` revision 1, describes the case at sequence 29, head `sha256:5007e943845292c755cfdb6393dfa58297da902d1cb74cd417ce18253e8907be`.
  - Method attempted: Compare a slow/control pair and a bounded toggle/reversal
  - Effective step: The compatible toggle and reversal distinguished the connection-hold mechanism. (support `obs-eoz`, `obs-30t`, `obs-3l4`)
  - Invalid or misleading step: The unmapped clock could not order events. (support `run-19e`)
  - Residual unknown: The scheduler's independent contribution under a compatible build.
  - No reusable lesson: The result is scoped to a synthetic workload.
- Source 1: `src-lzt` revision 1, trace-slow.json / trace-slow.json.
  - File 1: `art-1z8` revision 1, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 2: `art-3rx` revision 1, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 3: `art-3p2` revision 1, bytes `sha256:3457c0eef2c740d462dcfca936a078d30160d776c0f0814284a1474d34e2d474`, 241 bytes.
- Source 2: `src-1ei` revision 1, trace-control.json / trace-control.json; no observation cites it.
  - File 4: `art-1gp` revision 1, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 5: `art-3sq` revision 1, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 6: `art-1ui` revision 1, bytes `sha256:47a6df66637ef211373aeac98e5a1e03ad587b08d57d52a8aab07b81db320133`, 247 bytes.
- Source 3: `src-20t` revision 1, pool-telemetry.json / pool-telemetry.json; no observation cites it.
  - File 7: `art-vii` revision 1, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 8: `art-1r8` revision 1, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 9: `art-166` revision 1, bytes `sha256:0b99e472c6d1b68df2d6a2d8365c260088ae3702858af85960346466914cb1a3`, 249 bytes.
- Source 4: `src-3tb` revision 1, reproduction.json / reproduction.json.
  - File 10: `art-31b` revision 1, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 11: `art-1qn` revision 1, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 12: `art-brf` revision 1, bytes `sha256:2b88ec3bdfb4a18ed1428ca8111ac09d355afff265c3aac2823791d85661b095`, 246 bytes.
- Source 5: `src-1am` revision 1, scheduler-only-test.json / scheduler-only-test.json.
  - File 13: `art-3dx` revision 1, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 14: `art-10r` revision 1, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 15: `art-1fz` revision 1, bytes `sha256:3037c42dbd6035e8e74a0ef592be9ef125d2d050f5f45c34de41ef4c48ad6a90`, 260 bytes.
- Source 6: `src-3fr` revision 1, revert-run.json / revert-run.json.
  - File 16: `art-o77` revision 1, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 17: `art-j9r` revision 1, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 18: `art-28i` revision 1, bytes `sha256:c84e42616856764ea70670ccd83baf3c2c35c4b778dcf2486bb116bf2db9bf30`, 242 bytes.
- Source 7: `src-ai1` revision 1, trace-unmapped-clock.json / trace-unmapped-clock.json; no observation cites it.
  - File 19: `art-3nh` revision 1, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 20: `art-2g9` revision 1, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 21: `art-8pp` revision 1, bytes `sha256:5aa31753288c9efaeb238a01b31bae7049dedb68e99836fa33c091c14747b2e7`, 262 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-2yw brief --snapshot 30 --head-hash sha256:a11e69ba89b0047bb3d76741cb1ff16eb4e0d74c578988c2b0943de761b810e9`
