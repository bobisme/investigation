# Why does the synthetic lookup stall?

**Draft.** Closed as answered on 2026-12-05, but not final: Answer 2 is not validated.

Next step: `investigation --case case-zrr next` names what can be done now.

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

- Case `case-zrr`, snapshot 30, head `sha256:53d1e978b108eb3cb15f85d05b219451ad1770e65862c77f661e6cf39af3854e`. Rendered as `case-report` by `inv.export.case-report.v27` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-zrr` revision 2, status `closed`, outcome `answered`, mode `explain`.
  - Closure reason: The synthetic fixture isolates the scoped mechanism.
  - Reopen condition: A comparable scheduler-only toggle changes the result.
  - Unresolved at closure: `q-1u5` (Open: not answered yet) and `q-3qw` (Open: not answered yet).
- Question 1: `q-1u5` revision 1, recorded `open`.
- Question 2: `q-3qw` revision 1, recorded `open`.
- Answer 1: `concl-ztj` revision 3, recorded `validated`, accepted with review `rev-nzj` revision 1.
  - Reviewed basis: `sha256:f97005b107dc1aebe66896eb79489d0e149da456a8bfb6858f66f9572c0c00e4`
  - Confidence: not assessed.
- Answer 2: `concl-2na` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Explanation 1: `hyp-1z2` revision 1, recorded `proposed`.
- Explanation 2: `hyp-35u` revision 1, recorded `proposed`.
- Observation 1: `obs-283` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2w6` revision 1 of source `src-mec` revision 1.
- Observation 2: `obs-a03` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-177` revision 1 of source `src-mec` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 3: `obs-3gn` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-mcx` revision 1 of source `src-15e` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 4: `obs-2cu` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-2yt` revision 1 of source `src-2w7` revision 1.
  - Extraction method: Read the reported timeout count.
- Observation 5: `obs-3nd` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-3aq` revision 1 of source `src-37a` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Plan 1: `inq-3nr` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Compare a slow/control pair and the synthetic toggle sequence.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Run 1: `run-389` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `observational`.
  - Purpose: Measure the slow capture.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 2: `run-3bc` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Enable release before await.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 3: `run-1uv` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Read the scheduler-only capture.
  - Environment: build-7c2b and bypassed callback queue.
- Run 4: `run-1at` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Revert the named toggle.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 5: `run-10r` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `invalid`, evidence kind `observational`.
  - Purpose: Inspect trace with an unmapped, jumping clock.
  - Environment: Unaligned wall clock.
- Review 1: `rev-nzj` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-ztj` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read the retained captures for the control, toggle, and reversal.
  - Basis digest: `sha256:f97005b107dc1aebe66896eb79489d0e149da456a8bfb6858f66f9572c0c00e4`
- Review 2: `rev-u2k` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-ztj` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the validated conclusion's captures and their recorded fields.
- Retrospective 1: `retro-24e` revision 1, describes the case at sequence 29, head `sha256:2cdc4eb9807e5b5adef9ac71b8bff3698c1c25f4c3c1b55aeb7c15d2c4738ac2`.
  - Method attempted: Compare a slow/control pair and a bounded toggle/reversal
  - Effective step: The compatible toggle and reversal distinguished the connection-hold mechanism. (support `obs-a03`, `obs-3gn`, `obs-3nd`)
  - Invalid or misleading step: The unmapped clock could not order events. (support `run-10r`)
  - Residual unknown: The scheduler's independent contribution under a compatible build.
  - No reusable lesson: The result is scoped to a synthetic workload.
- Source 1: `src-mec` revision 1, trace-slow.json / trace-slow.json.
  - File 1 (original): `art-177` revision 1, the acquired bytes, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 2 (derivative): `art-2w6` revision 1, decode_utf8 of `art-177` revision 1, the same bytes, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 3 (manifest): `art-2vg` revision 1, the retained import request, bytes `sha256:aae5a182049c9316707c043078b217ac2f34bb246a6e8b7fbff0a144de6347ee`, 241 bytes.
- Source 2: `src-2cf` revision 1, trace-control.json / trace-control.json; no observation cites it.
  - File 4 (original): `art-1c4` revision 1, the acquired bytes, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 5 (derivative): `art-1ax` revision 1, decode_utf8 of `art-1c4` revision 1, the same bytes, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 6 (manifest): `art-1z8` revision 1, the retained import request, bytes `sha256:6a01901e8b55653bbeb68f47919dddb4383439505e2430271fa2aea14ab7488b`, 247 bytes.
- Source 3: `src-26p` revision 1, pool-telemetry.json / pool-telemetry.json; no observation cites it.
  - File 7 (original): `art-2a3` revision 1, the acquired bytes, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 8 (derivative): `art-2kx` revision 1, decode_utf8 of `art-2a3` revision 1, the same bytes, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 9 (manifest): `art-3pm` revision 1, the retained import request, bytes `sha256:e3a158626ea8b1a99615cece6cee2792fda9b426f35e0d5a23f997401cb4d759`, 249 bytes.
- Source 4: `src-15e` revision 1, reproduction.json / reproduction.json.
  - File 10 (original): `art-mcx` revision 1, the acquired bytes, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 11 (derivative): `art-3b8` revision 1, decode_utf8 of `art-mcx` revision 1, the same bytes, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 12 (manifest): `art-3s9` revision 1, the retained import request, bytes `sha256:f28bf740f2844a93ea3bf6617ab430c4f2fcc3c8cfe73a7bfabd5f5f60293c6a`, 246 bytes.
- Source 5: `src-2w7` revision 1, scheduler-only-test.json / scheduler-only-test.json.
  - File 13 (original): `art-2yt` revision 1, the acquired bytes, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 14 (derivative): `art-3ui` revision 1, decode_utf8 of `art-2yt` revision 1, the same bytes, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 15 (manifest): `art-1vd` revision 1, the retained import request, bytes `sha256:6bdc995fb70f486960d87c3ff840db80d8d5d880f8f09fa00dc6ab7e3ac533a0`, 260 bytes.
- Source 6: `src-37a` revision 1, revert-run.json / revert-run.json.
  - File 16 (original): `art-3aq` revision 1, the acquired bytes, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 17 (derivative): `art-1v6` revision 1, decode_utf8 of `art-3aq` revision 1, the same bytes, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 18 (manifest): `art-1sd` revision 1, the retained import request, bytes `sha256:e2026ae2f0aafa608c8c8a6a4664887d5290f74c7019df81dca2bce46f4a7c67`, 242 bytes.
- Source 7: `src-1iu` revision 1, trace-unmapped-clock.json / trace-unmapped-clock.json; no observation cites it.
  - File 19 (original): `art-2iq` revision 1, the acquired bytes, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 20 (derivative): `art-2q0` revision 1, decode_utf8 of `art-2iq` revision 1, the same bytes, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 21 (manifest): `art-rgv` revision 1, the retained import request, bytes `sha256:b2fe852be26722d593ee8f4506c9853b5edbdc2db903145576b8164bc81c5d18`, 262 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-zrr brief --snapshot 30 --head-hash sha256:53d1e978b108eb3cb15f85d05b219451ad1770e65862c77f661e6cf39af3854e`
- A verifiable copy: `investigation --case case-zrr export --kind case-report --audience internal --snapshot 30 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
