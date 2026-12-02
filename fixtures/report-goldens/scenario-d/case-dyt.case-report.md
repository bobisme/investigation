# What is the maximum unacknowledged frame window of the Corvin relay at firmware build 3.1.4, and do three independent…

**Final.** Closed as answered on 2026-11-27.

- Closure reason: The sources answer the question for the named build within their stated limits.
- Reopen condition: A measurement on a build of the named edition, or a later erratum.
- Unresolved at closure: Question 2 (Open: not answered yet).

## Questions

- Question 1: What is the maximum unacknowledged frame window of the Corvin relay at firmware build 3.1.4, and do three independent… Answered.
  - Recorded answer: conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence.
  - Context: Named build 3.1.4; builds 3.1.x implement Edition 3.1 (primary-specification.txt, Section 2.3).
- Question 2: Has the frame limit been measured on a build of the named edition? Open: not answered yet.

## Methods

- Run 1: Search Corvin errata register for errata and conformance statements. Execution completed; evidence complete; evidence validity unknown.
- Run 2: Search Corvin edition index for errata and conformance statements. Execution completed; evidence complete; evidence validity unknown.
  - Observations from this run: Observation 12.
- Run 3: Search Interoperability lab results registry for errata and conformance statements. Execution completed; evidence complete; evidence validity unknown.
  - Observations from this run: Observation 13.
- Run 4: Search Vendor advisory archive for errata and conformance statements. Execution completed; evidence complete; evidence validity unknown.
  - Observations from this run: Observation 14.
- Run 5: Search Standards cross-reference index for errata and conformance statements. Execution completed; evidence complete; evidence validity unknown.
  - Observations from this run: Observation 15.

## Original observations

- Observation 1: row 4 Maximum unacknowledged frame window .......... 64 frames. Needs review: Source 1 was withdrawn. Partly withdrawn from use as evidence.
  - `primary-specification.txt` line 14 (quote verified):

    ```text
    row 4  Maximum unacknowledged frame window .......... 64 frames
    ```

- Observation 2: the relay accepts a maximum unacknowledged frame window of 64 frames.
  - `trade-article.txt` lines 8–9 (quote verified):

    ```text
    the relay accepts a maximum unacknowledged frame
    window of 64 frames
    ```

- Observation 3: reports that the relay accepts a maximum unacknowledged frame window of 64 frames.
  - `blog-post.txt` lines 5–6 (quote verified):

    ```text
    reports that the relay accepts a maximum unacknowledged frame window of 64
    frames
    ```

- Observation 4: the sender stalled in every run once 56 frames were.
  - `trade-article.txt` line 12 (quote verified):

    ```text
    the sender stalled in every run once 56 frames were
    ```

  - Limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.
- Observation 5: the maximum unacknowledged frame window for Edition 3.1 is 48.
  - `first-party-erratum.txt` line 7 (quote verified):

    ```text
    the maximum unacknowledged frame window for Edition 3.1 is 48
    ```

- Observation 6: A sender shall not have more than 64 frames outstanding. Needs review: Source 1 was withdrawn. Partly withdrawn from use as evidence.
  - `primary-specification.txt` line 9 (quote verified):

    ```text
    A sender shall not have more than 64 frames outstanding.
    ```

- Observation 7: Firmware builds numbered 3.1.x implement Edition 3.1. Needs review: Source 1 was withdrawn. Partly withdrawn from use as evidence.
  - `primary-specification.txt` line 5 (quote verified):

    ```text
    Firmware builds numbered 3.1.x implement Edition 3.1.
    ```

- Observation 8: build 3.1.2.
  - `trade-article.txt` line 12 (quote verified):

    ```text
    build 3.1.2
    ```

- Observation 9: Affected edition: Edition 3.1 (firmware builds numbered 3.1.x).
  - `first-party-erratum.txt` line 4 (quote verified):

    ```text
    Affected edition: Edition 3.1 (firmware builds numbered 3.1.x).
    ```

- Observation 10: The printed value of 64 frames was carried over from a draft and is.
  - `first-party-erratum.txt` line 8 (quote verified):

    ```text
    The printed value of 64 frames was carried over from a draft and is
    ```

- Observation 11: row 5 Idle session timeout ......................... 30 seconds. Partly withdrawn from use as evidence.
  - `primary-specification.txt` line 15 (quote verified):

    ```text
    row 5  Idle session timeout ......................... 30 seconds
    ```

- Observation 12: Measured `0` `hits`.
  - `search-coverage-input.json` at JSON pointer `/searches/1/result_count` (no quote; selector verified).
  - Limitation: Zero hits for this query in this registry only.
  - From: Run 2.
