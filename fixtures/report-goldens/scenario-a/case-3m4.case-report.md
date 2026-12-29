# Why does the synthetic lookup stall?

**Draft.** Closed as answered on 2026-12-29, but not final: Answer 2 is not validated.

Next step: `investigation --case case-3m4 next` names what can be done now.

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

- Case `case-3m4`, snapshot 30, head `sha256:aca1184695a7fe3feda0bdb2daad41a4dc98d69ab238d51c34cb9f9d8640fc03`. Rendered as `case-report` by `inv.export.case-report.v30` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-3m4` revision 2, status `closed`, outcome `answered`, mode `explain`.
  - Closure reason: The synthetic fixture isolates the scoped mechanism.
  - Reopen condition: A comparable scheduler-only toggle changes the result.
  - Unresolved at closure: `q-16g` (Open: not answered yet) and `q-2uf` (Open: not answered yet).
- Question 1: `q-16g` revision 1, recorded `open`.
- Question 2: `q-2uf` revision 1, recorded `open`.
- Answer 1: `concl-1d1` revision 3, recorded `validated`, accepted with review `rev-2k6` revision 1.
  - Reviewed basis: `sha256:0c31404a0587715f0e524e23cb369dadb15cd883c530d9ba95cbb29d766df4db`
  - Confidence: not assessed.
- Answer 2: `concl-2ny` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Explanation 1: `hyp-1uf` revision 1, recorded `proposed`.
- Explanation 2: `hyp-mgh` revision 1, recorded `proposed`.
- Observation 1: `obs-gwf` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-efy` revision 1 of source `src-2bs` revision 1.
- Observation 2: `obs-11q` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2ko` revision 1 of source `src-2bs` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 3: `obs-1qi` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-1y6` revision 1 of source `src-u9x` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Observation 4: `obs-20l` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-3ir` revision 1 of source `src-2we` revision 1.
  - Extraction method: Read the reported timeout count.
- Observation 5: `obs-2i2` revision 1, recorded `active`, validity `valid`, evidence kind `interventional`; quotes artifact `art-1pz` revision 1 of source `src-108` revision 1.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
- Plan 1: `inq-2lk` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Compare a slow/control pair and the synthetic toggle sequence.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Run 1: `run-16j` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `observational`.
  - Purpose: Measure the slow capture.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 2: `run-3io` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Enable release before await.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 3: `run-3ou` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Read the scheduler-only capture.
  - Environment: build-7c2b and bypassed callback queue.
- Run 4: `run-1mb` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `valid`, evidence kind `interventional`.
  - Purpose: Revert the named toggle.
  - Environment: Synthetic build family build-7c2a, burst-3-40-concurrent, dataset-sim-2, /items/lookup.
- Run 5: `run-5w0` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `invalid`, evidence kind `observational`.
  - Purpose: Inspect trace with an unmapped, jumping clock.
  - Environment: Unaligned wall clock.
- Review 1: `rev-2k6` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-1d1` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read the retained captures for the control, toggle, and reversal.
  - Basis digest: `sha256:0c31404a0587715f0e524e23cb369dadb15cd883c530d9ba95cbb29d766df4db`
