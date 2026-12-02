# Queue architecture choice

**Final.** Closed as inconclusive on 2026-12-02.

This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.

- Objective: Choose a queue for the synthetic application.

## Choice 1

**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted. Replaces Choice 3. Needs review: Recovery time after acknowledged enqueue changed after it was written. Not reviewed.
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
- Operational cost estimate, Retain database-backed queue (do-nothing baseline): Traffic and cost are estimates.
- Operational cost estimate, Adopt managed queue and Run dedicated broker: Production cost is not measured.
- Team implementation effort, Retain database-backed queue (do-nothing baseline), Adopt managed queue and Run dedicated broker: Team-effort figures are unverified estimates.

### Caveats and what would change this

- Would change it: A peak-traffic cost measurement favors the managed queue.
- It assumes: Traffic stays below 2500000 jobs per day. Unassessed. If not: The estimated cost ordering may change above this level.
- Reopen when: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.
- Out of date: the comparisons against Recovery time after acknowledged enqueue, which the decision rests on.
- A challenge to the earlier decision found gaps: The alternatives were never tested under the failure model the recovery trial used.

## Choice 2

**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted. Needs review: Recovery time after acknowledged enqueue changed after it was written. Reviewed once (supports it), in a separate session that saw the answer.
- Reviewer's caveats: No independent proof of zero job loss. Cost and peak traffic remain uncertain.
- Question, trade-offs and consequences, evidence and options considered: the same as Choice 1.

### Why

- Conditions to verify: none; it treats every hard criterion as settled.

### Caveats and what would change this

- Would change it: A peak-traffic cost measurement favors the managed queue.
- It assumes: Traffic stays below 2500000 jobs per day. Unassessed. If not: The estimated cost ordering may change above this level.
- Reopen when: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.
- Out of date: the comparisons against Recovery time after acknowledged enqueue, which the decision rests on.

## Earlier decisions

- Retain database-backed queue (do-nothing baseline): accepted on two conditions, then replaced by Choice 1. Reason: Recovery requirement changed; preserve the original decision.

## Appendix: records and verification

- Case `case-cvc`, snapshot 46, head `sha256:ea6b05bf351a15d071c648621f34d6f92ea326b8e7115ed7f89340eaff2a3e38`. Rendered as `decision-record` by `inv.export.decision-record.v9` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-cvc` revision 2, status `closed`, outcome `inconclusive`, mode `evaluate`.
  - Decision relevance: Select a maintainable queue with recoverable acknowledged jobs.
  - Closure reason: The stricter requirement invalidated the earlier choice; the replacement remains proposed.
  - Reopen condition: A reviewed comparison addresses the 60-second threshold.
  - Unresolved at closure: `q-97s` (Open: not answered yet).
- Question 1: `q-97s` revision 1, recorded `open`.
  - Context: Known synthetic workload; no universal winner.
- Question 2: `q-uek` revision 1, recorded `open`.
- Choice 1: `dec-2hn` revision 1, recorded `proposed`, supersedes `dec-1wd` revision 2.
  - Confidence: not assessed.
- Choice 2: `dec-21j` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Choice 3: `dec-1wd` revision 3, recorded `superseded`, accepted with review `rev-2l3` revision 1, superseded by `dec-2hn` revision 1.
  - Confidence: not assessed.
- Assumption 1: `asm-2jd` revision 1, recorded `unassessed`.
- Option 1: `opt-11q` revision 2, recorded `eligible`.
- Option 2: `opt-2g3` revision 2, recorded `eligible`.
- Option 3: `opt-3ex` revision 2, recorded `eligible`.
- Criterion 1: `crit-21d` revision 2, recorded `active`.
- Criterion 2: `crit-2fy` revision 1, recorded `active`.
- Criterion 3: `crit-2wm` revision 1, recorded `active`.
- Criterion 4: `crit-3m0` revision 1, recorded `active`.
- Criterion 5: `crit-3c3` revision 1, recorded `active`.
- Criterion 6: `crit-5zt` revision 2, recorded `retired`.
- Comparison 1: `cmp-1cu` revision 1, effective `needs_review`.
- Comparison 2: `cmp-38t` revision 1.
- Comparison 3: `cmp-1z7` revision 1.
- Comparison 4: `cmp-1xo` revision 1.
- Comparison 5: `cmp-2cc` revision 1.
- Comparison 6: `cmp-3ag` revision 1.
- Comparison 7: `cmp-2uz` revision 1, effective `needs_review`.
- Comparison 8: `cmp-36w` revision 1.
- Comparison 9: `cmp-18u` revision 1.
- Comparison 10: `cmp-1ip` revision 1, effective `needs_review`.
- Comparison 11: `cmp-3t2` revision 1.
- Comparison 12: `cmp-3qd` revision 1.
- Comparison 13: `cmp-1uy` revision 1.
- Comparison 14: `cmp-9nd` revision 1.
- Comparison 15: `cmp-341` revision 1.
- Observation 1: `obs-37r` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1xl` revision 1 of source `src-2m3` revision 1.
  - Extraction method: Read recovery_p95.value from retained synthetic trial JSON.
- Observation 2: `obs-gfl` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-61y` revision 1 of source `src-2qa` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 3: `obs-2g3` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-61y` revision 1 of source `src-2qa` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 4: `obs-ly3` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-61y` revision 1 of source `src-2qa` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Review 1: `rev-2l3` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-1wd` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:859756d7c22a7e869632c09211333b752a70b1fbc08fc7fbee2ec768bb1148dc`
- Review 2: `rev-3pn` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-21j` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:42bca2bd7d27bf6adc78322880314820a7f4b9def9944de8a0c154e51ec57dad`
- Review 3: `rev-3ib` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `dec-1wd` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the accepted decision's comparisons and conditions.
- Retrospective 1: `retro-o2d` revision 1, describes the case at sequence 45, head `sha256:f25dc5b39c84170f96f9129912be3ed0bc31cf5a44fc905f0c6ff11771022031`.
  - Method attempted: Inspect synthetic recovery trials and bounded enqueue samples
  - Effective step: Retained and checked the recovery-time source (support `obs-37r`)
  - Residual unknown: Independent zero-loss verification and peak-traffic costs remain unavailable
  - Residual unknown: The revised 60-second threshold requires a fresh comparison
  - No reusable lesson: Synthetic evidence alone does not establish a transferable method
- Source 1: `src-2m3` revision 1, recovery-tests.json.
  - File 1: `art-1xl` revision 1, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 2: `art-bpo` revision 1, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 3: `art-1md` revision 1, bytes `sha256:4ad72594968a358f857e1a3bf56b4900ec4b508d9ab988ca599af8035bb36848`, 419 bytes.
- Source 2: `src-2qa` revision 1, benchmark-samples.json.
  - File 4: `art-61y` revision 1, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 5: `art-2xr` revision 1, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 6: `art-3c1` revision 1, bytes `sha256:1f70f892786db164f8a7a8485a6c9e078f297957275a4701d3dff27e1b762771`, 396 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-cvc brief --snapshot 46 --head-hash sha256:ea6b05bf351a15d071c648621f34d6f92ea326b8e7115ed7f89340eaff2a3e38`
