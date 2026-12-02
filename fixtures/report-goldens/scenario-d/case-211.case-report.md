# What is the maximum unacknowledged frame window of the Corvin relay at firmware build 3.1.4, and do three independent…

**Final.** Closed as answered on 2026-12-02.

## Answer 1

**conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence.** Validated: a review accepted it on the recorded evidence. Reviewed once: in a separate session that saw the answer.
- Answers: What is the maximum unacknowledged frame window of the Corvin relay at firmware build 3.1.4, and do three independent references actually corroborate that value?
- Scope: Build 3.1.4 (Edition 3.1). Significance: explicit statement that the specification, article and blog share one origin that the erratum supersedes.

### Why

- Confirmed explanation: not recorded.
- Reasoning: not recorded.

### Evidence

From an assessment: Erratum for Edition 3.1 sets 48 frames; the bench test stalled above 48 on one unit of another 3.1 build.
the maximum unacknowledged frame window for Edition 3.1 is 48. `first-party-erratum.txt` line 7, quote verified:
```text
the maximum unacknowledged frame window for Edition 3.1 is 48
```
the sender stalled in every run once 56 frames were. `trade-article.txt` line 12, quote verified:
```text
the sender stalled in every run once 56 frames were
```
- Limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.

### Alternatives considered

No other explanation is recorded.

### Caveats and what would change this

- Caveat: erratum applicability tied to edition.
- Caveat: build to edition mapping.
- Caveat: dependence of article and blog on the specification origin.
- Caveat: empty registry searches are not proof of absence.
- Caveat: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.
- Would change it: A later erratum or a conformance statement for the named build.
- Reviewer's caveat: Source reading only; no unit was tested for this review.
- A blindspot review found gaps.
- Recorded against it: The specification, a trade article and a blog all state 64 frames. Needs review: Source 1 was withdrawn.
- Still unknown: No measurement on a build of the named edition.

## Answer 2

**No further erratum exists.** Candidate: put forward as an answer, not yet reviewed.
- Scope: Edition 3.1. Significance: Would close the currency question.
- Why and alternatives considered: the same as Answer 1.

### Evidence

From an assessment: The other registries returned nothing.
Measured `0 hits`. `search-coverage-input.json` at JSON pointer `/searches/1/result_count`, no quote; selector verified. How it was read: Read result_count from the retained search log.
- Limitation: Zero hits for this query in this registry only.
- Run: Search Corvin edition index for errata and conformance statements.

Measured `0 hits`. `search-coverage-input.json` at JSON pointer `/searches/2/result_count`, no quote; selector verified. How it was read: Read result_count from the retained search log.
- Limitation: Zero hits for this query in this registry only.
- Run: Search Interoperability lab results registry for errata and conformance statements.

Measured `0 hits`. `search-coverage-input.json` at JSON pointer `/searches/3/result_count`, no quote; selector verified. How it was read: Read result_count from the retained search log.
- Limitation: Zero hits for this query in this registry only.
- Run: Search Vendor advisory archive for errata and conformance statements.

Measured `0 hits`. `search-coverage-input.json` at JSON pointer `/searches/4/result_count`, no quote; selector verified. How it was read: Read result_count from the retained search log.
- Limitation: Zero hits for this query in this registry only.
- Run: Search Standards cross-reference index for errata and conformance statements.

### Caveats and what would change this

- Caveat: Only the listed registries were searched.
- Would change it: not recorded.

## Other results