- Review 2: `rev-1qq` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-1d1` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the validated conclusion's captures and their recorded fields.
- Retrospective 1: `retro-3gk` revision 1, describes the case at sequence 29, head `sha256:8314cb5d4764b7ab0d168c514950ebb19afcc4bb6754aab4d7dfc7b998d60978`.
  - Method attempted: Compare a slow/control pair and a bounded toggle/reversal
  - Effective step: The compatible toggle and reversal distinguished the connection-hold mechanism. (support `obs-11q`, `obs-1qi`, `obs-2i2`)
  - Invalid or misleading step: The unmapped clock could not order events. (support `run-5w0`)
  - Residual unknown: The scheduler's independent contribution under a compatible build.
  - No reusable lesson: The result is scoped to a synthetic workload.
- Source 1: `src-2bs` revision 1, trace-slow.json / trace-slow.json.
  - File 1 (original): `art-2ko` revision 1, the acquired bytes, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 2 (derivative): `art-efy` revision 1, decode_utf8 of `art-2ko` revision 1, the same bytes, bytes `sha256:0328c40efc8eb80b187da20c6bed3c961787d4ad98ffa248515e5ef9fe113022`, 1128 bytes.
  - File 3 (manifest): `art-22y` revision 1, the retained import request, bytes `sha256:af39d024774180624d8d4353c92bb0a0ce2c4eb66ff854c01a2d9dc7c1f2ac73`, 241 bytes.
- Source 2: `src-3qz` revision 1, trace-control.json / trace-control.json; no observation cites it.
  - File 4 (original): `art-1y2` revision 1, the acquired bytes, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 5 (derivative): `art-3ew` revision 1, decode_utf8 of `art-1y2` revision 1, the same bytes, bytes `sha256:7987b07f6aea1114d8adfcd791eb68615f6954d1dc663e8d42ff5d28b78c854e`, 850 bytes.
  - File 6 (manifest): `art-2d4` revision 1, the retained import request, bytes `sha256:bcc14a71ee09fb15f47ea54019de9c55f01aa552ebccc05ca3f45666de85e43d`, 247 bytes.
- Source 3: `src-2uh` revision 1, pool-telemetry.json / pool-telemetry.json; no observation cites it.
  - File 7 (original): `art-3q6` revision 1, the acquired bytes, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 8 (derivative): `art-phq` revision 1, decode_utf8 of `art-3q6` revision 1, the same bytes, bytes `sha256:f210772491dd52b981d7907dd053fc8029d4a31ccb4ffbcf29e204f6f025d877`, 697 bytes.
  - File 9 (manifest): `art-1nr` revision 1, the retained import request, bytes `sha256:f3c696ca2b5393cdb80f85307258e021d8bb7ad4a6d59d493ed67455111c640d`, 249 bytes.
- Source 4: `src-u9x` revision 1, reproduction.json / reproduction.json.
  - File 10 (original): `art-1y6` revision 1, the acquired bytes, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 11 (derivative): `art-1un` revision 1, decode_utf8 of `art-1y6` revision 1, the same bytes, bytes `sha256:fb71a19df9cda2d55aa90b753b33bd3318a01c3353ce49b9d95e258e6d36c6a8`, 638 bytes.
  - File 12 (manifest): `art-mua` revision 1, the retained import request, bytes `sha256:815351427902d26f6b9474327a2caea72f5b6d49d7d3489bbed5e04f21fa8d70`, 246 bytes.
- Source 5: `src-2we` revision 1, scheduler-only-test.json / scheduler-only-test.json.
  - File 13 (original): `art-3ir` revision 1, the acquired bytes, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 14 (derivative): `art-3v5` revision 1, decode_utf8 of `art-3ir` revision 1, the same bytes, bytes `sha256:e523358b8dfa565518a5fa3f050a51c85dbbcb611600cb3b83ae0376b771c1d5`, 572 bytes.
  - File 15 (manifest): `art-2rl` revision 1, the retained import request, bytes `sha256:28b5bf08c5e302ba124f9ddf296a134a9fbe64f23fc941882364195bd82a03e5`, 260 bytes.
- Source 6: `src-108` revision 1, revert-run.json / revert-run.json.
  - File 16 (original): `art-1pz` revision 1, the acquired bytes, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 17 (derivative): `art-4og` revision 1, decode_utf8 of `art-1pz` revision 1, the same bytes, bytes `sha256:616d54b29a67bbcdabef1f4f24e2657d3f90068f5e3c7e30bf04a0795bee4bc6`, 648 bytes.
  - File 18 (manifest): `art-rrs` revision 1, the retained import request, bytes `sha256:06452570391a12a056270544f7d856c5f2ae7b24c31eeec5240e2858f23f0ef5`, 242 bytes.
- Source 7: `src-2bc` revision 1, trace-unmapped-clock.json / trace-unmapped-clock.json; no observation cites it.
  - File 19 (original): `art-16d` revision 1, the acquired bytes, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 20 (derivative): `art-15x` revision 1, decode_utf8 of `art-16d` revision 1, the same bytes, bytes `sha256:9c52a06de1a9c72c8e4ec944a4fc27011efc17eef7afc6eabd0b7a805d0a07ff`, 945 bytes.
  - File 21 (manifest): `art-14p` revision 1, the retained import request, bytes `sha256:53c605f8e309976386d3ecf1065b6547ef0fd0e30ae70096a68d05f73aae8314`, 262 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-3m4 brief --snapshot 30 --head-hash sha256:aca1184695a7fe3feda0bdb2daad41a4dc98d69ab238d51c34cb9f9d8640fc03`
- A verifiable copy: `investigation --case case-3m4 export --kind case-report --audience internal --snapshot 30 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
