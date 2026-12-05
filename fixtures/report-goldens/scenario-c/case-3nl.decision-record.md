# Queue architecture choice

**Final.** Closed as inconclusive on 2026-12-05.

This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.

- Objective: Choose a queue for the synthetic application. Why it matters: Select a maintainable queue with recoverable acknowledged jobs.

## Choice 1

**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted. Replaces Choice 3 (`dec-1si`). Needs review: the limit on recovery time after acknowledged enqueue changed from at most 300 seconds to at most 60 seconds after it was written. Not reviewed.
- Answers: Which queue design should the application use?
- Trade-off: The benchmark suggests higher enqueue latency; costs are estimates.
- Consequence: Retain the existing database queue pending the hard-condition check.
- Expected outcome: A maintainable queue for the stated workload. Check when: After an independent failure test.

### Why

- Condition to verify, Recovery time after acknowledged enqueue: Reassess 110 seconds against the stricter 60-second limit.
- Condition to verify, No acknowledged job is lost: Independently verify no acknowledged job is lost.

### Evidence

Measured `110 seconds`. `recovery-tests.json` at JSON pointer `/results/database_queue/recovery_p95/value`, no quote; selector verified. How it was read: Read recovery_p95.value from retained synthetic trial JSON.
- Limitation: This value is a p95; the observation schema does not separately attest that statistic.
- Quality: 30 synthetic trials.

### Options considered

All three options are eligible: nothing recorded rules any of them out.

| Option | Recovery time after acknowledged enqueue (hard, at most 60 seconds) | No acknowledged job is lost (hard) | Operational cost estimate (soft) | Enqueue latency (small synthetic benchmark) (soft, weight 2) | Team implementation effort (soft, weight 3) |
|---|---|---|---|---|---|
| **Retain database-backed queue (do-nothing baseline)**, chosen | meets: 110 seconds; needs review | unknown | unknown | partly meets: 42 milliseconds; its evidence is not verified | unknown |
| Adopt managed queue | unknown; needs review | unknown | unknown | partly meets: 35 milliseconds; its evidence is not verified | unknown |
| Run dedicated broker | unknown; needs review | unknown | unknown | partly meets: 31 milliseconds; its evidence is not verified | unknown |

- Recovery time after acknowledged enqueue, Adopt managed queue: managed queue lacks the required recovery measurement.
- Recovery time after acknowledged enqueue, Run dedicated broker: dedicated broker lacks the required recovery measurement.
- No acknowledged job is lost, Retain database-backed queue (do-nothing baseline): Independent verification of loss is missing.
- No acknowledged job is lost, Adopt managed queue and Run dedicated broker: The full failure model is not independently established.
- Unknown on the soft criteria: Operational cost estimate: Traffic and cost are estimates; Production cost is not measured. Team implementation effort: Team-effort figures are unverified estimates.

### Caveats and what would change this

- Would change it: A peak-traffic cost measurement favors the managed queue.
- It assumes: Traffic stays below 2500000 jobs per day. Unassessed. If not: The estimated cost ordering may change above this level.
- Reopen when: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.
- A challenge to the earlier decision found gaps: The alternatives were never tested under the failure model the recovery trial used.

## Choice 2

**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted. Needs review: the limit on recovery time after acknowledged enqueue changed from at most 300 seconds to at most 60 seconds after it was written. Reviewed once (supports it), in a separate session that saw the answer.
- Reviewer's caveats: No independent proof of zero job loss. Cost and peak traffic remain uncertain.
- Question, trade-offs and consequences, evidence and options considered: the same as Choice 1.

### Why

- Conditions to verify: none; it treats every hard criterion as settled.

### Caveats and what would change this

- Would change it: A peak-traffic cost measurement favors the managed queue.
- It assumes: Traffic stays below 2500000 jobs per day. Unassessed. If not: The estimated cost ordering may change above this level.
- Reopen when: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.

## Earlier decisions

- Retain database-backed queue (do-nothing baseline): accepted on two conditions, then replaced by Choice 1. Reason: Recovery requirement changed; preserve the original decision.

## Appendix: records and verification