row 4 Maximum unacknowledged frame window .......... 64 frames. Needs review: Source 1 was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 14, quote verified:
```text
row 4  Maximum unacknowledged frame window .......... 64 frames
```
the relay accepts a maximum unacknowledged frame window of 64 frames. `trade-article.txt` lines 8–9, quote verified:
```text
the relay accepts a maximum unacknowledged frame
window of 64 frames
```
reports that the relay accepts a maximum unacknowledged frame window of 64 frames. `blog-post.txt` lines 5–6, quote verified:
```text
reports that the relay accepts a maximum unacknowledged frame window of 64
frames
```
A sender shall not have more than 64 frames outstanding. Needs review: Source 1 was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 9, quote verified:
```text
A sender shall not have more than 64 frames outstanding.
```
Firmware builds numbered 3.1.x implement Edition 3.1. Needs review: Source 1 was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 5, quote verified:
```text
Firmware builds numbered 3.1.x implement Edition 3.1.
```
build 3.1.2. `trade-article.txt` line 12, quote verified:
```text
build 3.1.2
```
Affected edition: Edition 3.1 (firmware builds numbered 3.1.x). `first-party-erratum.txt` line 4, quote verified:
```text
Affected edition: Edition 3.1 (firmware builds numbered 3.1.x).
```
The printed value of 64 frames was carried over from a draft and is. `first-party-erratum.txt` line 8, quote verified:
```text
The printed value of 64 frames was carried over from a draft and is
```
row 5 Idle session timeout ......................... 30 seconds. Partly withdrawn from use as evidence. `primary-specification.txt` line 15, quote verified:
```text
row 5  Idle session timeout ......................... 30 seconds
```
- Search Corvin errata register for errata and conformance statements: execution completed, evidence validity unknown.

## Appendix: records and verification

- Case `case-211`, snapshot 52, head `sha256:b4d7d2e0b881638b638a0206d001325d2ce41b29fd6024f7920002381cba04de`. Rendered as `case-report` by `inv.export.case-report.v14` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-211` revision 2, status `closed`, outcome `answered`, mode `explore`.
  - Closure reason: The sources answer the question for the named build within their stated limits.
  - Reopen condition: A measurement on a build of the named edition, or a later erratum.
  - Unresolved at closure: `q-3pp` (Open: not answered yet).
- Question 1: `q-cyx` revision 2, recorded `answered`.
  - Recorded answer: conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence.
  - Context: Named build 3.1.4; builds 3.1.x implement Edition 3.1 (primary-specification.txt, Section 2.3).
- Question 2: `q-3pp` revision 1, recorded `open`.
- Answer 1: `concl-q9v` revision 3, recorded `validated`, accepted with review `rev-3je` revision 1.
  - Reviewed basis: `sha256:127e868ce63b4a894208f0f045b0ec02870835c5ece094d9b978822b02b3c38a`
  - Confidence: `low`. Rationale: One first-party correction and one limited bench test.
  - Confidence limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.
- Answer 2: `concl-2vu` revision 1, recorded `candidate`, claim form `absence`.
  - Confidence: not assessed.
- Explanation 1: `hyp-1xs` revision 1, recorded `proposed`.
- Explanation 2: `hyp-27l` revision 1, recorded `proposed`.
- Explanation 3: `hyp-1u4` revision 1, recorded `proposed`.
- Assessment 1: `assess-377` revision 1, recorded `current`, effective `needs_review`, relation `supports`, about `hyp-1xs` revision 1.
- Assessment 2: `assess-88n` revision 1, recorded `current`, relation `supports`, about `hyp-27l` revision 1.
- Assessment 3: `assess-327` revision 1, recorded `current`, relation `supports`, about `hyp-1u4` revision 1.
- Observation 1: `obs-lf1` revision 2, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-vvh` revision 1 of source `src-luv` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 2: `obs-114` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2v6` revision 1 of source `src-26a` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 3: `obs-3aa` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2ki` revision 1 of source `src-2ra` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 4: `obs-3ab` revision 3, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2v6` revision 1 of source `src-26a` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 5: `obs-1dh` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-x38` revision 1 of source `src-1vj` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 6: `obs-lp5` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-vvh` revision 1 of source `src-luv` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 7: `obs-23d` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-vvh` revision 1 of source `src-luv` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 8: `obs-1no` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2v6` revision 1 of source `src-26a` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 9: `obs-j0a` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-x38` revision 1 of source `src-1vj` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 10: `obs-32o` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-x38` revision 1 of source `src-1vj` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 11: `obs-2qy` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-vvh` revision 1 of source `src-luv` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 12: `obs-2ts` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2r5` revision 1 of source `src-1u9` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 13: `obs-3b0` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2r5` revision 1 of source `src-1u9` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 14: `obs-1gj` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2r5` revision 1 of source `src-1u9` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 15: `obs-124` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2r5` revision 1 of source `src-1u9` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Run 1: `run-19x` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Corvin errata register for errata and conformance statements.
- Run 2: `run-2r6` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Corvin edition index for errata and conformance statements.
- Run 3: `run-3gq` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Interoperability lab results registry for errata and conformance statements.
- Run 4: `run-12e` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Vendor advisory archive for errata and conformance statements.
- Run 5: `run-2e4` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Standards cross-reference index for errata and conformance statements.
- Review 1: `rev-3je` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-q9v` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Re-read every cited passage against its retained source and check which edition the erratum names.
  - Basis digest: `sha256:127e868ce63b4a894208f0f045b0ec02870835c5ece094d9b978822b02b3c38a`
- Review 2: `rev-144` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-q9v` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the cited passages and their origins.
- Retrospective 1: `retro-2v2` revision 1, describes the case at sequence 51, head `sha256:aa5d5993e113decfc0044bc649b3fc78d65ccce24ddd86f3210c7c2b44936325`.
  - Method attempted: Trace each passage to its origin and search the registries for corrections
  - Effective step: Tracing restatements to one origin kept three acquisitions from counting as three confirmations. (support `assess-377`)
  - Invalid or misleading step: The earlier 64-frame judgment rested on the edition the erratum corrected. (support `assess-377`)
  - Residual unknown: No measurement on a build of the named edition.
  - No reusable lesson: One source family; no method was compared with another.
