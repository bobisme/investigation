# What is the maximum unacknowledged frame window of the Corvin relay at firmware build 3.1.4, and do three independent re

> Case report rendered by Investigation from one verified snapshot, with no model call. It lists what the case records; it does not replace the primary evidence. export-manifest.json beside this file names the snapshot, the audience policy, whether anything was withheld, and the digest of every file.

## Basis

| Basis | Value |
|---|---|
| Kind | `case-report` |
| Case | `case-dyt` |
| Snapshot | sequence 52, head `sha256:8c49e74a16bc39d3aea62216e698a0a26767aa66798fba8e9a643e7cb5d53b64` |
| Audience | `internal` |
| Renderer | `inv.export.case-report.v7` |

## Status and outcome

- Case status: `closed`
- Outcome: `answered`
- Closure reason: The sources answer the question for the named build within their stated limits.
- Reopen condition: A measurement on a build of the named edition, or a later erratum.
- Unresolved at closure:
  - `q-3gk` revision 1: Has the frame limit been measured on a build of the named edition?; status `open`

## Objective

- Objective: not recorded
- Mode: `explore`
- `q-1w5` What is the maximum unacknowledged frame window of the Corvin relay at firmware build 3.1.4, and do three independent re: status `answered`
  - Recorded answer: conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence
  - Context: Named build 3.1.4; builds 3.1.x implement Edition 3.1 \(primary-specification.txt, Section 2.3\)
- `q-3gk` Has the frame limit been measured on a build of the named edition?: status `open`

## Methods

- Runs:
  - `run-vuq` Search Corvin errata register for errata and conformance statements: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-4rt` Search Corvin edition index for errata and conformance statements: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-2rt` Search Interoperability lab results registry for errata and conformance statements: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-266` Search Vendor advisory archive for errata and conformance statements: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-3lp` Search Standards cross-reference index for errata and conformance statements: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`

## Original observations

Each observation is cited by its source file and the lines its quote occupies (or its byte range, for a source without lines), with the state of the quote in plain words. A quote shows what the cited bytes say, not that the statement is true.

- `obs-gwp` row 4 Maximum unacknowledged frame window .......... 64 frames: validity `valid`, evidence kind `observational`; status `active`; annotated: effective `needs_review`, evidentiary use `partially_withdrawn`
  - Statement: row 4 Maximum unacknowledged frame window .......... 64 frames
  - Cites `primary-specification.txt` line 14 (quote verified); artifact `art-2yx` revision 1 of source `src-3v7` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    row 4  Maximum unacknowledged frame window .......... 64 frames
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-3hn` the relay accepts a maximum unacknowledged frame window of 64 frames: validity `valid`, evidence kind `observational`; status `active`
  - Statement: the relay accepts a maximum unacknowledged frame window of 64 frames
  - Cites `trade-article.txt` lines 8–9 (quote verified); artifact `art-3kp` revision 1 of source `src-3ae` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    the relay accepts a maximum unacknowledged frame
    window of 64 frames
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-tpf` reports that the relay accepts a maximum unacknowledged frame window of 64 frames: validity `valid`, evidence kind `observational`; status `active`
  - Statement: reports that the relay accepts a maximum unacknowledged frame window of 64 frames
  - Cites `blog-post.txt` lines 5–6 (quote verified); artifact `art-6wh` revision 1 of source `src-1p5` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    reports that the relay accepts a maximum unacknowledged frame window of 64
    frames
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-1lb` the sender stalled in every run once 56 frames were: validity `valid`, evidence kind `observational`; status `active`
  - Statement: the sender stalled in every run once 56 frames were
  - Cites `trade-article.txt` line 12 (quote verified); artifact `art-3kp` revision 1 of source `src-3ae` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    the sender stalled in every run once 56 frames were
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only
- `obs-ehm` the maximum unacknowledged frame window for Edition 3.1 is 48: validity `valid`, evidence kind `observational`; status `active`
  - Statement: the maximum unacknowledged frame window for Edition 3.1 is 48
  - Cites `first-party-erratum.txt` line 7 (quote verified); artifact `art-38s` revision 1 of source `src-2lw` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    the maximum unacknowledged frame window for Edition 3.1 is 48
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-2x1` A sender shall not have more than 64 frames outstanding.: validity `valid`, evidence kind `observational`; status `active`; annotated: effective `needs_review`, evidentiary use `partially_withdrawn`
  - Statement: A sender shall not have more than 64 frames outstanding.
  - Cites `primary-specification.txt` line 9 (quote verified); artifact `art-2yx` revision 1 of source `src-3v7` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    A sender shall not have more than 64 frames outstanding.
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-33w` Firmware builds numbered 3.1.x implement Edition 3.1.: validity `valid`, evidence kind `observational`; status `active`; annotated: effective `needs_review`, evidentiary use `partially_withdrawn`
  - Statement: Firmware builds numbered 3.1.x implement Edition 3.1.
  - Cites `primary-specification.txt` line 5 (quote verified); artifact `art-2yx` revision 1 of source `src-3v7` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    Firmware builds numbered 3.1.x implement Edition 3.1.
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-iyj` build 3.1.2: validity `valid`, evidence kind `observational`; status `active`
  - Statement: build 3.1.2
  - Cites `trade-article.txt` line 12 (quote verified); artifact `art-3kp` revision 1 of source `src-3ae` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    build 3.1.2
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-22q` Affected edition: Edition 3.1 (firmware builds numbered 3.1.x).: validity `valid`, evidence kind `observational`; status `active`
  - Statement: Affected edition: Edition 3.1 \(firmware builds numbered 3.1.x\).
  - Cites `first-party-erratum.txt` line 4 (quote verified); artifact `art-38s` revision 1 of source `src-2lw` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    Affected edition: Edition 3.1 (firmware builds numbered 3.1.x).
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-2wk` The printed value of 64 frames was carried over from a draft and is: validity `valid`, evidence kind `observational`; status `active`
  - Statement: The printed value of 64 frames was carried over from a draft and is
  - Cites `first-party-erratum.txt` line 8 (quote verified); artifact `art-38s` revision 1 of source `src-2lw` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    The printed value of 64 frames was carried over from a draft and is
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-yjy` row 5 Idle session timeout ......................... 30 seconds: validity `valid`, evidence kind `observational`; status `active`; annotated: evidentiary use `partially_withdrawn`
  - Statement: row 5 Idle session timeout ......................... 30 seconds
  - Cites `primary-specification.txt` line 15 (quote verified); artifact `art-2yx` revision 1 of source `src-3v7` revision 1
  - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:

    ```text
    row 5  Idle session timeout ......................... 30 seconds
    ```

  - Extraction method: Quoted the passage byte for byte from the retained document
  - Limitations: none recorded
