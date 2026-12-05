# Why does the synthetic lookup stall?

**Final.** Closed as answered on 2026-12-03.

## Answer 1

**Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.** Validated: a review accepted it on the recorded evidence. Reviewed last: in a separate session that saw the answer, after a review of an earlier version that found gaps.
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

- Case `case-26y`, snapshot 30, head `sha256:13d6b10f52dfe9196539932d15e152d906f58a307b08d51f17f38036b0162e17`. Rendered as `case-report` by `inv.export.case-report.v24` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-26y` revision 2, status `closed`, outcome `answered`, mode `explain`.
  - Closure reason: The synthetic fixture isolates the scoped mechanism.
  - Reopen condition: A comparable scheduler-only toggle changes the result.
  - Unresolved at closure: `q-2cj` (Open: not answered yet) and `q-1xs` (Open: not answered yet).
- Question 1: `q-2cj` revision 1, recorded `open`.
- Question 2: `q-1xs` revision 1, recorded `open`.
- Answer 1: `concl-eb8` revision 3, recorded `validated`, accepted with review `rev-35o` revision 1.
  - Reviewed basis: `sha256:379fbecd31fb0c021b996eea1b28e4532e8c173545ba757859cec4b940c62976`
  - Confidence: not assessed.
- Answer 2: `concl-1sx` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Explanation 1: `hyp-11j` revision 1, recorded `proposed`.
- Explanation 2: `hyp-3b6` revision 1, recorded `proposed`.
- Observation 1: `obs-3nt` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-q9k` revision 1 of source `src-12y` revision 1.
- Observation 2: `obs-1s5` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2hj` revision 1 of source `src-12y` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 3: `obs-2gj` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-lwp` revision 1 of source `src-3gw` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 4: `obs-qxa` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-2gr` revision 1 of source `src-t4s` revision 1.
  - Extraction method: Read the reported timeout count.
- Observation 5: `obs-3od` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-2b6` revision 1 of source `src-2rs` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Plan 1: `inq-2ha` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Compare a slow/control pair and the synthetic toggle sequence.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Run 1: `run-1vn` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `observational`.
  - Purpose: Measure the slow capture.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 2: `run-tiq` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Enable release before await.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 3: `run-1rd` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Read the scheduler-only capture.
  - Environment: build-7c2b and bypassed callback queue.
- Run 4: `run-2yz` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Revert the named toggle.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 5: `run-36u` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `invalid`, evidence kind `observational`.
  - Purpose: Inspect trace with an unmapped, jumping clock.
  - Environment: Unaligned wall clock.
- Review 1: `rev-35o` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-eb8` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read the retained captures for the control, toggle, and reversal.
  - Basis digest: `sha256:379fbecd31fb0c021b996eea1b28e4532e8c173545ba757859cec4b940c62976`
- Review 2: `rev-ok5` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-eb8` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the validated conclusion's captures and their recorded fields.
- Retrospective 1: `retro-2lj` revision 1, describes the case at sequence 29, head `sha256:15c527c505505e0117a5a0f673b74742a024b8c6021385f9e90ebcd86517d107`.
  - Method attempted: Compare a slow/control pair and a bounded toggle/reversal
  - Effective step: The compatible toggle and reversal distinguished the connection-hold mechanism. (support `obs-1s5`, `obs-2gj`, `obs-3od`)
  - Invalid or misleading step: The unmapped clock could not order events. (support `run-36u`)
  - Residual unknown: The scheduler's independent contribution under a compatible build.
  - No reusable lesson: The result is scoped to a synthetic workload.
- Source 1: `src-12y` revision 1, trace-slow.json / trace-slow.json.
  - File 1: `art-2hj` revision 1, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 2: `art-q9k` revision 1, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 3: `art-321` revision 1, bytes `sha256:7f6c07d7837fd0061dbbd2b0d89d3bbefec9b2acc351cbc318cf1765a29eaac1`, 241 bytes.
- Source 2: `src-1bw` revision 1, trace-control.json / trace-control.json; no observation cites it.
  - File 4: `art-16j` revision 1, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 5: `art-1y8` revision 1, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 6: `art-1bc` revision 1, bytes `sha256:aac7591dfa13c9e029f0da31fceddd6e5c62d62b40b3da0725d777ff9954293b`, 247 bytes.
- Source 3: `src-104` revision 1, pool-telemetry.json / pool-telemetry.json; no observation cites it.
  - File 7: `art-3uy` revision 1, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 8: `art-2xm` revision 1, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 9: `art-9y2` revision 1, bytes `sha256:e63f1314593cb56c53d14eac450069f7971dd9bf9c2df1b6287c8e1bcc4c5b8d`, 249 bytes.
- Source 4: `src-3gw` revision 1, reproduction.json / reproduction.json.
  - File 10: `art-lwp` revision 1, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 11: `art-2pv` revision 1, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 12: `art-qj4` revision 1, bytes `sha256:031c29051ece3f86f2276138927d54f031afe5be0dee99a2771f6d5d43fc2e26`, 246 bytes.
- Source 5: `src-t4s` revision 1, scheduler-only-test.json / scheduler-only-test.json.
  - File 13: `art-2gr` revision 1, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 14: `art-3q5` revision 1, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 15: `art-2iu` revision 1, bytes `sha256:d9edf917e7bae15c949a5c8282a815efa83b3a8c6c07619a3d8daf027c1b5d73`, 260 bytes.
- Source 6: `src-2rs` revision 1, revert-run.json / revert-run.json.
  - File 16: `art-2b6` revision 1, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 17: `art-12d` revision 1, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 18: `art-rn9` revision 1, bytes `sha256:ef50662ab6713266d735ddafbc5cf9d6ad39ff233bbc8c54dd74766a9976bb5f`, 242 bytes.
- Source 7: `src-1q4` revision 1, trace-unmapped-clock.json / trace-unmapped-clock.json; no observation cites it.
  - File 19: `art-275` revision 1, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 20: `art-3j6` revision 1, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 21: `art-3fo` revision 1, bytes `sha256:95ec9a10a756b83dd58b7943fc169e9a00810aea7b7093e9b77ab716afc37d8f`, 262 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-26y brief --snapshot 30 --head-hash sha256:13d6b10f52dfe9196539932d15e152d906f58a307b08d51f17f38036b0162e17`
- A verifiable copy: `investigation --case case-26y export --kind case-report --audience internal --snapshot 30 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
