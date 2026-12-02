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

- Case `case-201`, snapshot 52, head `sha256:d7d4acb07a83cc2721ba75940f0857e2bc6a0e6b0c5d0f008f07a20a54d22539`. Rendered as `case-report` by `inv.export.case-report.v19` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-201` revision 2, status `closed`, outcome `answered`, mode `explore`.
  - Closure reason: The sources answer the question for the named build within their stated limits.
  - Reopen condition: A measurement on a build of the named edition, or a later erratum.
  - Unresolved at closure: `q-iwf` (Open: not answered yet).
- Question 1: `q-3nn` revision 2, recorded `answered`.
  - Recorded answer: conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence.
  - Context: Named build 3.1.4; builds 3.1.x implement Edition 3.1 (primary-specification.txt, Section 2.3).
- Question 2: `q-iwf` revision 1, recorded `open`.
- Answer 1: `concl-uxe` revision 3, recorded `validated`, accepted with review `rev-3ad` revision 1.
  - Reviewed basis: `sha256:b21504378aae11a30f736bd447f12b9d9785d6ee3312be504bdc20b86dadcdd3`
  - Confidence: `low`. Rationale: One first-party correction and one limited bench test.
  - Confidence limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.
- Answer 2: `concl-2sw` revision 1, recorded `candidate`, claim form `absence`.
  - Confidence: not assessed.
- Explanation 1: `hyp-24u` revision 1, recorded `proposed`.
- Explanation 2: `hyp-299` revision 1, recorded `proposed`.
- Explanation 3: `hyp-2eq` revision 1, recorded `proposed`.
- Assessment 1: `assess-37f` revision 1, recorded `current`, effective `needs_review`, relation `supports`, about `hyp-24u` revision 1.
- Assessment 2: `assess-bsq` revision 1, recorded `current`, relation `supports`, about `hyp-299` revision 1.
- Assessment 3: `assess-3em` revision 1, recorded `current`, relation `supports`, about `hyp-2eq` revision 1.
- Observation 1: `obs-2f1` revision 2, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-2ve` revision 1 of source `src-oyo` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 2: `obs-3ql` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-21e` revision 1 of source `src-17o` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 3: `obs-2hu` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-23m` revision 1 of source `src-2ij` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 4: `obs-12e` revision 3, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-21e` revision 1 of source `src-17o` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 5: `obs-1ba` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3uv` revision 1 of source `src-2d5` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 6: `obs-pkj` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-2ve` revision 1 of source `src-oyo` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 7: `obs-1cj` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-2ve` revision 1 of source `src-oyo` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 8: `obs-30w` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-21e` revision 1 of source `src-17o` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 9: `obs-1q4` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3uv` revision 1 of source `src-2d5` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 10: `obs-e3h` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-3uv` revision 1 of source `src-2d5` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 11: `obs-37b` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2ve` revision 1 of source `src-oyo` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 12: `obs-210` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2tw` revision 1 of source `src-2ai` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 13: `obs-1de` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2tw` revision 1 of source `src-2ai` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 14: `obs-13i` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2tw` revision 1 of source `src-2ai` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 15: `obs-1z8` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2tw` revision 1 of source `src-2ai` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Run 1: `run-3a4` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Corvin errata register for errata and conformance statements.
- Run 2: `run-23u` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Corvin edition index for errata and conformance statements.
- Run 3: `run-3f4` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Interoperability lab results registry for errata and conformance statements.
- Run 4: `run-2bu` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Vendor advisory archive for errata and conformance statements.
- Run 5: `run-3m1` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Standards cross-reference index for errata and conformance statements.
- Review 1: `rev-3ad` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-uxe` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Re-read every cited passage against its retained source and check which edition the erratum names.
  - Basis digest: `sha256:b21504378aae11a30f736bd447f12b9d9785d6ee3312be504bdc20b86dadcdd3`
- Review 2: `rev-3rh` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-uxe` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the cited passages and their origins.
- Retrospective 1: `retro-12a` revision 1, describes the case at sequence 51, head `sha256:8c436497cd7e82af0b538ffa91507d89e49c22bec7b4cb98cd254ad0b0b582de`.
  - Method attempted: Trace each passage to its origin and search the registries for corrections
  - Effective step: Tracing restatements to one origin kept three acquisitions from counting as three confirmations. (support `assess-37f`)
  - Invalid or misleading step: The earlier 64-frame judgment rested on the edition the erratum corrected. (support `assess-37f`)
  - Residual unknown: No measurement on a build of the named edition.
  - No reusable lesson: One source family; no method was compared with another.
- Source 1: `src-oyo` revision 3, primary-specification.txt / primary-specification.txt.
  - File 1: `art-3n8` revision 1, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-oyo` was withdrawn. Partly withdrawn from use as evidence.
  - File 2: `art-2ve` revision 1, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-oyo` was withdrawn. Partly withdrawn from use as evidence.
  - File 3: `art-2eg` revision 1, bytes `sha256:92d64bbeded56bb9ca9bca323a0d883663fe656e4d089f209b8af1312e485370`, 426 bytes. Needs review: `src-oyo` was withdrawn. Partly withdrawn from use as evidence.
- Source 2: `src-17o` revision 2, trade-article.txt / trade-article.txt.
  - File 4: `art-fb6` revision 1, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 5: `art-21e` revision 1, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 6: `art-256` revision 1, bytes `sha256:77fb8738c32311ead7f865a20a6e2ee1201b9f99aff9664287d62d25ad19e854`, 229 bytes.
- Source 3: `src-2ij` revision 2, blog-post.txt / blog-post.txt.
  - File 7: `art-2h7` revision 1, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 8: `art-23m` revision 1, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 9: `art-x8t` revision 1, bytes `sha256:5eb28bb3c644542e055a0a7c1a6979202a865a955dee9c7d3d41b0ba9bdec598`, 221 bytes.
- Source 4: `src-2d5` revision 2, first-party-erratum.txt / first-party-erratum.txt.
  - File 10: `art-2k8` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 11: `art-3uv` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 12: `art-2si` revision 1, bytes `sha256:5a313a553420f24f20e124bf7cdc70441a4a5d9cf47262cf8ee2c7926776526f`, 241 bytes.
- Source 5: `src-2ai` revision 1, search-coverage-input.json / search-coverage-input.json.
  - File 13: `art-2tw` revision 1, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 14: `art-2hu` revision 1, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 15: `art-z9z` revision 1, bytes `sha256:9a9377d777d4326e23e8458c46154f766450e44a3b937d9dac68ca091fb4c2f1`, 253 bytes.
- Source 6: `src-2rh` revision 1, Corvin errata register entry E-3.1-004 (not retained) / register:∕∕corvin-errata/E-3.1-004; no observation cites it.
  - File 16: `art-3jl` revision 1, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 17: `art-dc6` revision 1, bytes `sha256:1c662a6644986787f3665645dc5f474f4abcee1df90fbce0741020a8f58603d3`, 359 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-201 brief --snapshot 52 --head-hash sha256:d7d4acb07a83cc2721ba75940f0857e2bc6a0e6b0c5d0f008f07a20a54d22539`
- A verifiable copy: `investigation --case case-201 export --kind case-report --audience internal --snapshot 52 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
