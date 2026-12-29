# What is the maximum unacknowledged frame window of the Corvin relay at firmware build 3.1.4, and do three independent…

**Draft.** Closed as answered on 2026-12-29, but not final: Answer 2 is not validated.

Next step: `investigation --case case-2kt next` names what can be done now.

## Answer 1

**conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence.** Validated: a review accepted it on the recorded evidence. Reviewed last: in a separate session that saw the answer, after a review of an earlier version that found gaps.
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
- Recorded against it: The specification, a trade article and a blog all state 64 frames. Needs review: Source 1 (`src-28i`) was withdrawn.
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

row 4 Maximum unacknowledged frame window .......... 64 frames. Needs review: Source 1 (`src-28i`) was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 14, quote verified:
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
A sender shall not have more than 64 frames outstanding. Needs review: Source 1 (`src-28i`) was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 9, quote verified:
```text
A sender shall not have more than 64 frames outstanding.
```
Firmware builds numbered 3.1.x implement Edition 3.1. Needs review: Source 1 (`src-28i`) was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 5, quote verified:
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

- Case `case-2kt`, snapshot 52, head `sha256:8b0f3fb260c73bba9a0413123f93003020064c0dd1d26f004b8d1cb260ab6732`. Rendered as `case-report` by `inv.export.case-report.v30` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-2kt` revision 2, status `closed`, outcome `answered`, mode `explore`.
  - Closure reason: The sources answer the question for the named build within their stated limits.
  - Reopen condition: A measurement on a build of the named edition, or a later erratum.
  - Unresolved at closure: `q-25u` (Open: not answered yet).
- Question 1: `q-ka6` revision 2, recorded `answered`.
  - Recorded answer: conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence.
  - Context: Named build 3.1.4; builds 3.1.x implement Edition 3.1 (primary-specification.txt, Section 2.3).
- Question 2: `q-25u` revision 1, recorded `open`.
- Answer 1: `concl-1k6` revision 3, recorded `validated`, accepted with review `rev-3mx` revision 1.
  - Reviewed basis: `sha256:c2124708ecda0332efba30119ee7aa4fa8455f52b780fdf03c3a6eee5e086766`
  - Confidence: `low`. Rationale: One first-party correction and one limited bench test.
  - Confidence limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.
- Answer 2: `concl-34i` revision 1, recorded `candidate`, claim form `absence`.
  - Confidence: not assessed.
- Explanation 1: `hyp-2f1` revision 1, recorded `proposed`.
- Explanation 2: `hyp-3p9` revision 1, recorded `proposed`.
- Explanation 3: `hyp-20t` revision 1, recorded `proposed`.
- Assessment 1: `assess-3qq` revision 1, recorded `current`, effective `needs_review`, relation `supports`, about `hyp-2f1` revision 1.
- Assessment 2: `assess-zs4` revision 1, recorded `current`, relation `supports`, about `hyp-3p9` revision 1.
- Assessment 3: `assess-122` revision 1, recorded `current`, relation `supports`, about `hyp-20t` revision 1.
- Observation 1: `obs-34g` revision 2, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-27x` revision 1 of source `src-28i` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 2: `obs-2re` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-111` revision 1 of source `src-1l3` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 3: `obs-2u7` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3qh` revision 1 of source `src-10j` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 4: `obs-2lw` revision 3, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-111` revision 1 of source `src-1l3` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 5: `obs-2a2` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-25g` revision 1 of source `src-169` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 6: `obs-2aw` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-27x` revision 1 of source `src-28i` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 7: `obs-3a2` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-27x` revision 1 of source `src-28i` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 8: `obs-2z3` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-111` revision 1 of source `src-1l3` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 9: `obs-unf` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-25g` revision 1 of source `src-169` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 10: `obs-x5n` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-25g` revision 1 of source `src-169` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 11: `obs-2y9` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-27x` revision 1 of source `src-28i` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 12: `obs-1nk` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1nv` revision 1 of source `src-2oj` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 13: `obs-2x7` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1nv` revision 1 of source `src-2oj` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 14: `obs-khp` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1nv` revision 1 of source `src-2oj` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 15: `obs-2ws` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1nv` revision 1 of source `src-2oj` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Run 1: `run-47q` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Corvin errata register for errata and conformance statements.
- Run 2: `run-3pa` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Corvin edition index for errata and conformance statements.
- Run 3: `run-2pk` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Interoperability lab results registry for errata and conformance statements.
- Run 4: `run-2rx` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Vendor advisory archive for errata and conformance statements.
- Run 5: `run-1d7` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Standards cross-reference index for errata and conformance statements.
- Review 1: `rev-3mx` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-1k6` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Re-read every cited passage against its retained source and check which edition the erratum names.
  - Basis digest: `sha256:c2124708ecda0332efba30119ee7aa4fa8455f52b780fdf03c3a6eee5e086766`
- Review 2: `rev-26r` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-1k6` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the cited passages and their origins.
- Retrospective 1: `retro-ab5` revision 1, describes the case at sequence 51, head `sha256:1a8073974bafdc096fc2688c7fcf96e2fc08104e4777411a88a419c08af0535c`.
  - Method attempted: Trace each passage to its origin and search the registries for corrections
  - Effective step: Tracing restatements to one origin kept three acquisitions from counting as three confirmations. (support `assess-3qq`)
  - Invalid or misleading step: The earlier 64-frame judgment rested on the edition the erratum corrected. (support `assess-3qq`)
  - Residual unknown: No measurement on a build of the named edition.
  - No reusable lesson: One source family; no method was compared with another.
