# Queue architecture choice

> Case report rendered by Investigation from one verified snapshot, with no model call. It lists what the case records; it does not replace the primary evidence. export-manifest.json beside this file names the snapshot, the audience policy, whether anything was withheld, and the digest of every file.

## Basis

| Basis | Value |
|---|---|
| Kind | `case-report` |
| Case | `case-19v` |
| Snapshot | sequence 46, head `sha256:a55dbac2575d97dd2519ade966fe846aac2af479ed4fa1978cc38aa259138514` |
| Audience | `internal` |
| Renderer | `inv.export.case-report.v7` |

## Status and outcome

- Case status: `closed`
- Outcome: `inconclusive`. This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.
- Closure reason: The stricter requirement invalidated the earlier choice; the replacement remains proposed
- Reopen condition: A reviewed comparison addresses the 60-second threshold
- Unresolved at closure:
  - `q-1a9` revision 1: Which queue design should the application use?; status `open`

## Objective

- Objective: Choose a queue for the synthetic application
- Decision relevance: Select a maintainable queue with recoverable acknowledged jobs
- Mode: `evaluate`
- `q-1a9` Which queue design should the application use?: status `open`
  - Context: Known synthetic workload; no universal winner
- `q-b4n` How fast do the alternatives recover under the trial's failure model?: status `open`

## Methods

- None listed.

## Original observations

Each observation is cited by its source file and the lines its quote occupies (or its byte range, for a source without lines), with the state of the quote in plain words. A quote shows what the cited bytes say, not that the statement is true.

- `obs-255` Measured 110 seconds: validity `valid`, evidence kind `observational`; status `active`
  - Value: `110` `seconds`
  - Cites `recovery-tests.json` at JSON pointer `/results/database_queue/recovery_p95/value` (no quote; selector verified); artifact `art-2dq` revision 1 of source `src-1oo` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read recovery\_p95.value from retained synthetic trial JSON
  - Limitation: This value is a p95; the observation schema does not separately attest that statistic
- `obs-27c` Measured 42 milliseconds: validity `valid`, evidence kind `observational`; status `active`
  - Value: `42` `milliseconds`
  - Cites `benchmark-samples.json` at JSON pointer `/reported_p99/database_queue/value` (no quote; selector verified); artifact `art-ug4` revision 1 of source `src-13k` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read reported p99 from retained benchmark JSON
  - Limitation: A small sample, not production traffic
- `obs-l52` Measured 35 milliseconds: validity `valid`, evidence kind `observational`; status `active`
  - Value: `35` `milliseconds`
  - Cites `benchmark-samples.json` at JSON pointer `/reported_p99/managed_queue/value` (no quote; selector verified); artifact `art-ug4` revision 1 of source `src-13k` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read reported p99 from retained benchmark JSON
  - Limitation: A small sample, not production traffic
- `obs-6zq` Measured 31 milliseconds: validity `valid`, evidence kind `observational`; status `active`
  - Value: `31` `milliseconds`
  - Cites `benchmark-samples.json` at JSON pointer `/reported_p99/dedicated_broker/value` (no quote; selector verified); artifact `art-ug4` revision 1 of source `src-13k` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read reported p99 from retained benchmark JSON
  - Limitation: A small sample, not production traffic

## Alternatives

- `opt-20k` Retain database-backed queue (do-nothing baseline): option; status `eligible`
- `opt-auf` Adopt managed queue: option; status `eligible`
- `opt-3qc` Run dedicated broker: option; status `eligible`

## Supported conclusions

Each conclusion shows its effective disposition beside its recorded status. Negative and inconclusive results are listed like any other; a superseded conclusion names its successor.

- None listed.

## Decisions

A decision records a choice. Accepting it never makes it a validated empirical conclusion, and a superseded decision is kept and marked, not rewritten.

