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

- Case `case-16x`, snapshot 30, head `sha256:77a7afc558e213374800f3e1422bdc3ea6776f8903963249d3b67420164407f4`. Rendered as `case-report` by `inv.export.case-report.v19` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-16x` revision 2, status `closed`, outcome `answered`, mode `explain`.
  - Closure reason: The synthetic fixture isolates the scoped mechanism.
  - Reopen condition: A comparable scheduler-only toggle changes the result.
  - Unresolved at closure: `q-3lz` (Open: not answered yet) and `q-tnk` (Open: not answered yet).
- Question 1: `q-3lz` revision 1, recorded `open`.
- Question 2: `q-tnk` revision 1, recorded `open`.
- Answer 1: `concl-17i` revision 3, recorded `validated`, accepted with review `rev-3js` revision 1.
  - Reviewed basis: `sha256:2b015dbf02bf8dfeb50a4a783a2998039b2de98a2b2fef29f90795ba2904dba7`
  - Confidence: not assessed.
- Answer 2: `concl-6xs` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Explanation 1: `hyp-3cz` revision 1, recorded `proposed`.
- Explanation 2: `hyp-20y` revision 1, recorded `proposed`.
- Observation 1: `obs-20s` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-jxd` revision 1 of source `src-k2v` revision 1.
- Observation 2: `obs-3ns` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-256` revision 1 of source `src-k2v` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 3: `obs-6c5` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-2yd` revision 1 of source `src-14y` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 4: `obs-3d8` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-1f2` revision 1 of source `src-qpu` revision 1.
  - Extraction method: Read the reported timeout count.
- Observation 5: `obs-11t` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-21e` revision 1 of source `src-s0i` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Plan 1: `inq-265` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Compare a slow/control pair and the synthetic toggle sequence.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Run 1: `run-3kg` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `observational`.
  - Purpose: Measure the slow capture.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 2: `run-muv` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Enable release before await.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 3: `run-1vo` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Read the scheduler-only capture.
  - Environment: build-7c2b and bypassed callback queue.
- Run 4: `run-1qa` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Revert the named toggle.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 5: `run-dw3` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `invalid`, evidence kind `observational`.
  - Purpose: Inspect trace with an unmapped, jumping clock.
  - Environment: Unaligned wall clock.
- Review 1: `rev-3js` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-17i` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read the retained captures for the control, toggle, and reversal.
  - Basis digest: `sha256:2b015dbf02bf8dfeb50a4a783a2998039b2de98a2b2fef29f90795ba2904dba7`
- Review 2: `rev-20c` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-17i` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the validated conclusion's captures and their recorded fields.
- Retrospective 1: `retro-2ye` revision 1, describes the case at sequence 29, head `sha256:d73a979675cde26f40db8349a21de55e4b748d3bc70e15d0fd1b0c5a2d5ba08a`.
  - Method attempted: Compare a slow/control pair and a bounded toggle/reversal
  - Effective step: The compatible toggle and reversal distinguished the connection-hold mechanism. (support `obs-3ns`, `obs-6c5`, `obs-11t`)
  - Invalid or misleading step: The unmapped clock could not order events. (support `run-dw3`)
  - Residual unknown: The scheduler's independent contribution under a compatible build.
  - No reusable lesson: The result is scoped to a synthetic workload.
- Source 1: `src-k2v` revision 1, trace-slow.json / trace-slow.json.
  - File 1: `art-256` revision 1, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 2: `art-jxd` revision 1, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 3: `art-2zb` revision 1, bytes `sha256:873d838336e16f52fbd8b9d9400e0353f1290daaa2b47e69a734f2029e7e1984`, 241 bytes.
- Source 2: `src-177` revision 1, trace-control.json / trace-control.json; no observation cites it.
  - File 4: `art-1tn` revision 1, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 5: `art-15o` revision 1, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 6: `art-16o` revision 1, bytes `sha256:c3dab6b43b710557faf3e5350db24592144f029f456ee45ecb4f6579a16789d3`, 247 bytes.
- Source 3: `src-2zt` revision 1, pool-telemetry.json / pool-telemetry.json; no observation cites it.
  - File 7: `art-2kp` revision 1, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 8: `art-34d` revision 1, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 9: `art-2zc` revision 1, bytes `sha256:3e3a1a91817028efb53a0186b98c54d76f32e11b960cd44e349ba74cc0a287d5`, 249 bytes.
- Source 4: `src-14y` revision 1, reproduction.json / reproduction.json.
  - File 10: `art-2yd` revision 1, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 11: `art-6o2` revision 1, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 12: `art-myq` revision 1, bytes `sha256:242d57dc70d02f5f9a68517434fd675bbc502cf0124a98a27b64b400c6f58a05`, 246 bytes.
- Source 5: `src-qpu` revision 1, scheduler-only-test.json / scheduler-only-test.json.
  - File 13: `art-1f2` revision 1, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 14: `art-1tv` revision 1, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 15: `art-172` revision 1, bytes `sha256:9ee58dda1e4fde1185320c9a1932a774940fa9d81f6874a16ed22b20c393bdc4`, 260 bytes.
- Source 6: `src-s0i` revision 1, revert-run.json / revert-run.json.
  - File 16: `art-21e` revision 1, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 17: `art-21y` revision 1, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 18: `art-1d0` revision 1, bytes `sha256:f46932c56fca8a5713639dd05d626fc20eae797f9071ce6e2a3995c251ac0175`, 242 bytes.
- Source 7: `src-2ix` revision 1, trace-unmapped-clock.json / trace-unmapped-clock.json; no observation cites it.
  - File 19: `art-3nh` revision 1, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 20: `art-gbp` revision 1, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 21: `art-2pf` revision 1, bytes `sha256:356b0fe68ec414718d519b494a3ef45dabfdec96cf42cee0325586d0289841ca`, 262 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-16x brief --snapshot 30 --head-hash sha256:77a7afc558e213374800f3e1422bdc3ea6776f8903963249d3b67420164407f4`
- A verifiable copy: `investigation --case case-16x export --kind case-report --audience internal --snapshot 30 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