- Observation 13: Measured `0` `hits`.
  - `search-coverage-input.json` at JSON pointer `/searches/2/result_count` (no quote; selector verified).
  - Limitation: Zero hits for this query in this registry only.
  - From: Run 3.
- Observation 14: Measured `0` `hits`.
  - `search-coverage-input.json` at JSON pointer `/searches/3/result_count` (no quote; selector verified).
  - Limitation: Zero hits for this query in this registry only.
  - From: Run 4.
- Observation 15: Measured `0` `hits`.
  - `search-coverage-input.json` at JSON pointer `/searches/4/result_count` (no quote; selector verified).
  - Limitation: Zero hits for this query in this registry only.
  - From: Run 5.

## Alternatives

- Explanation 1: The window at build 3.1.4 is 64 frames. Still open.
  - Would rule it out: A first-party erratum for Edition 3.1 changes the value.
  - For (Assessment 1): The specification, a trade article and a blog all state 64 frames. Needs review: Source 1 was withdrawn.
- Explanation 2: No further erratum changes the Edition 3.1 value. Still open.
  - Would rule it out: A registry lists a further erratum.
  - For (Assessment 2): The other registries returned nothing.
- Explanation 3: The window at build 3.1.4 is 48 frames. Still open.
  - Would rule it out: The erratum does not apply to the named build's edition.
  - For (Assessment 3): Erratum for Edition 3.1 sets 48 frames; the bench test stalled above 48 on one unit of another 3.1 build.

## Supported conclusions

- Answer 1: **No further erratum exists.** Candidate: put forward as an answer, not yet reviewed.
  - Scope: Edition 3.1. Significance: Would close the currency question.
  - Review: none accepted it, so it is not validated.
  - Evidence: Assessment 2.
  - Recorded caveat: Only the listed registries were searched.
  - Would change it: not recorded.
- Answer 2: **conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence.** Validated: a review accepted it on the recorded evidence.
  - Scope: Build 3.1.4 (Edition 3.1). Significance: explicit statement that the specification, article and blog share one origin that the erratum supersedes.
  - Reviewed in Review 1: in a separate session that saw the answer; it supports it.
    - Reviewer's caveat: Source reading only; no unit was tested for this review.
  - Evidence: Assessment 3.
  - Recorded against it: Assessment 1 (Needs review: Source 1 was withdrawn).
  - Recorded caveat: erratum applicability tied to edition.
  - Recorded caveat: build to edition mapping.
  - Recorded caveat: dependence of article and blog on the specification origin.
  - Recorded caveat: empty registry searches are not proof of absence.
  - Recorded caveat: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.
  - Would change it: A later erratum or a conformance statement for the named build.
  - Other review, Review 2: a blindspot review that found gaps.

## Open issues

- Question 2: Has the frame limit been measured on a build of the named edition? Open: not answered yet.
- Assessment 1: The specification, a trade article and a blog all state 64 frames. Needs review: Source 1 was withdrawn.
- Still unknown: No measurement on a build of the named edition.

## Appendix: records and verification

