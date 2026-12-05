# Why does the synthetic lookup stall?

**Draft.** Closed as answered on 2026-12-05, but not final: Answer 2 is not validated.

Next step: `investigation --case case-2jz next` names what can be done now.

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

- Case `case-2jz`, snapshot 30, head `sha256:61f80497fa3fb7b44fb9ee4e9b16cebcdd08239566251d118032f6a09b1cc05f`. Rendered as `case-report` by `inv.export.case-report.v27` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-2jz` revision 2, status `closed`, outcome `answered`, mode `explain`.
  - Closure reason: The synthetic fixture isolates the scoped mechanism.
  - Reopen condition: A comparable scheduler-only toggle changes the result.
  - Unresolved at closure: `q-j9f` (Open: not answered yet) and `q-1jq` (Open: not answered yet).
- Question 1: `q-j9f` revision 1, recorded `open`.
- Question 2: `q-1jq` revision 1, recorded `open`.
- Answer 1: `concl-14q` revision 3, recorded `validated`, accepted with review `rev-v27` revision 1.
  - Reviewed basis: `sha256:5647d439306e3cc1e06dcb54317c9d25e9b21ce0c78537a677d6c1eb9f0b9aca`
  - Confidence: not assessed.
- Answer 2: `concl-1ft` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Explanation 1: `hyp-3ql` revision 1, recorded `proposed`.
- Explanation 2: `hyp-g7q` revision 1, recorded `proposed`.
- Observation 1: `obs-1xd` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-19j` revision 1 of source `src-1z9` revision 1.
- Observation 2: `obs-122` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2uh` revision 1 of source `src-1z9` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 3: `obs-26x` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-3nq` revision 1 of source `src-2pq` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 4: `obs-2f1` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-1u0` revision 1 of source `src-1vv` revision 1.
  - Extraction method: Read the reported timeout count.
- Observation 5: `obs-7w3` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-1ia` revision 1 of source `src-1lk` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Plan 1: `inq-2rt` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Compare a slow/control pair and the synthetic toggle sequence.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Run 1: `run-2oq` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `observational`.
  - Purpose: Measure the slow capture.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 2: `run-2kh` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Enable release before await.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 3: `run-w2z` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Read the scheduler-only capture.
  - Environment: build-7c2b and bypassed callback queue.
- Run 4: `run-3dl` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Revert the named toggle.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 5: `run-1tv` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `invalid`, evidence kind `observational`.
  - Purpose: Inspect trace with an unmapped, jumping clock.
  - Environment: Unaligned wall clock.
- Review 1: `rev-v27` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-14q` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read the retained captures for the control, toggle, and reversal.
  - Basis digest: `sha256:5647d439306e3cc1e06dcb54317c9d25e9b21ce0c78537a677d6c1eb9f0b9aca`
- Review 2: `rev-36s` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-14q` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the validated conclusion's captures and their recorded fields.
- Retrospective 1: `retro-nwx` revision 1, describes the case at sequence 29, head `sha256:ebe920879c04220e6865c06fbda8398460b5a3f755f2b35a5c881250939f095c`.
  - Method attempted: Compare a slow/control pair and a bounded toggle/reversal
  - Effective step: The compatible toggle and reversal distinguished the connection-hold mechanism. (support `obs-122`, `obs-26x`, `obs-7w3`)
  - Invalid or misleading step: The unmapped clock could not order events. (support `run-1tv`)
  - Residual unknown: The scheduler's independent contribution under a compatible build.
  - No reusable lesson: The result is scoped to a synthetic workload.
- Source 1: `src-1z9` revision 1, trace-slow.json / trace-slow.json.
  - File 1 (original): `art-2uh` revision 1, the acquired bytes, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 2 (derivative): `art-19j` revision 1, decode_utf8 of `art-2uh` revision 1, the same bytes, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 3 (manifest): `art-hb0` revision 1, the retained import request, bytes `sha256:814c8a4647649970873ba2d8bd965cba2c07b6ad2212219d8af4f4b73bdf97a6`, 241 bytes.
- Source 2: `src-276` revision 1, trace-control.json / trace-control.json; no observation cites it.
  - File 4 (original): `art-2w0` revision 1, the acquired bytes, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 5 (derivative): `art-u5x` revision 1, decode_utf8 of `art-2w0` revision 1, the same bytes, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 6 (manifest): `art-13e` revision 1, the retained import request, bytes `sha256:766eb954768422c749a74bf22f95cc362e9b1418a2c5f28cff61c2f4447d57c2`, 247 bytes.
- Source 3: `src-27z` revision 1, pool-telemetry.json / pool-telemetry.json; no observation cites it.
  - File 7 (original): `art-27w` revision 1, the acquired bytes, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 8 (derivative): `art-3f7` revision 1, decode_utf8 of `art-27w` revision 1, the same bytes, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 9 (manifest): `art-28y` revision 1, the retained import request, bytes `sha256:be89886d88b31d6c4d47da6cf4f5490c5a8973cc4240da5937757385eda3ad8e`, 249 bytes.
- Source 4: `src-2pq` revision 1, reproduction.json / reproduction.json.
  - File 10 (original): `art-3nq` revision 1, the acquired bytes, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 11 (derivative): `art-3n0` revision 1, decode_utf8 of `art-3nq` revision 1, the same bytes, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 12 (manifest): `art-2d4` revision 1, the retained import request, bytes `sha256:3b3db3a798de10a70dde4fb47d0970d32afe49dddfb5380dcdb531bf2efcdbd4`, 246 bytes.
- Source 5: `src-1vv` revision 1, scheduler-only-test.json / scheduler-only-test.json.
  - File 13 (original): `art-1u0` revision 1, the acquired bytes, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 14 (derivative): `art-285` revision 1, decode_utf8 of `art-1u0` revision 1, the same bytes, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 15 (manifest): `art-ci5` revision 1, the retained import request, bytes `sha256:a4ab7717c71c4a3efc77df5ade34f64f1621eab6ee7512982500eeebabd9bf62`, 260 bytes.
- Source 6: `src-1lk` revision 1, revert-run.json / revert-run.json.
  - File 16 (original): `art-1ia` revision 1, the acquired bytes, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 17 (derivative): `art-2p0` revision 1, decode_utf8 of `art-1ia` revision 1, the same bytes, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 18 (manifest): `art-2p1` revision 1, the retained import request, bytes `sha256:23595e0c5c6adc82363a7fcc0d8a7c678a1bebc44c34abaaef9e36b7b4072e96`, 242 bytes.
- Source 7: `src-vkj` revision 1, trace-unmapped-clock.json / trace-unmapped-clock.json; no observation cites it.
  - File 19 (original): `art-3gd` revision 1, the acquired bytes, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 20 (derivative): `art-3qv` revision 1, decode_utf8 of `art-3gd` revision 1, the same bytes, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 21 (manifest): `art-1ap` revision 1, the retained import request, bytes `sha256:07aa94b8ecd4433d150cfcd153e9b633645614cbab49ac20aa29f8d65b92dccc`, 262 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-2jz brief --snapshot 30 --head-hash sha256:61f80497fa3fb7b44fb9ee4e9b16cebcdd08239566251d118032f6a09b1cc05f`
- A verifiable copy: `investigation --case case-2jz export --kind case-report --audience internal --snapshot 30 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