- `obs-1a6` Measured 0 hits: validity `valid`, evidence kind `observational`; status `active`
  - Value: `0` `hits`
  - Cites `search-coverage-input.json` at JSON pointer `/searches/1/result_count` (no quote; selector verified); artifact `art-32z` revision 1 of source `src-2uw` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read result\_count from the retained search log
  - Limitation: Zero hits for this query in this registry only
  - From run:
    - `run-4rt` revision 1: Search Corvin edition index for errata and conformance statements
- `obs-3ay` Measured 0 hits: validity `valid`, evidence kind `observational`; status `active`
  - Value: `0` `hits`
  - Cites `search-coverage-input.json` at JSON pointer `/searches/2/result_count` (no quote; selector verified); artifact `art-32z` revision 1 of source `src-2uw` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read result\_count from the retained search log
  - Limitation: Zero hits for this query in this registry only
  - From run:
    - `run-2rt` revision 1: Search Interoperability lab results registry for errata and conformance statements
- `obs-s1i` Measured 0 hits: validity `valid`, evidence kind `observational`; status `active`
  - Value: `0` `hits`
  - Cites `search-coverage-input.json` at JSON pointer `/searches/3/result_count` (no quote; selector verified); artifact `art-32z` revision 1 of source `src-2uw` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read result\_count from the retained search log
  - Limitation: Zero hits for this query in this registry only
  - From run:
    - `run-266` revision 1: Search Vendor advisory archive for errata and conformance statements
- `obs-nb2` Measured 0 hits: validity `valid`, evidence kind `observational`; status `active`
  - Value: `0` `hits`
  - Cites `search-coverage-input.json` at JSON pointer `/searches/4/result_count` (no quote; selector verified); artifact `art-32z` revision 1 of source `src-2uw` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read result\_count from the retained search log
  - Limitation: Zero hits for this query in this registry only
  - From run:
    - `run-3lp` revision 1: Search Standards cross-reference index for errata and conformance statements

## Alternatives

- `hyp-2as` The window at build 3.1.4 is 64 frames.: hypothesis; status `proposed`
  - Possible falsifier: A first-party erratum for Edition 3.1 changes the value.
  - `assess-19v` The specification, a trade article and a blog all state 64 frames.: assessment, relation `supports`; effective `needs_review` (recorded `current`): The specification, a trade article and a blog all state 64 frames.
