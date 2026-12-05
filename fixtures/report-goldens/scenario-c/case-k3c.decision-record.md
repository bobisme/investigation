# Queue architecture choice

**Final.** Closed as inconclusive on 2026-12-05.

This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.

- Objective: Choose a queue for the synthetic application. Why it matters: Select a maintainable queue with recoverable acknowledged jobs.

## Choice 1

**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted. Replaces Choice 3 (`dec-t6p`). Needs review: the limit on recovery time after acknowledged enqueue changed from at most 300 seconds to at most 60 seconds after it was written. Not reviewed.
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

- Case `case-k3c`, snapshot 46, head `sha256:20c1327733d09cdfbd028a6a4e95dbc01013ca05df93f87d8d4de81c4ded4cf8`. Rendered as `decision-record` by `inv.export.decision-record.v20` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-k3c` revision 2, status `closed`, outcome `inconclusive`, mode `evaluate`.
  - Decision relevance: Select a maintainable queue with recoverable acknowledged jobs.
  - Closure reason: The stricter requirement invalidated the earlier choice; the replacement remains proposed.
  - Reopen condition: A reviewed comparison addresses the 60-second threshold.
  - Unresolved at closure: `q-33g` (Open: not answered yet).
- Question 1: `q-33g` revision 1, recorded `open`.
  - Context: Known synthetic workload; no universal winner.
- Question 2: `q-327` revision 1, recorded `open`.
- Choice 1: `dec-1hw` revision 1, recorded `proposed`, supersedes `dec-t6p` revision 2.
  - Confidence: not assessed.
- Choice 2: `dec-2wa` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Choice 3: `dec-t6p` revision 3, recorded `superseded`, accepted with review `rev-po4` revision 1, superseded by `dec-1hw` revision 1.
  - Confidence: not assessed.
- Assumption 1: `asm-1xv` revision 1, recorded `unassessed`.
- Option 1: `opt-1d5` revision 2, recorded `eligible`.
- Option 2: `opt-10y` revision 2, recorded `eligible`.
- Option 3: `opt-2xm` revision 2, recorded `eligible`.
- Criterion 1: `crit-2ry` revision 2, recorded `active`.
- Criterion 2: `crit-1r6` revision 1, recorded `active`.
- Criterion 3: `crit-1pw` revision 1, recorded `active`.
- Criterion 4: `crit-334` revision 1, recorded `active`.
- Criterion 5: `crit-2jv` revision 1, recorded `active`.
- Criterion 6: `crit-hb5` revision 2, recorded `retired`.
- Comparison 1: `cmp-226` revision 1, effective `needs_review`.
- Comparison 2: `cmp-2g2` revision 1.
- Comparison 3: `cmp-14o` revision 1.
- Comparison 4: `cmp-3my` revision 1.
- Comparison 5: `cmp-2ht` revision 1.
- Comparison 6: `cmp-2zg` revision 1.
- Comparison 7: `cmp-100` revision 1, effective `needs_review`.
- Comparison 8: `cmp-3vn` revision 1.
- Comparison 9: `cmp-1hs` revision 1.
- Comparison 10: `cmp-12g` revision 1, effective `needs_review`.
- Comparison 11: `cmp-36c` revision 1.
- Comparison 12: `cmp-3im` revision 1.
- Comparison 13: `cmp-374` revision 1.
- Comparison 14: `cmp-25b` revision 1.
- Comparison 15: `cmp-247` revision 1.
- Observation 1: `obs-4jj` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3lr` revision 1 of source `src-1gu` revision 1.
  - Extraction method: Read recovery_p95.value from retained synthetic trial JSON.
- Observation 2: `obs-32b` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-aj8` revision 1 of source `src-2ap` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 3: `obs-nkd` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-aj8` revision 1 of source `src-2ap` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 4: `obs-fwx` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-aj8` revision 1 of source `src-2ap` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Review 1: `rev-po4` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-t6p` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:fc614d9562e11b0aca04f69fe5acb744adc9d6be834b721c4eb6f53f277ccf89`
- Review 2: `rev-31q` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-2wa` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:a724918d13264236d821b3e1c4a4bccd90c3c76782abc7382bf5ad47fa7cdeef`
- Review 3: `rev-21q` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `dec-t6p` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the accepted decision's comparisons and conditions.
- Retrospective 1: `retro-3tm` revision 1, describes the case at sequence 45, head `sha256:257599c869ac664a10e855371cb83608429c7ce2e72aa8e87893e1e92d08259a`.
  - Method attempted: Inspect synthetic recovery trials and bounded enqueue samples
  - Effective step: Retained and checked the recovery-time source (support `obs-4jj`)
  - Residual unknown: Independent zero-loss verification and peak-traffic costs remain unavailable
  - Residual unknown: The revised 60-second threshold requires a fresh comparison
  - No reusable lesson: Synthetic evidence alone does not establish a transferable method
- Source 1: `src-1gu` revision 1, recovery-tests.json.
  - File 1 (original): `art-3lr` revision 1, the acquired bytes, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 2 (derivative): `art-364` revision 1, decode_utf8 of `art-3lr` revision 1, the same bytes, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 3 (manifest): `art-gdh` revision 1, the retained import request, bytes `sha256:233c6c6e4c41fc3092703484da0c9eb9e3e0d808427c23460cefee655577dc8b`, 419 bytes.
- Source 2: `src-2ap` revision 1, benchmark-samples.json.
  - File 4 (original): `art-aj8` revision 1, the acquired bytes, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 5 (derivative): `art-bav` revision 1, decode_utf8 of `art-aj8` revision 1, the same bytes, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 6 (manifest): `art-d2s` revision 1, the retained import request, bytes `sha256:b6268dcfd97ddfb9d166b4d2b9923e95f908e3346c2979010e43e79705a97971`, 396 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-k3c brief --snapshot 46 --head-hash sha256:20c1327733d09cdfbd028a6a4e95dbc01013ca05df93f87d8d4de81c4ded4cf8`
- A verifiable copy: `investigation --case case-k3c export --kind decision-record --audience internal --snapshot 46 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
