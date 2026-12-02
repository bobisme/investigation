# Queue architecture choice

**Final.** Closed as inconclusive on 2026-11-27.

This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.

- Objective: Choose a queue for the synthetic application.
- Decision relevance: Select a maintainable queue with recoverable acknowledged jobs.
- Closure reason: The stricter requirement invalidated the earlier choice; the replacement remains proposed.
- Reopen condition: A reviewed comparison addresses the 60-second threshold.
- Unresolved at closure: Question 1 (Open: not answered yet).

## Questions

- Question 1: Which queue design should the application use? Open: not answered yet.
  - Context: Known synthetic workload; no universal winner.
- Question 2: How fast do the alternatives recover under the trial's failure model? Open: not answered yet.

## Original observations

- Observation 1: Measured `110` `seconds`.
  - `recovery-tests.json` at JSON pointer `/results/database_queue/recovery_p95/value` (no quote; selector verified).
  - Limitation: This value is a p95; the observation schema does not separately attest that statistic.
- Observation 2: Measured `42` `milliseconds`.
  - `benchmark-samples.json` at JSON pointer `/reported_p99/database_queue/value` (no quote; selector verified).
  - Limitation: A small sample, not production traffic.
- Observation 3: Measured `35` `milliseconds`.
  - `benchmark-samples.json` at JSON pointer `/reported_p99/managed_queue/value` (no quote; selector verified).
  - Limitation: A small sample, not production traffic.
- Observation 4: Measured `31` `milliseconds`.
  - `benchmark-samples.json` at JSON pointer `/reported_p99/dedicated_broker/value` (no quote; selector verified).
  - Limitation: A small sample, not production traffic.

## Alternatives

- Option 1: Retain database-backed queue (do-nothing baseline). Eligible.
- Option 2: Adopt managed queue. Eligible.
- Option 3: Run dedicated broker. Eligible.

## Decisions

- Choice 1: Chosen option: Retain database-backed queue (do-nothing baseline). Replaced by Choice 3.
  - Chose: Option 1 (Eligible).
  - Tradeoff: The benchmark suggests higher enqueue latency; costs are estimates.
  - Consequence: Retain the existing database queue pending the hard-condition check.
  - Expected outcome: A maintainable queue for the stated workload.
  - Reopen trigger: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.
  - Check when: After an independent failure test.
  - Change reason: Recovery requirement changed; preserve the original decision.
  - Reviewed in Review 1: in a separate session that saw the answer; it supports it. Needs review: Criterion 1 changed after it was written.
    - Reviewer's caveat: No independent proof of zero job loss.
    - Reviewer's caveat: Cost and peak traffic remain uncertain.
- Choice 2: Chosen option: Retain database-backed queue (do-nothing baseline). Proposed, not accepted.
  - Chose: Option 1 (Eligible).
  - Tradeoff: The benchmark suggests higher enqueue latency; costs are estimates.
  - Consequence: Retain the existing database queue pending the hard-condition check.
  - Expected outcome: A maintainable queue for the stated workload.
  - Reopen trigger: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.
  - Check when: After an independent failure test.
  - Review: none accepted it, so the choice is not accepted.
- Choice 3: Chosen option: Retain database-backed queue (do-nothing baseline). Proposed, not accepted. Replaces Choice 1.
  - Chose: Option 1 (Eligible).
  - Tradeoff: The benchmark suggests higher enqueue latency; costs are estimates.
  - Consequence: Retain the existing database queue pending the hard-condition check.
  - Expected outcome: A maintainable queue for the stated workload.
  - Reopen trigger: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.
  - Check when: After an independent failure test.
  - Review: none accepted it, so the choice is not accepted.

## Open issues

- Question 1: Which queue design should the application use? Open: not answered yet.
- Question 2: How fast do the alternatives recover under the trial's failure model? Open: not answered yet.
- Comparison 1: Retain database-backed queue (do-nothing baseline) against Recovery time after acknowledged enqueue. Needs review: Criterion 1 changed after it was written.
- Comparison 7: Adopt managed queue against Recovery time after acknowledged enqueue. Needs review: Criterion 1 changed after it was written.
- Comparison 10: Run dedicated broker against Recovery time after acknowledged enqueue. Needs review: Criterion 1 changed after it was written.
- Still unknown: Independent zero-loss verification and peak-traffic costs remain unavailable.
- Still unknown: The revised 60-second threshold requires a fresh comparison.

## Appendix: records and verification