- `hyp-38b` No further erratum changes the Edition 3.1 value.: hypothesis; status `proposed`; annotated: effective `needs_review`
  - Possible falsifier: A registry lists a further erratum.
  - `assess-279` The other registries returned nothing.: assessment, relation `supports`; effective `current` (recorded `current`): The other registries returned nothing.
- `hyp-13w` The window at build 3.1.4 is 48 frames.: hypothesis; status `proposed`
  - Possible falsifier: The erratum does not apply to the named build's edition.
  - `assess-3oo` Erratum for Edition 3.1 sets 48 frames; the bench test stalled above 48 on one unit of another 3.1 build.: assessment, relation `supports`; effective `current` (recorded `current`): Erratum for Edition 3.1 sets 48 frames; the bench test stalled above 48 on one unit of another 3.1 build.

## Supported conclusions

Each conclusion shows its effective disposition beside its recorded status. Negative and inconclusive results are listed like any other; a superseded conclusion names its successor.

- `concl-24f` No further erratum exists.: effective `candidate` (recorded `candidate`)
  - Statement: No further erratum exists.
  - Claim form: `absence`
  - Applicability: Edition 3.1
  - Significance: Would close the currency question.
  - Evidence:
    - `assess-279` revision 1: The other registries returned nothing.
  - Alternatives addressed: none listed
  - Strongest contradiction: none listed
  - Uncertainty:
    - Recorded caveat: Only the listed registries were searched.
  - Validating review: none accepted; the recorded claim is not validated
  - Dissent and other reviews: none listed
  - What would invalidate it: not recorded
- `concl-u3z` conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with th: effective `validated` (recorded `validated`)
  - Statement: conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence
  - Applicability: Build 3.1.4 \(Edition 3.1\)
  - Significance: explicit statement that the specification, article and blog share one origin that the erratum supersedes
  - Evidence:
    - `assess-3oo` revision 1: Erratum for Edition 3.1 sets 48 frames; the bench test stalled above 48 on one unit of another 3.1 build.
  - Alternatives addressed:
    - `assess-19v` revision 1: The specification, a trade article and a blog all state 64 frames.; status `current`; annotated: effective `needs_review`
  - Strongest contradiction: the recorded alternative `assess-19v` The specification, a trade article and a blog all state 64 frames.; effective `needs_review` (recorded `current`)
  - Uncertainty:
    - Recorded caveat: erratum applicability tied to edition
    - Recorded caveat: build to edition mapping
    - Recorded caveat: dependence of article and blog on the specification origin
    - Recorded caveat: empty registry searches are not proof of absence
    - Recorded caveat: bench unit build 3.1.2 differs from named build 3.1.4; one unit only
    - Confidence: `low`. Rationale: One first-party correction and one limited bench test.
      - Limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only
  - Validating review: `rev-30n` revision 1, review state `current`
    - Reviewer caveat: Source reading only; no unit was tested for this review.
  - Reviewed basis digest: `sha256:5a0e4686be281fa19d2fd7c01db6c8bcae00fd844af498d7ba252bb3fdd9df56`
  - Dissent and other reviews:
    - `rev-9c5` Read each audit finding against the cited passages and their origins.: review of kind `blindspot`, state `current`
  - What would invalidate it:
    - A later erratum or a conformance statement for the named build.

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
- To read the full evidence chain, open the case at this snapshot: `investigation --case case-dyt brief --snapshot 52 --head-hash sha256:8c49e74a16bc39d3aea62216e698a0a26767aa66798fba8e9a643e7cb5d53b64`

## Open issues

- Open questions:
  - `q-3gk` Has the frame limit been measured on a build of the named edition?: status `open`
- Needing review, disputed or conditional:
  - `assess-19v` The specification, a trade article and a blog all state 64 frames.: effective `needs_review` (recorded `current`)
- Residual unknowns recorded by `retro-g37`:
  - No measurement on a build of the named edition.

## Methodological retrospective

- `retro-g37` Retrospective at sequence 51: revision 1, account state `current`, describes the case at sequence 51, head `sha256:fcaa82dc57f14fa77c90bfbf7b843a3d3993bf9814b10f82874e8c108afd5e74`
  - Method attempted: Trace each passage to its origin and search the registries for corrections
  - Effective step: Tracing restatements to one origin kept three acquisitions from counting as three confirmations. (support `assess-19v`)
  - Invalid or misleading step: The earlier 64-frame judgment rested on the edition the erratum corrected. (support `assess-19v`)
  - Residual unknown: No measurement on a build of the named edition.
  - No reusable lesson: One source family; no method was compared with another.