- Source 1: `src-luv` revision 3, primary-specification.txt / primary-specification.txt.
  - File 1: `art-557` revision 1, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-luv` was withdrawn. Partly withdrawn from use as evidence.
  - File 2: `art-vvh` revision 1, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-luv` was withdrawn. Partly withdrawn from use as evidence.
  - File 3: `art-2s3` revision 1, bytes `sha256:92d64bbeded56bb9ca9bca323a0d883663fe656e4d089f209b8af1312e485370`, 426 bytes. Needs review: `src-luv` was withdrawn. Partly withdrawn from use as evidence.
- Source 2: `src-26a` revision 2, trade-article.txt / trade-article.txt.
  - File 4: `art-ubh` revision 1, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 5: `art-2v6` revision 1, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 6: `art-i14` revision 1, bytes `sha256:c84c31bfae1e4d0a3364804ad96c451a481484b14af9048acad9aa046c990771`, 229 bytes.
- Source 3: `src-2ra` revision 2, blog-post.txt / blog-post.txt.
  - File 7: `art-3am` revision 1, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 8: `art-2ki` revision 1, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 9: `art-3sn` revision 1, bytes `sha256:d57533dcb51dcecfd9f8eb1a442e79823b99e6a46a60bd65e6165fcc2f73c4dd`, 221 bytes.
- Source 4: `src-1vj` revision 2, first-party-erratum.txt / first-party-erratum.txt.
  - File 10: `art-28v` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 11: `art-x38` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 12: `art-1aw` revision 1, bytes `sha256:501a1b086880132ed5854febf78f018c8029c733bd2a6adc4bec8cf7072a4bc4`, 241 bytes.
- Source 5: `src-1u9` revision 1, search-coverage-input.json / search-coverage-input.json.
  - File 13: `art-2r5` revision 1, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 14: `art-2t5` revision 1, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 15: `art-22g` revision 1, bytes `sha256:d1eb2344e37f4b5c79a5bf2a9ff73a1069625818406fc5dd28b0d00e1e1c7794`, 253 bytes.
- Source 6: `src-1ls` revision 1, Corvin errata register entry E-3.1-004 (not retained) / register:∕∕corvin-errata/E-3.1-004; no observation cites it.
  - File 16: `art-2ul` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 17: `art-2vt` revision 1, bytes `sha256:9503c0f98b8c73df3b50c1e195c6b3ba1347b986d155e254225936de483eab34`, 359 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-211 brief --snapshot 52 --head-hash sha256:b4d7d2e0b881638b638a0206d001325d2ce41b29fd6024f7920002381cba04de`