- Source 1: `src-28i` revision 3, primary-specification.txt / primary-specification.txt.
  - File 1 (original): `art-1nz` revision 1, the acquired bytes, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-28i` was withdrawn. Partly withdrawn from use as evidence.
  - File 2 (derivative): `art-27x` revision 1, decode_utf8 of `art-1nz` revision 1, the same bytes, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-28i` was withdrawn. Partly withdrawn from use as evidence.
  - File 3 (manifest): `art-nly` revision 1, the retained import request, bytes `sha256:92d64bbeded56bb9ca9bca323a0d883663fe656e4d089f209b8af1312e485370`, 426 bytes. Needs review: `src-28i` was withdrawn. Partly withdrawn from use as evidence.
- Source 2: `src-1l3` revision 2, trade-article.txt / trade-article.txt.
  - File 4 (original): `art-1pf` revision 1, the acquired bytes, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 5 (derivative): `art-111` revision 1, decode_utf8 of `art-1pf` revision 1, the same bytes, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 6 (manifest): `art-2vp` revision 1, the retained import request, bytes `sha256:f7f12ed81685616da7179729e5d7347371be14f64ff7091caebd1073eb9d8bfb`, 229 bytes.
- Source 3: `src-10j` revision 2, blog-post.txt / blog-post.txt.
  - File 7 (original): `art-g5i` revision 1, the acquired bytes, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 8 (derivative): `art-3qh` revision 1, decode_utf8 of `art-g5i` revision 1, the same bytes, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 9 (manifest): `art-pkg` revision 1, the retained import request, bytes `sha256:06ab50c9c401c5e4ae841e41d5ade63c7b1e63d5550f6eaae3d52cadcd3703cd`, 221 bytes.
- Source 4: `src-169` revision 2, first-party-erratum.txt / first-party-erratum.txt.
  - File 10 (original): `art-ldz` revision 1, the acquired bytes, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 11 (derivative): `art-25g` revision 1, decode_utf8 of `art-ldz` revision 1, the same bytes, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 12 (manifest): `art-1xe` revision 1, the retained import request, bytes `sha256:957a819c42f9aafeff4e16e443dbd020009516afac958fe6d7e48fa14c2911f1`, 241 bytes.
- Source 5: `src-2oj` revision 1, search-coverage-input.json / search-coverage-input.json.
  - File 13 (original): `art-1nv` revision 1, the acquired bytes, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 14 (derivative): `art-2k6` revision 1, decode_utf8 of `art-1nv` revision 1, the same bytes, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 15 (manifest): `art-7p4` revision 1, the retained import request, bytes `sha256:b21c5e5ae1fa43834aed78e7d2aaa37fea73ae8a133f5877869eadd07ffcd4e0`, 253 bytes.
- Source 6: `src-1wu` revision 1, Corvin errata register entry E-3.1-004 (not retained) / register:∕∕corvin-errata/E-3.1-004; no observation cites it.
  - File 16 (original): `art-3ke` revision 1, the acquired bytes, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 17 (manifest): `art-1ti` revision 1, the retained import request, bytes `sha256:6450a1c791a333c79d2779d31a1e762c5a6527d5194dc0e7876b38fb9893210a`, 359 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-2kt brief --snapshot 52 --head-hash sha256:8b0f3fb260c73bba9a0413123f93003020064c0dd1d26f004b8d1cb260ab6732`
- A verifiable copy: `investigation --case case-2kt export --kind case-report --audience internal --snapshot 52 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