- Case `case-3nl`, snapshot 46, head `sha256:f40a4de563321b39928d093b2060759bc0a88e634dc82704e19f64889808f3fa`. Rendered as `decision-record` by `inv.export.decision-record.v20` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-3nl` revision 2, status `closed`, outcome `inconclusive`, mode `evaluate`.
  - Decision relevance: Select a maintainable queue with recoverable acknowledged jobs.
  - Closure reason: The stricter requirement invalidated the earlier choice; the replacement remains proposed.
  - Reopen condition: A reviewed comparison addresses the 60-second threshold.
  - Unresolved at closure: `q-2w3` (Open: not answered yet).
- Question 1: `q-2w3` revision 1, recorded `open`.
  - Context: Known synthetic workload; no universal winner.
- Question 2: `q-36x` revision 1, recorded `open`.
- Choice 1: `dec-2ce` revision 1, recorded `proposed`, supersedes `dec-1si` revision 2.
  - Confidence: not assessed.
- Choice 2: `dec-3g0` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Choice 3: `dec-1si` revision 3, recorded `superseded`, accepted with review `rev-39t` revision 1, superseded by `dec-2ce` revision 1.
  - Confidence: not assessed.
- Assumption 1: `asm-1p6` revision 1, recorded `unassessed`.
- Option 1: `opt-3le` revision 2, recorded `eligible`.
- Option 2: `opt-380` revision 2, recorded `eligible`.
- Option 3: `opt-1ua` revision 2, recorded `eligible`.
- Criterion 1: `crit-1ec` revision 2, recorded `active`.
- Criterion 2: `crit-2r3` revision 1, recorded `active`.
- Criterion 3: `crit-194` revision 1, recorded `active`.
- Criterion 4: `crit-31g` revision 1, recorded `active`.
- Criterion 5: `crit-1jy` revision 1, recorded `active`.
- Criterion 6: `crit-280` revision 2, recorded `retired`.
- Comparison 1: `cmp-2vy` revision 1, effective `needs_review`.
- Comparison 2: `cmp-2wm` revision 1.
- Comparison 3: `cmp-483` revision 1.
- Comparison 4: `cmp-2eh` revision 1.
- Comparison 5: `cmp-2b0` revision 1.
- Comparison 6: `cmp-t4q` revision 1.
- Comparison 7: `cmp-e4g` revision 1, effective `needs_review`.
- Comparison 8: `cmp-2ng` revision 1.
- Comparison 9: `cmp-2e9` revision 1.
- Comparison 10: `cmp-1nd` revision 1, effective `needs_review`.
- Comparison 11: `cmp-2mh` revision 1.
- Comparison 12: `cmp-2wv` revision 1.
- Comparison 13: `cmp-2wg` revision 1.
- Comparison 14: `cmp-3kx` revision 1.
- Comparison 15: `cmp-u1j` revision 1.
- Observation 1: `obs-36m` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3fn` revision 1 of source `src-2tz` revision 1.
  - Extraction method: Read recovery_p95.value from retained synthetic trial JSON.
- Observation 2: `obs-8hg` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-34v` revision 1 of source `src-2f0` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 3: `obs-15r` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-34v` revision 1 of source `src-2f0` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 4: `obs-3sa` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-34v` revision 1 of source `src-2f0` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Review 1: `rev-39t` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-1si` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:76bff9c0c073df6a962d612f1918ca4fa46ab97fdf1280f3efb4b24bf90a44ec`
- Review 2: `rev-dv6` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-3g0` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:6b893988ae4f8e661355de3697a004e6372ab091720c4bdf173e9830a3a90e23`
- Review 3: `rev-bnq` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `dec-1si` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the accepted decision's comparisons and conditions.
- Retrospective 1: `retro-3s7` revision 1, describes the case at sequence 45, head `sha256:3195ed266236ee06914ace89a80b1da759bc24a0ccbb59172d6565545a55e554`.
  - Method attempted: Inspect synthetic recovery trials and bounded enqueue samples
  - Effective step: Retained and checked the recovery-time source (support `obs-36m`)
  - Residual unknown: Independent zero-loss verification and peak-traffic costs remain unavailable
  - Residual unknown: The revised 60-second threshold requires a fresh comparison
  - No reusable lesson: Synthetic evidence alone does not establish a transferable method
- Source 1: `src-2tz` revision 1, recovery-tests.json.
  - File 1 (original): `art-3fn` revision 1, the acquired bytes, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 2 (derivative): `art-2j6` revision 1, decode_utf8 of `art-3fn` revision 1, the same bytes, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 3 (manifest): `art-3jc` revision 1, the retained import request, bytes `sha256:0f27214d74a8bb1d85ee0970b69a2db66357e759fb374237ccf810b817ed404c`, 419 bytes.
- Source 2: `src-2f0` revision 1, benchmark-samples.json.
  - File 4 (original): `art-34v` revision 1, the acquired bytes, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 5 (derivative): `art-rcy` revision 1, decode_utf8 of `art-34v` revision 1, the same bytes, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 6 (manifest): `art-3u1` revision 1, the retained import request, bytes `sha256:5cba43ca2d30d40cd6e6fcaeea6d1afa8348672f9d952509c9db34751ab08821`, 396 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-3nl brief --snapshot 46 --head-hash sha256:f40a4de563321b39928d093b2060759bc0a88e634dc82704e19f64889808f3fa`
- A verifiable copy: `investigation --case case-3nl export --kind decision-record --audience internal --snapshot 46 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