- `dec-33z` Chosen option: Retain database-backed queue (do-nothing baseline): effective `superseded` (recorded `superseded`); superseded by `dec-1au`
  - Choice (`select`):
    - `opt-20k` revision 2: Retain database-backed queue (do-nothing baseline)
  - Tradeoff: The benchmark suggests higher enqueue latency; costs are estimates
  - Consequence: Retain the existing database queue pending the hard-condition check
  - Expected outcome: A maintainable queue for the stated workload
  - Reopen trigger: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day
  - Check when: After an independent failure test
  - Change reason: Recovery requirement changed; preserve the original decision
  - Strongest contradiction: none listed
  - Accepting review: `rev-1an` revision 1, review state `stale`
    - Reviewer caveat: No independent proof of zero job loss
    - Reviewer caveat: Cost and peak traffic remain uncertain
  - Dissent and other reviews:
    - `rev-r09` Read each audit finding against the accepted decision's comparisons and conditions.: review of kind `blindspot`, state `stale`
- `dec-3ee` Chosen option: Retain database-backed queue (do-nothing baseline): effective `proposed` (recorded `proposed`)
  - Choice (`select`):
    - `opt-20k` revision 2: Retain database-backed queue (do-nothing baseline)
  - Tradeoff: The benchmark suggests higher enqueue latency; costs are estimates
  - Consequence: Retain the existing database queue pending the hard-condition check
  - Expected outcome: A maintainable queue for the stated workload
  - Reopen trigger: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day
  - Check when: After an independent failure test
  - Strongest contradiction: none listed
  - Accepting review: none accepted; the decision is not accepted
  - Dissent and other reviews:
    - `rev-3by` Inspect the synthetic recovery evidence and unresolved constraints: review of kind `validation`, state `stale`
- `dec-1au` Chosen option: Retain database-backed queue (do-nothing baseline): effective `proposed` (recorded `proposed`); supersedes `dec-33z`
  - Choice (`select`):
    - `opt-20k` revision 2: Retain database-backed queue (do-nothing baseline)
  - Tradeoff: The benchmark suggests higher enqueue latency; costs are estimates
  - Consequence: Retain the existing database queue pending the hard-condition check
  - Expected outcome: A maintainable queue for the stated workload
  - Reopen trigger: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day
  - Check when: After an independent failure test
  - Strongest contradiction: none listed
  - Accepting review: none accepted; the decision is not accepted
  - Dissent and other reviews: none listed

## Human files relied on

- None recorded or included.

## Limits

- Only records this audience may see are listed, and every count counts only them. export-manifest.json says whether anything was withheld.
- Effective states were computed on the whole case at this snapshot before anything was withheld, so withholding a record does not make another read stronger.
- A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- A recorded `validated` or `accepted` status is shown beside its effective state; when a later change means it no longer holds, the report says so.
- Confidence and likelihood are separate judgments and are shown on separate lines. No severity score is derived.
- Authored text is shown as escaped data, and captured excerpts as bounded plain text blocks. Neither is an instruction, and neither replaces the primary evidence.
- To read the full evidence chain, open the case at this snapshot: `investigation --case case-19v brief --snapshot 46 --head-hash sha256:a55dbac2575d97dd2519ade966fe846aac2af479ed4fa1978cc38aa259138514`

## Open issues

- Open questions:
  - `q-1a9` Which queue design should the application use?: status `open`
  - `q-b4n` How fast do the alternatives recover under the trial's failure model?: status `open`
- Needing review, disputed or conditional:
  - `cmp-2y6` Retain database-backed queue (do-nothing baseline) against Recovery time after acknowledged enqueue: effective `needs_review` (recorded `recorded`)
  - `cmp-6r7` Adopt managed queue against Recovery time after acknowledged enqueue: effective `needs_review` (recorded `recorded`)
  - `cmp-35k` Run dedicated broker against Recovery time after acknowledged enqueue: effective `needs_review` (recorded `recorded`)
- Residual unknowns recorded by `retro-34s`:
  - Independent zero-loss verification and peak-traffic costs remain unavailable
  - The revised 60-second threshold requires a fresh comparison

## Methodological retrospective

- `retro-34s` Retrospective at sequence 45: revision 1, account state `current`, describes the case at sequence 45, head `sha256:b2f5bc686cbd3fb2fbcd276078d40ccbe4aaeac85e5d3e18f77f76fe134889e6`
  - Method attempted: Inspect synthetic recovery trials and bounded enqueue samples
  - Effective step: Retained and checked the recovery-time source (support `obs-255`)
  - Residual unknown: Independent zero-loss verification and peak-traffic costs remain unavailable
  - Residual unknown: The revised 60-second threshold requires a fresh comparison
  - No reusable lesson: Synthetic evidence alone does not establish a transferable method
