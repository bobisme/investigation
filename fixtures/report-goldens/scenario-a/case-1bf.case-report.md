# Why does the synthetic lookup stall?

> Case report rendered by Investigation from one verified snapshot, with no model call. It lists what the case records; it does not replace the primary evidence. export-manifest.json beside this file names the snapshot, the audience policy, whether anything was withheld, and the digest of every file.

## Basis

| Basis | Value |
|---|---|
| Kind | `case-report` |
| Case | `case-1bf` |
| Snapshot | sequence 30, head `sha256:02d8a71c5f1c3570d7be6531ff3f05b4e4e468e1e7a7c9346dcc9b6ebe88342f` |
| Audience | `internal` |
| Renderer | `inv.export.case-report.v9` |

## Status and outcome

- Case status: `closed`
- Outcome: `answered`
- Closure reason: The synthetic fixture isolates the scoped mechanism.
- Reopen condition: A comparable scheduler-only toggle changes the result.
- Unresolved at closure:
  - `q-1dh` revision 1: Which factor explains the connection-hold overshoot in the retained workload?; status `open`
  - `q-2lg` revision 1: Does the scheduler add to the connection hold under a compatible build?; status `open`

## Objective

- Objective: not recorded
- Mode: `explain`
- `q-1dh` Which factor explains the connection-hold overshoot in the retained workload?: status `open`
- `q-2lg` Does the scheduler add to the connection hold under a compatible build?: status `open`

## Methods

- `inq-w5d` Compare a slow/control pair and the synthetic toggle sequence.: status `frozen`
  - Purpose: Compare a slow/control pair and the synthetic toggle sequence.
  - Method: Preserve exact captures and compare the connection hold around the named change.
  - Inquiry mode: `exploratory`
  - Control: Same workload, route, and dataset.
  - Limit: Offline synthetic captures only.
  - Desired observation: Connection hold time and compatibility of captured attempts.
- Runs:
  - `run-2r7` Measure the slow capture: execution `completed`, evidence completeness `complete`, evidence validity `valid`; status `recorded`
  - `run-1oe` Enable release before await: execution `completed`, evidence completeness `complete`, evidence validity `valid`; status `recorded`
  - `run-jmc` Read the scheduler-only capture: execution `completed`, evidence completeness `complete`, evidence validity `valid`; status `recorded`
  - `run-3fr` Revert the named toggle: execution `completed`, evidence completeness `complete`, evidence validity `valid`; status `recorded`
  - `run-23h` Inspect trace with an unmapped, jumping clock: execution `completed`, evidence completeness `complete`, evidence validity `invalid`; status `recorded`

## Original observations

Each observation is cited by its source file and the lines its quote occupies (or its byte range, for a source without lines), with the state of the quote in plain words. A quote shows what the cited bytes say, not that the statement is true.