- Case `case-19v`, snapshot 46, head `sha256:a55dbac2575d97dd2519ade966fe846aac2af479ed4fa1978cc38aa259138514`. Rendered as `case-report` by `inv.export.case-report.v10` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-19v` revision 2, status `closed`, outcome `inconclusive`, mode `evaluate`.
- Question 1: `q-1a9` revision 1, recorded `open`.
- Question 2: `q-b4n` revision 1, recorded `open`.
- Choice 1: `dec-33z` revision 3, recorded `superseded`, accepted with review `rev-1an` revision 1, superseded by `dec-1au` revision 1.
  - Confidence: not assessed.
- Choice 2: `dec-3ee` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Choice 3: `dec-1au` revision 1, recorded `proposed`, supersedes `dec-33z` revision 2.
  - Confidence: not assessed.
- Assumption 1: `asm-2t5` revision 1, recorded `unassessed`.
- Option 1: `opt-20k` revision 2, recorded `eligible`.
- Option 2: `opt-auf` revision 2, recorded `eligible`.
- Option 3: `opt-3qc` revision 2, recorded `eligible`.
- Criterion 1: `crit-1qq` revision 2, recorded `active`.
- Criterion 2: `crit-1a7` revision 1, recorded `active`.
- Criterion 3: `crit-3fq` revision 1, recorded `active`.
- Criterion 4: `crit-3mc` revision 1, recorded `active`.
- Criterion 5: `crit-3dw` revision 1, recorded `active`.
- Criterion 6: `crit-2ip` revision 2, recorded `retired`.
- Comparison 1: `cmp-2y6` revision 1, effective `needs_review`.
- Comparison 2: `cmp-1b5` revision 1.
- Comparison 3: `cmp-2dw` revision 1.
- Comparison 4: `cmp-38t` revision 1.
- Comparison 5: `cmp-17c` revision 1.
- Comparison 6: `cmp-lfc` revision 1.
- Comparison 7: `cmp-6r7` revision 1, effective `needs_review`.
- Comparison 8: `cmp-1pi` revision 1.
- Comparison 9: `cmp-1d9` revision 1.
- Comparison 10: `cmp-35k` revision 1, effective `needs_review`.
- Comparison 11: `cmp-2q1` revision 1.
- Comparison 12: `cmp-1yr` revision 1.
- Comparison 13: `cmp-7bv` revision 1.
- Comparison 14: `cmp-1s0` revision 1.
- Comparison 15: `cmp-t12` revision 1.
- Observation 1: `obs-255` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2dq` revision 1 of source `src-1oo` revision 1.
  - Extraction method: Read recovery_p95.value from retained synthetic trial JSON.
- Observation 2: `obs-27c` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-ug4` revision 1 of source `src-13k` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 3: `obs-l52` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-ug4` revision 1 of source `src-13k` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 4: `obs-6zq` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-ug4` revision 1 of source `src-13k` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Review 1: `rev-1an` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-33z` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:b16c8553ba1687ee71e027329e0358a44da30c468af952e1a0c2f4b0b6906cea`
- Review 2: `rev-3by` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-3ee` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:46fc8e7f38e4b152996afc0616eb3455a749299d0b3af8146ffb304eff52d41c`
- Review 3: `rev-r09` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `dec-33z` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the accepted decision's comparisons and conditions.
- Retrospective 1: `retro-34s` revision 1, describes the case at sequence 45, head `sha256:b2f5bc686cbd3fb2fbcd276078d40ccbe4aaeac85e5d3e18f77f76fe134889e6`.
  - Method attempted: Inspect synthetic recovery trials and bounded enqueue samples
  - Effective step: Retained and checked the recovery-time source (support `obs-255`)
  - Residual unknown: Independent zero-loss verification and peak-traffic costs remain unavailable
  - Residual unknown: The revised 60-second threshold requires a fresh comparison
  - No reusable lesson: Synthetic evidence alone does not establish a transferable method
- Source 1: `src-1oo` revision 1, recovery-tests.json.
  - File 1: `art-2dq` revision 1, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 2: `art-imk` revision 1, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 3: `art-2aq` revision 1, bytes `sha256:78c5e780c4ec35148b607a92cd3056102800d788f63bd92245b4d2ecfc615246`, 419 bytes.
- Source 2: `src-13k` revision 1, benchmark-samples.json.
  - File 4: `art-ug4` revision 1, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 5: `art-hdd` revision 1, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 6: `art-mqd` revision 1, bytes `sha256:77664c1ba293bd98b844a50c44949326bb9d1ccb9c3c8e184439e16ba7e22ff8`, 396 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-19v brief --snapshot 46 --head-hash sha256:a55dbac2575d97dd2519ade966fe846aac2af479ed4fa1978cc38aa259138514`
