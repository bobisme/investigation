# Queue architecture choice

**Final.** Closed as inconclusive on 2026-12-05.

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

- Choice 1: Retain database-backed queue (do-nothing baseline). Replaced by Choice 3 (`dec-2c2`). The decision record gives the choice in full.
- Choice 2: Retain database-backed queue (do-nothing baseline). Proposed, not accepted. The decision record gives the choice in full.
- Choice 3: Retain database-backed queue (do-nothing baseline). Proposed, not accepted. Replaces Choice 1 (`dec-1zq`). The decision record gives the choice in full.

## Appendix: records and verification

- Case `case-3g9`, snapshot 46, head `sha256:22768313f8e0a09981851d0ed3f597919a8390ae136bf86cad27aa1595965655`. Rendered as `case-report` by `inv.export.case-report.v27` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-3g9` revision 2, status `closed`, outcome `inconclusive`, mode `evaluate`.
  - Decision relevance: Select a maintainable queue with recoverable acknowledged jobs.
  - Closure reason: The stricter requirement invalidated the earlier choice; the replacement remains proposed.
  - Reopen condition: A reviewed comparison addresses the 60-second threshold.
  - Unresolved at closure: `q-hlj` (Open: not answered yet).
- Question 1: `q-hlj` revision 1, recorded `open`.
  - Context: Known synthetic workload; no universal winner.
- Question 2: `q-3f4` revision 1, recorded `open`.
- Choice 1: `dec-1zq` revision 3, recorded `superseded`, accepted with review `rev-1hm` revision 1, superseded by `dec-2c2` revision 1.
  - Confidence: not assessed.
- Choice 2: `dec-1ym` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Choice 3: `dec-2c2` revision 1, recorded `proposed`, supersedes `dec-1zq` revision 2.
  - Confidence: not assessed.
- Assumption 1: `asm-1m3` revision 1, recorded `unassessed`.
- Option 1: `opt-eac` revision 2, recorded `eligible`.
- Option 2: `opt-14z` revision 2, recorded `eligible`.
- Option 3: `opt-2ua` revision 2, recorded `eligible`.
- Criterion 1: `crit-2qw` revision 2, recorded `active`.
- Criterion 2: `crit-klp` revision 1, recorded `active`.
- Criterion 3: `crit-19o` revision 1, recorded `active`.
- Criterion 4: `crit-3aw` revision 1, recorded `active`.
- Criterion 5: `crit-1dh` revision 1, recorded `active`.
- Criterion 6: `crit-h8q` revision 2, recorded `retired`.
- Comparison 1: `cmp-13l` revision 1, effective `needs_review`.
- Comparison 2: `cmp-189` revision 1.
- Comparison 3: `cmp-3nv` revision 1.
- Comparison 4: `cmp-6n3` revision 1.
- Comparison 5: `cmp-3t9` revision 1.
- Comparison 6: `cmp-1q3` revision 1.
- Comparison 7: `cmp-2tg` revision 1, effective `needs_review`.
- Comparison 8: `cmp-3gz` revision 1.
- Comparison 9: `cmp-jf3` revision 1.
- Comparison 10: `cmp-2il` revision 1, effective `needs_review`.
- Comparison 11: `cmp-27a` revision 1.
- Comparison 12: `cmp-239` revision 1.
- Comparison 13: `cmp-ef5` revision 1.
- Comparison 14: `cmp-3h6` revision 1.
- Comparison 15: `cmp-22c` revision 1.
- Observation 1: `obs-urx` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-h6e` revision 1 of source `src-3pf` revision 1.
  - Extraction method: Read recovery_p95.value from retained synthetic trial JSON.
- Observation 2: `obs-22t` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2tw` revision 1 of source `src-tvd` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 3: `obs-1sl` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2tw` revision 1 of source `src-tvd` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Observation 4: `obs-363` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2tw` revision 1 of source `src-tvd` revision 1.
  - Extraction method: Read reported p99 from retained benchmark JSON.
- Review 1: `rev-1hm` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-1zq` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:78876f30f3f6a53547cba54d5ae2ce251606aec1cc6130c32b4dfdfa54ae754a`
- Review 2: `rev-xtk` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-1ym` revision 1; in a separate session that saw the answer (`fresh_context_unblinded`); it does not say what it shares with the work.
  - Method: Inspect the synthetic recovery evidence and unresolved constraints.
  - Basis digest: `sha256:2796d55b4c7ed8d2a2caf7cafe1768ece484c02d6b62297bd52271c8da7c80a8`
- Review 3: `rev-p08` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `dec-1zq` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the accepted decision's comparisons and conditions.
- Retrospective 1: `retro-cb2` revision 1, describes the case at sequence 45, head `sha256:58723d196a6c41156e6da80c6e40bd6f2b2ebca242966db69df30a7ef806bd41`.
  - Method attempted: Inspect synthetic recovery trials and bounded enqueue samples
  - Effective step: Retained and checked the recovery-time source (support `obs-urx`)
  - Residual unknown: Independent zero-loss verification and peak-traffic costs remain unavailable
  - Residual unknown: The revised 60-second threshold requires a fresh comparison
  - No reusable lesson: Synthetic evidence alone does not establish a transferable method
- Source 1: `src-3pf` revision 1, recovery-tests.json.
  - File 1 (original): `art-h6e` revision 1, the acquired bytes, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 2 (derivative): `art-2do` revision 1, decode_utf8 of `art-h6e` revision 1, the same bytes, bytes `sha256:2776cd47aa5a62830f99384a831498edce56fbccff15c4839efd4f0fc4e8565c`, 1281 bytes.
  - File 3 (manifest): `art-1mu` revision 1, the retained import request, bytes `sha256:533409f68e729651bce088f1e5652663cc6d2e3e1e1ef502d85f5fac5dd01c04`, 419 bytes.
- Source 2: `src-tvd` revision 1, benchmark-samples.json.
  - File 4 (original): `art-2tw` revision 1, the acquired bytes, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 5 (derivative): `art-oke` revision 1, decode_utf8 of `art-2tw` revision 1, the same bytes, bytes `sha256:5916e91e97deaf80ce5039f82f194ee77e2c861481e79f733fd1dba6826c98ca`, 1265 bytes.
  - File 6 (manifest): `art-2gq` revision 1, the retained import request, bytes `sha256:8b1fed0d1c386e68000316b44b8461231d3ce0e022fa97aff2a6618258747622`, 396 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-3g9 brief --snapshot 46 --head-hash sha256:22768313f8e0a09981851d0ed3f597919a8390ae136bf86cad27aa1595965655`
- A verifiable copy: `investigation --case case-3g9 export --kind case-report --audience internal --snapshot 46 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