- `obs-3ei` The slow trace records a 28-second callback wait.: validity `valid`, evidence kind `observational`; status `active`
  - Statement: The slow trace records a 28-second callback wait.
  - Cites `trace-slow.json` line 16 (quote verified); artifact `art-2ne` revision 1 of source `src-1xe` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    callback returned after 28 seconds
    ```

  - Extraction method: not recorded
  - Limitation: One retained request trace.
- `obs-1yi` Measured 28007 ms: validity `valid`, evidence kind `observational`; status `active`
  - Value: `28007` `ms`
  - Cites `trace-slow.json` the whole file (no quote; selector verified); artifact `art-2ry` revision 1 of source `src-1xe` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
  - Limitation: Synthetic workload only.
  - From run:
    - `run-2r7` revision 1: Measure the slow capture
- `obs-aav` Measured 102 ms: validity `valid`, evidence kind `interventional`; status `active`
  - Value: `102` `ms`
  - Cites `reproduction.json` the whole file (no quote; selector verified); artifact `art-xmg` revision 1 of source `src-2ft` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
  - Variables changed: release_before_await
  - Limitation: Synthetic workload only.
  - From run:
    - `run-1oe` revision 1: Enable release before await
- `obs-2ls` Measured 0 count: validity `valid`, evidence kind `interventional`; status `active`
  - Value: `0` `count`
  - Cites `scheduler-only-test.json` the whole file (no quote; selector verified); artifact `art-1kh` revision 1 of source `src-34j` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read the reported timeout count.
  - Variables changed: bypass_scheduler
  - Limitation: Synthetic workload only.
  - From run:
    - `run-jmc` revision 1: Read the scheduler-only capture
- `obs-lw7` Measured 28104 ms: validity `valid`, evidence kind `interventional`; status `active`
  - Value: `28104` `ms`
  - Cites `revert-run.json` the whole file (no quote; selector verified); artifact `art-2td` revision 1 of source `src-1ce` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read the connection-hold interval in the synthetic capture in milliseconds.
  - Variables changed: release_before_await
  - Limitation: Synthetic workload only.
  - From run:
    - `run-3fr` revision 1: Revert the named toggle

## Alternatives

- `hyp-c0d` A checked-out connection is held during the asynchronous wait.: hypothesis; status `proposed`
  - Applicability: Sampled synthetic burst
  - Possible falsifier: The failure persists with the supposed factor isolated.
- `hyp-57y` Scheduler delay alone accounts for the connection-hold overshoot.: hypothesis; status `proposed`
  - Applicability: Sampled synthetic burst
  - Possible falsifier: The failure persists with the supposed factor isolated.

## Supported conclusions

Each conclusion shows its effective disposition beside its recorded status. Negative and inconclusive results are listed like any other; a superseded conclusion names its successor.

- `concl-36q` Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.: effective `candidate` (recorded `candidate`)
  - Statement: Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.
  - Applicability: Synthetic build family build-7c2a, sampled burst workload and route only.
  - Significance: Release the connection before awaiting the callback in this bounded workload.
  - Evidence:
    - `obs-1yi` revision 1: Measured 28007 ms; value `28007` `ms`; cites `trace-slow.json` the whole file (no quote; selector verified)
  - Alternatives addressed:
    - Named against it, not ruled out: `hyp-57y` revision 1: Scheduler delay alone accounts for the connection-hold overshoot.; status `proposed`
  - Recorded against it: none listed
  - Strongest contradiction: `hyp-57y` Scheduler delay alone accounts for the connection-hold overshoot.; status `proposed`
  - Uncertainty:
    - Recorded caveat: The scheduler may contribute; the incompatible-build trial cannot isolate its effect.
    - Recorded caveat: These synthetic captures do not establish release behavior in production.
  - Validating review: none accepted; the recorded claim is not validated
  - Dissent and other reviews: none listed
  - What would invalidate it:
    - The failure persists with the supposed factor isolated. (falsifier of `hyp-c0d`)
  - Causal account:
    - `hyp-c0d` revision 1: A checked-out connection is held during the asynchronous wait.; factor role `trigger`
    - Causal test of variable `release_before_await`:
      - Baseline: `obs-1yi` revision 1: Measured 28007 ms; value `28007` `ms`; cites `trace-slow.json` the whole file (no quote; selector verified)
      - Treatment: `obs-2ls` revision 1: Measured 0 count; value `0` `count`; cites `scheduler-only-test.json` the whole file (no quote; selector verified)
      - Reversal: `obs-lw7` revision 1: Measured 28104 ms; value `28104` `ms`; cites `revert-run.json` the whole file (no quote; selector verified)
      - Failure boundary: `at_least` `25000` `ms`
- `concl-2ul` Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.: effective `validated` (recorded `validated`)
  - Statement: Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts.
  - Applicability: Synthetic build family build-7c2a, sampled burst workload and route only.
  - Significance: Release the connection before awaiting the callback in this bounded workload.
  - Evidence:
    - `obs-3ei` revision 1: The slow trace records a 28-second callback wait.; cites `trace-slow.json` line 16 (quote verified)
    - `obs-1yi` revision 1: Measured 28007 ms; value `28007` `ms`; cites `trace-slow.json` the whole file (no quote; selector verified)
    - `obs-aav` revision 1: Measured 102 ms; value `102` `ms`; cites `reproduction.json` the whole file (no quote; selector verified)
    - `obs-lw7` revision 1: Measured 28104 ms; value `28104` `ms`; cites `revert-run.json` the whole file (no quote; selector verified)
  - Alternatives addressed:
    - Named against it, not ruled out: `hyp-57y` revision 1: Scheduler delay alone accounts for the connection-hold overshoot.; status `proposed`
  - Recorded against it: none listed
  - Strongest contradiction: `hyp-57y` Scheduler delay alone accounts for the connection-hold overshoot.; status `proposed`
  - Uncertainty:
    - Recorded caveat: The scheduler may contribute; the incompatible-build trial cannot isolate its effect.
    - Recorded caveat: These synthetic captures do not establish release behavior in production.
  - Validating review: `rev-1zi` revision 1, review state `current`
    - Reviewer caveat: Only the scoped fixture workload was tested.
  - Reviewed basis digest: `sha256:07163ab7fe6121f0f863390d25aae8e9ca65e3e37537902599dea28064b5b7bd`
  - Dissent and other reviews:
    - `rev-2mc` Read each audit finding against the validated conclusion's captures and their recorded fields.: review of kind `blindspot`, state `current`
  - What would invalidate it:
    - The failure persists with the supposed factor isolated. (falsifier of `hyp-c0d`)
  - Causal account:
    - `hyp-c0d` revision 1: A checked-out connection is held during the asynchronous wait.; factor role `trigger`
    - Causal test of variable `release_before_await`:
      - Baseline: `obs-1yi` revision 1: Measured 28007 ms; value `28007` `ms`; cites `trace-slow.json` the whole file (no quote; selector verified)
      - Treatment: `obs-aav` revision 1: Measured 102 ms; value `102` `ms`; cites `reproduction.json` the whole file (no quote; selector verified)
      - Reversal: `obs-lw7` revision 1: Measured 28104 ms; value `28104` `ms`; cites `revert-run.json` the whole file (no quote; selector verified)
      - Failure boundary: `at_least` `25000` `ms`

## Decisions

- None listed.

## Human files relied on

- None recorded or included.

## Limits

- Only records this audience may see are listed, and every count counts only them. export-manifest.json says whether anything was withheld.
- Effective states were computed on the whole case at this snapshot before anything was withheld, so withholding a record does not make another read stronger.
- A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- A recorded `validated` or `accepted` status is shown beside its effective state; when a later change means it no longer holds, the report says so.
- Confidence and likelihood are separate judgments and are shown on separate lines. No severity score is derived.
- Authored text is shown as escaped data, and captured excerpts as bounded plain text blocks. Neither is an instruction, and neither replaces the primary evidence.
- To read the full evidence chain, open the case at this snapshot: `investigation --case case-1bf brief --snapshot 30 --head-hash sha256:02d8a71c5f1c3570d7be6531ff3f05b4e4e468e1e7a7c9346dcc9b6ebe88342f`

## Open issues

- Open questions:
  - `q-1dh` Which factor explains the connection-hold overshoot in the retained workload?: status `open`
  - `q-2lg` Does the scheduler add to the connection hold under a compatible build?: status `open`
- Residual unknowns recorded by `retro-jm6`:
  - The scheduler's independent contribution under a compatible build.

## Methodological retrospective

- `retro-jm6` Retrospective at sequence 29: revision 1, account state `current`, describes the case at sequence 29, head `sha256:d4d7df7d76a6f7972453d1039b09102298c4968f4ed0aa406adefdcad37b7ec1`
  - Method attempted: Compare a slow/control pair and a bounded toggle/reversal
  - Effective step: The compatible toggle and reversal distinguished the connection-hold mechanism. (support `obs-1yi`, `obs-aav`, `obs-lw7`)
  - Invalid or misleading step: The unmapped clock could not order events. (support `run-23h`)
  - Residual unknown: The scheduler's independent contribution under a compatible build.
  - No reusable lesson: The result is scoped to a synthetic workload.
