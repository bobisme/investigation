# What held the connection?

> Case report rendered by Investigation from one verified snapshot, with no model call. It lists what the case records; it does not replace the primary evidence. export-manifest.json beside this file names the snapshot, the audience policy, whether anything was withheld, and the digest of every file.

## Basis

| Basis | Value |
|---|---|
| Kind | `case-report` |
| Case | `case-2d1` |
| Snapshot | sequence 10, head `sha256:47847081e94c266deec77307e3cae554a33282fd3d18c747cc6fbc0f991d10aa` |
| Audience | `internal` |
| Renderer | `inv.export.case-report.v6` |

## Status and outcome

- Case status: `closed`
- Outcome: `answered`
- Closure reason: Validated conclusion concl-3jf answers the question
- Reopen condition: not recorded
- Unresolved at closure: none listed

## Objective

- Objective: What held the connection?
- Mode: `explore`
- `q-19r` What held the connection?: status `answered`
  - Recorded answer: The callback wait held the connection

## Methods

- None listed.

## Original observations

Each observation is cited by its retained artifact and selector, with the state of its quote. A quote shows what the cited bytes say, not that the statement is true.

- `obs-3gg` Job 41 held conn-7 while it awaited a callback: validity `valid`, evidence kind `observational`; status `active`
  - Statement: Job 41 held conn-7 while it awaited a callback
  - Cites `art-3c7` revision 1 from source `src-209` revision 1, selector `whole` with validation `verified`, quote state `verified`
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    12:00:01 pool: checkout conn-7 for job 41
    12:00:01 job 41: awaiting callback
    ```

  - Extraction method: direct\_read
  - Limitations: none recorded
- `obs-3s9` The pool then ran out of connections: validity `valid`, evidence kind `observational`; status `active`
  - Statement: The pool then ran out of connections
  - Cites `art-3c7` revision 1 from source `src-209` revision 1, selector `whole` with validation `verified`, quote state `verified`
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    12:00:31 pool: wait timeout, 0 free connections
    ```

  - Extraction method: direct\_read
  - Limitations: none recorded
- `obs-3oj` Job 41 released conn-7 only when the callback arrived: validity `valid`, evidence kind `observational`; status `active`
  - Statement: Job 41 released conn-7 only when the callback arrived
  - Cites `art-3c7` revision 1 from source `src-209` revision 1, selector `whole` with validation `verified`, quote state `verified`
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    12:00:45 job 41: callback received, conn-7 released
    ```

  - Extraction method: direct\_read
  - Limitations: none recorded

## Alternatives

- `hyp-2h1` The callback wait held the only connection: hypothesis; status `proposed`; annotated: effective `needs_review`
  - Possible falsifier: A free connection during the wait
  - `assess-i6a` The timeout falls inside the held checkout: assessment, relation `supports`; effective `current` (recorded `current`): The timeout falls inside the held checkout
- `hyp-36f` A leak elsewhere exhausted the pool: hypothesis; status `rejected_within_scope`; annotated: effective `needs_review`
  - `assess-1px` conn-7 came back when the callback arrived, so nothing leaked: assessment, relation `contradicts`; effective `current` (recorded `current`): conn-7 came back when the callback arrived, so nothing leaked

## Supported conclusions

Each conclusion shows its effective disposition beside its recorded status. Negative and inconclusive results are listed like any other; a superseded conclusion names its successor.

- `concl-3jf` The callback wait held the connection: effective `validated` (recorded `validated`)
  - Statement: The callback wait held the connection
  - Applicability: This log
  - Significance: not recorded
  - Evidence:
    - `obs-3gg` revision 1: Job 41 held conn-7 while it awaited a callback; selector `whole` on `art-3c7` revision 1, quote `verified`
    - `obs-3s9` revision 1: The pool then ran out of connections; selector `whole` on `art-3c7` revision 1, quote `verified`
    - `obs-3oj` revision 1: Job 41 released conn-7 only when the callback arrived; selector `whole` on `art-3c7` revision 1, quote `verified`
  - Alternatives addressed: none listed
  - Strongest contradiction: none listed
  - Uncertainty:
    - Recorded caveat: One job in one log
  - Validating review: `rev-2u7` revision 1, review state `current`
    - Reviewer caveat: The reviewer also wrote the conclusion
  - Reviewed basis digest: `sha256:fc130d44d4944a791c5807b96af1c7695b1f3e0db0755210a2300bfcea4c3574`
  - Dissent and other reviews: none listed
  - What would invalidate it: not recorded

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
- To read the full evidence chain, open the case at this snapshot: `investigation --case case-2d1 brief --snapshot 10 --head-hash sha256:47847081e94c266deec77307e3cae554a33282fd3d18c747cc6fbc0f991d10aa`

## Open issues

- Residual unknowns recorded by `retro-3mj`:
  - Whether other jobs wait on callbacks while holding a connection

## Methodological retrospective

- `retro-3mj` Retrospective at sequence 8: revision 1, account state `stale`, describes the case at sequence 8, head `sha256:94dce1527700689d31edcafab2bd7a75cf21a915311ab695158540919562a7b3`
  - Method attempted: Log reading
  - Effective step: Quoting the log by line put the checkout, timeout and release in order (support `hyp-36f`, `case-2d1`)
  - Residual unknown: Whether other jobs wait on callbacks while holding a connection
  - No reusable lesson: One job in one log; nothing here transfers yet
