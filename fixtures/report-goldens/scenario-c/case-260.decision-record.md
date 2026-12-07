# Queue architecture choice

**Final.** Closed as inconclusive on 2026-12-07.

This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.

- Objective: Choose a queue for the synthetic application. Why it matters: Select a maintainable queue with recoverable acknowledged jobs.

## Choice 1

**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted. Replaces Choice 3 (`dec-344`). Needs review: the limit on recovery time after acknowledged enqueue changed from at most 300 seconds to at most 60 seconds after it was written. Not reviewed.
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

- Case `case-260`, snapshot 46, head `sha256:0fd804ff64752a000addfeeabea56191bbfc4abf64cb85835ca1348b61a1434e`. Rendered as `decision-record` by `inv.export.decision-record.v20` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-260` revision 2, status `closed`, outcome `inconclusive`, mode `evaluate`.
  - Decision relevance: Select a maintainable queue with recoverable acknowledged jobs.
  - Closure reason: The stricter requirement invalidated the earlier choice; the replacement remains proposed.
  - Reopen condition: A reviewed comparison addresses the 60-second threshold.
  - Unresolved at closure: `q-k7w` (Open: not answered yet).
- Question 1: `q-k7w` revision 1, recorded `open`.
  - Context: Known synthetic workload; no universal winner.
- Question 2: `q-36x` revision 1, recorded `open`.
- Choice 1: `dec-1l6` revision 1, recorded `proposed`, supersedes `dec-344` revision 2.
  - Confidence: not assessed.
- Choice 2: `dec-g7n` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Choice 3: `dec-344` revision 3, recorded `superseded`, accepted with review `rev-3oj` revision 1, superseded by `dec-1l6` revision 1.
  - Confidence: not assessed.
- Assumption 1: `asm-3g5` revision 1, recorded `unassessed`.
- Option 1: `opt-1px` revision 2, recorded `eligible`.
- Option 2: `opt-3hh` revision 2, recorded `eligible`.
- Option 3: `opt-2fv` revision 2, recorded `eligible`.
- Criterion 1: `crit-23x` revision 2, recorded `active`.
- Criterion 2: `crit-145` revision 1, recorded `active`.
- Criterion 3: `crit-1rf` revision 1, recorded `active`.
- Criterion 4: `crit-qan` revision 1, recorded `active`.
- Criterion 5: `crit-3go` revision 1, recorded `active`.
- Criterion 6: `crit-1hp` revision 2, recorded `retired`.
- Comparison 1: `cmp-url` revision 1, effective `needs_review`.
- Comparison 2: `cmp-2nk` revision 1.
- Comparison 3: `cmp-33c` revision 1.
- Comparison 4: `cmp-yla` revision 1.
- Comparison 5: `cmp-1ci` revision 1.
- Comparison 6: `cmp-qlx` revision 1.
- Comparison 7: `cmp-2t2` revision 1, effective `needs_review`.
- Comparison 8: `cmp-2e1` revision 1.
- Comparison 9: `cmp-1lu` revision 1.
- Comparison 10: `cmp-1al` revision 1, effective `needs_review`.
- Comparison 11: `cmp-22j` revision 1.
- Comparison 12: `cmp-2w2` revision 1.
- Comparison 13: `cmp-2ay` revision 1.
- Comparison 14: `cmp-1s1` revision 1.
- Comparison 15: `cmp-3cu` revision 1.
- Observation 1: `obs-2bk` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1lc` revision 1 of source `src-xz5` revision 1.
  - Extraction method: Read recovery_p95.value from retained synthetic trial JSON.
- Observation 2: `obs-2w1` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-13x` revision 1 of source `src-zrd` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 3: `obs-tis` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-13x` revision 1 of source `src-zrd` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 4: `obs-2hj` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-13x` revision 1 of source `src-zrd` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Review 1: `rev-3oj` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-344` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:41b5be611fcb6e292be08c2b45f6fbaee7865249343041701a933b3ba0089962`
- Review 2: `rev-299` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-g7n` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:f77cbdf46f8e2cbe1fde8b34c6ef6729cee2618c48d4432095278107a4f9eeda`
- Review 3: `rev-1iu` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `dec-344` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the accepted decision's comparisons and conditions.
- Retrospective 1: `retro-2sz` revision 1, describes the case at sequence 45, head `sha256:dea14ad84d1581bb7ad6980595791806957599e752be885e1cf1c7b6dfaf948b`.
  - Method attempted: Inspect synthetic recovery trials and bounded enqueue samples
  - Effective step: Retained and checked the recovery-time source (support `obs-2bk`)
  - Residual unknown: Independent zero-loss verification and peak-traffic costs remain unavailable
  - Residual unknown: The revised 60-second threshold requires a fresh comparison
  - No reusable lesson: Synthetic evidence alone does not establish a transferable method
- Source 1: `src-xz5` revision 1, recovery-tests.json.
  - File 1 (original): `art-1lc` revision 1, the acquired bytes, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 2 (derivative): `art-g4q` revision 1, decode_utf8 of `art-1lc` revision 1, the same bytes, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 3 (manifest): `art-1ib` revision 1, the retained import request, bytes `sha256:85e9d8c14bf9c678f13ffffe4d369f307d335cb99624801f6a41988a529d0074`, 419 bytes.
- Source 2: `src-zrd` revision 1, benchmark-samples.json.
  - File 4 (original): `art-13x` revision 1, the acquired bytes, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 5 (derivative): `art-30u` revision 1, decode_utf8 of `art-13x` revision 1, the same bytes, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 6 (manifest): `art-kch` revision 1, the retained import request, bytes `sha256:8b002cbf052e16a8200b111d47679cb271d6b22843c8f51f0f06ea000b6f6b44`, 396 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-260 brief --snapshot 46 --head-hash sha256:0fd804ff64752a000addfeeabea56191bbfc4abf64cb85835ca1348b61a1434e`
- A verifiable copy: `investigation --case case-260 export --kind decision-record --audience internal --snapshot 46 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