- Case `case-dyt`, snapshot 52, head `sha256:8c49e74a16bc39d3aea62216e698a0a26767aa66798fba8e9a643e7cb5d53b64`. Rendered as `case-report` by `inv.export.case-report.v10` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-dyt` revision 2, status `closed`, outcome `answered`, mode `explore`.
- Question 1: `q-1w5` revision 2, recorded `answered`.
- Question 2: `q-3gk` revision 1, recorded `open`.
- Answer 1: `concl-24f` revision 1, recorded `candidate`, claim form `absence`.
  - Confidence: not assessed.
- Answer 2: `concl-u3z` revision 3, recorded `validated`, accepted with review `rev-30n` revision 1.
  - Reviewed basis: `sha256:5a0e4686be281fa19d2fd7c01db6c8bcae00fd844af498d7ba252bb3fdd9df56`
  - Confidence: `low`. Rationale: One first-party correction and one limited bench test.
  - Confidence limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.
- Explanation 1: `hyp-2as` revision 1, recorded `proposed`.
- Explanation 2: `hyp-38b` revision 1, recorded `proposed`.
- Explanation 3: `hyp-13w` revision 1, recorded `proposed`.
- Assessment 1: `assess-19v` revision 1, recorded `current`, effective `needs_review`, relation `supports`, about `hyp-2as` revision 1.
- Assessment 2: `assess-279` revision 1, recorded `current`, relation `supports`, about `hyp-38b` revision 1.
- Assessment 3: `assess-3oo` revision 1, recorded `current`, relation `supports`, about `hyp-13w` revision 1.
- Observation 1: `obs-gwp` revision 2, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-2yx` revision 1 of source `src-3v7` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 2: `obs-3hn` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3kp` revision 1 of source `src-3ae` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 3: `obs-tpf` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-6wh` revision 1 of source `src-1p5` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 4: `obs-1lb` revision 3, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3kp` revision 1 of source `src-3ae` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 5: `obs-ehm` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-38s` revision 1 of source `src-2lw` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 6: `obs-2x1` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-2yx` revision 1 of source `src-3v7` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 7: `obs-33w` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-2yx` revision 1 of source `src-3v7` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 8: `obs-iyj` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3kp` revision 1 of source `src-3ae` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 9: `obs-22q` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-38s` revision 1 of source `src-2lw` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 10: `obs-2wk` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-38s` revision 1 of source `src-2lw` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 11: `obs-yjy` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2yx` revision 1 of source `src-3v7` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 12: `obs-1a6` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-32z` revision 1 of source `src-2uw` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 13: `obs-3ay` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-32z` revision 1 of source `src-2uw` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 14: `obs-s1i` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-32z` revision 1 of source `src-2uw` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 15: `obs-nb2` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-32z` revision 1 of source `src-2uw` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Run 1: `run-vuq` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
- Run 2: `run-4rt` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
- Run 3: `run-2rt` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
- Run 4: `run-266` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
- Run 5: `run-3lp` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
- Review 1: `rev-30n` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-u3z` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Re-read every cited passage against its retained source and check which edition the erratum names.
  - Basis digest: `sha256:5a0e4686be281fa19d2fd7c01db6c8bcae00fd844af498d7ba252bb3fdd9df56`
- Review 2: `rev-9c5` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-u3z` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the cited passages and their origins.
- Retrospective 1: `retro-g37` revision 1, describes the case at sequence 51, head `sha256:fcaa82dc57f14fa77c90bfbf7b843a3d3993bf9814b10f82874e8c108afd5e74`.
  - Method attempted: Trace each passage to its origin and search the registries for corrections
  - Effective step: Tracing restatements to one origin kept three acquisitions from counting as three confirmations. (support `assess-19v`)
  - Invalid or misleading step: The earlier 64-frame judgment rested on the edition the erratum corrected. (support `assess-19v`)
  - Residual unknown: No measurement on a build of the named edition.
  - No reusable lesson: One source family; no method was compared with another.
- Source 1: `src-3v7` revision 3, primary-specification.txt / primary-specification.txt.
  - File 1: `art-17j` revision 1, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-3v7` was withdrawn. Partly withdrawn from use as evidence.
  - File 2: `art-2yx` revision 1, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-3v7` was withdrawn. Partly withdrawn from use as evidence.
  - File 3: `art-rv8` revision 1, bytes `sha256:92d64bbeded56bb9ca9bca323a0d883663fe656e4d089f209b8af1312e485370`, 426 bytes. Needs review: `src-3v7` was withdrawn. Partly withdrawn from use as evidence.
- Source 2: `src-3ae` revision 2, trade-article.txt / trade-article.txt.
  - File 4: `art-3lc` revision 1, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 5: `art-3kp` revision 1, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 6: `art-38w` revision 1, bytes `sha256:57a715269f5188780beec884b5f954e3c18979704093dd2492f45d7393ae8cfa`, 229 bytes.
- Source 3: `src-1p5` revision 2, blog-post.txt / blog-post.txt.
  - File 7: `art-2fi` revision 1, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 8: `art-6wh` revision 1, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 9: `art-3ej` revision 1, bytes `sha256:09ef98b6cc11fb33168e2c899acafe9779a087ddd37687cccd5e98b148de9d87`, 221 bytes.
- Source 4: `src-2lw` revision 2, first-party-erratum.txt / first-party-erratum.txt.
  - File 10: `art-3ib` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 11: `art-38s` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 12: `art-39z` revision 1, bytes `sha256:5cac3b555ae20bcee0e26872beada955f28ba694410e34a7bf48fb2ad0ff4b57`, 241 bytes.
- Source 5: `src-2uw` revision 1, search-coverage-input.json / search-coverage-input.json.
  - File 13: `art-32z` revision 1, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 14: `art-3f7` revision 1, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 15: `art-kn1` revision 1, bytes `sha256:202b44e66384de958722ae731d2da6bc6031d3a21943851b17e8371d3ba6f6ff`, 253 bytes.
- Source 6: `src-eay` revision 1, Corvin errata register entry E-3.1-004 (not retained) / register:∕∕corvin-errata/E-3.1-004; no observation cites it.
  - File 16: `art-3oi` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 17: `art-rq7` revision 1, bytes `sha256:c292737eba7bcdd833aacc9002bb9ef1e1d49a3b426a88cb069cae3c4aae5dc2`, 359 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-dyt brief --snapshot 52 --head-hash sha256:8c49e74a16bc39d3aea62216e698a0a26767aa66798fba8e9a643e7cb5d53b64`
