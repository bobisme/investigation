# Queue architecture choice

**Final.** Closed as inconclusive on 2026-12-03.

This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.

- Objective: Choose a queue for the synthetic application. Why it matters: Select a maintainable queue with recoverable acknowledged jobs.

**No answer yet.**

## What is known

Measured `110 seconds`. `recovery-tests.json` at JSON pointer `/results/database_queue/recovery_p95/value`, no quote; selector verified. How it was read: Read recovery_p95.value from retained synthetic trial JSON.
- Limitation: This value is a p95; the observation schema does not separately attest that statistic.
- Quality: 30 synthetic trials.

Measured `42 milliseconds`. `benchmark-samples.json` at JSON pointer `/reported_p99/database_queue/value`, no quote; selector verified. How it was read: Read reported p99 from retained benchmark JSON.
- Limitation: A small sample, not production traffic.
- Quality: Twelve synthetic samples.

Measured `35 milliseconds`. `benchmark-samples.json` at JSON pointer `/reported_p99/managed_queue/value`, no quote; selector verified. How it was read: Read reported p99 from retained benchmark JSON.
- Limitation: A small sample, not production traffic.
- Quality: Twelve synthetic samples.

Measured `31 milliseconds`. `benchmark-samples.json` at JSON pointer `/reported_p99/dedicated_broker/value`, no quote; selector verified. How it was read: Read reported p99 from retained benchmark JSON.
- Limitation: A small sample, not production traffic.
- Quality: Twelve synthetic samples.

## Decisions

- Choice 1: Retain database-backed queue (do-nothing baseline). Replaced by Choice 3 (`dec-ddc`). The decision record gives the choice in full.
- Choice 2: Retain database-backed queue (do-nothing baseline). Proposed, not accepted. The decision record gives the choice in full.
- Choice 3: Retain database-backed queue (do-nothing baseline). Proposed, not accepted. Replaces Choice 1 (`dec-27l`). The decision record gives the choice in full.

## Appendix: records and verification

- Case `case-of2`, snapshot 46, head `sha256:822d57b2ed5da59e4965f01c7e81f5d923543539651d300e7e1ad517f03f6a25`. Rendered as `case-report` by `inv.export.case-report.v25` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-of2` revision 2, status `closed`, outcome `inconclusive`, mode `evaluate`.
  - Decision relevance: Select a maintainable queue with recoverable acknowledged jobs.
  - Closure reason: The stricter requirement invalidated the earlier choice; the replacement remains proposed.
  - Reopen condition: A reviewed comparison addresses the 60-second threshold.
  - Unresolved at closure: `q-iej` (Open: not answered yet).
- Question 1: `q-iej` revision 1, recorded `open`.
  - Context: Known synthetic workload; no universal winner.
- Question 2: `q-3p7` revision 1, recorded `open`.
- Choice 1: `dec-27l` revision 3, recorded `superseded`, accepted with review `rev-3ei` revision 1, superseded by `dec-ddc` revision 1.
  - Confidence: not assessed.
- Choice 2: `dec-14d` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Choice 3: `dec-ddc` revision 1, recorded `proposed`, supersedes `dec-27l` revision 2.
  - Confidence: not assessed.
- Assumption 1: `asm-2fh` revision 1, recorded `unassessed`.
- Option 1: `opt-2c0` revision 2, recorded `eligible`.
- Option 2: `opt-stt` revision 2, recorded `eligible`.
- Option 3: `opt-2j2` revision 2, recorded `eligible`.
- Criterion 1: `crit-1no` revision 2, recorded `active`.
- Criterion 2: `crit-n0o` revision 1, recorded `active`.
- Criterion 3: `crit-639` revision 1, recorded `active`.
- Criterion 4: `crit-123` revision 1, recorded `active`.
- Criterion 5: `crit-3s4` revision 1, recorded `active`.
- Criterion 6: `crit-2wc` revision 2, recorded `retired`.
- Comparison 1: `cmp-2hf` revision 1, effective `needs_review`.
- Comparison 2: `cmp-231` revision 1.
- Comparison 3: `cmp-1wq` revision 1.
- Comparison 4: `cmp-3hq` revision 1.
- Comparison 5: `cmp-2hs` revision 1.
- Comparison 6: `cmp-1yn` revision 1.
- Comparison 7: `cmp-1is` revision 1, effective `needs_review`.
- Comparison 8: `cmp-r85` revision 1.
- Comparison 9: `cmp-25p` revision 1.
- Comparison 10: `cmp-21a` revision 1, effective `needs_review`.
- Comparison 11: `cmp-z7w` revision 1.
- Comparison 12: `cmp-lqh` revision 1.
- Comparison 13: `cmp-w3n` revision 1.
- Comparison 14: `cmp-2zl` revision 1.
- Comparison 15: `cmp-19y` revision 1.
- Observation 1: `obs-3k1` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2gr` revision 1 of source `src-9ma` revision 1.
  - Extraction method: Read recovery_p95.value from retained synthetic trial JSON.
- Observation 2: `obs-3jj` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3oe` revision 1 of source `src-2n3` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 3: `obs-10n` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3oe` revision 1 of source `src-2n3` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 4: `obs-1id` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3oe` revision 1 of source `src-2n3` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Review 1: `rev-3ei` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-27l` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:80dce132fc47d3c219177646951086e47588953ef836e225566674a36fe3cfa5`
- Review 2: `rev-158` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-14d` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:3a635950879ba7bb034a2ce4d378921139eb6b6e1153af8b5efbb4fe0cd9c2e6`
- Review 3: `rev-hht` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `dec-27l` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the accepted decision's comparisons and conditions.
- Retrospective 1: `retro-1fq` revision 1, describes the case at sequence 45, head `sha256:72d6b2dd09cb674fee11e3fea0973d0d703d800bf3a2450e17314f0744aa2892`.
  - Method attempted: Inspect synthetic recovery trials and bounded enqueue samples
  - Effective step: Retained and checked the recovery-time source (support `obs-3k1`)
  - Residual unknown: Independent zero-loss verification and peak-traffic costs remain unavailable
  - Residual unknown: The revised 60-second threshold requires a fresh comparison
  - No reusable lesson: Synthetic evidence alone does not establish a transferable method
- Source 1: `src-9ma` revision 1, recovery-tests.json.
  - File 1: `art-2gr` revision 1, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 2: `art-3hi` revision 1, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 3: `art-6qu` revision 1, bytes `sha256:58ac39b62cb06edf47c308a827222e51574370da1a818aaa43d345c41d0ce80c`, 419 bytes.
- Source 2: `src-2n3` revision 1, benchmark-samples.json.
  - File 4: `art-3oe` revision 1, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 5: `art-1he` revision 1, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 6: `art-2ef` revision 1, bytes `sha256:1d1a3ae77486c0f264cc5ebb914221e1b7b2aaf341e8bccb955ee77cfaad30ab`, 396 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-of2 brief --snapshot 46 --head-hash sha256:822d57b2ed5da59e4965f01c7e81f5d923543539651d300e7e1ad517f03f6a25`
- A verifiable copy: `investigation --case case-of2 export --kind case-report --audience internal --snapshot 46 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
