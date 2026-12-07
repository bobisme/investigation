# What is the maximum unacknowledged frame window of the Corvin relay at firmware build 3.1.4, and do three independent…

**Draft.** Closed as answered on 2026-12-07, but not final: Answer 2 is not validated.

Next step: `investigation --case case-16h next` names what can be done now.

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
- Recorded against it: The specification, a trade article and a blog all state 64 frames. Needs review: Source 1 (`src-ubt`) was withdrawn.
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

row 4 Maximum unacknowledged frame window .......... 64 frames. Needs review: Source 1 (`src-ubt`) was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 14, quote verified:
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
A sender shall not have more than 64 frames outstanding. Needs review: Source 1 (`src-ubt`) was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 9, quote verified:
```text
A sender shall not have more than 64 frames outstanding.
```
Firmware builds numbered 3.1.x implement Edition 3.1. Needs review: Source 1 (`src-ubt`) was withdrawn. Partly withdrawn from use as evidence. `primary-specification.txt` line 5, quote verified:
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

- Case `case-16h`, snapshot 52, head `sha256:79fc00a68bf2a8a9ba5f9f3ba62d28ea432eecef4d0a88da096c540a30ecb8b2`. Rendered as `case-report` by `inv.export.case-report.v27` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-16h` revision 2, status `closed`, outcome `answered`, mode `explore`.
  - Closure reason: The sources answer the question for the named build within their stated limits.
  - Reopen condition: A measurement on a build of the named edition, or a later erratum.
  - Unresolved at closure: `q-38r` (Open: not answered yet).
- Question 1: `q-1pn` revision 2, recorded `answered`.
  - Recorded answer: conditional: 48 frames for build 3.1.4 if erratum E-3.1-004 remains in effect and the Edition 3.1 mapping holds, with the article bench test as separate, limited, consistent evidence.
  - Context: Named build 3.1.4; builds 3.1.x implement Edition 3.1 (primary-specification.txt, Section 2.3).
- Question 2: `q-38r` revision 1, recorded `open`.
- Answer 1: `concl-mjq` revision 3, recorded `validated`, accepted with review `rev-1wz` revision 1.
  - Reviewed basis: `sha256:9a24265b621b73387b8814d50d1e287295770959dbe70213cc5cb1fdb4bef596`
  - Confidence: `low`. Rationale: One first-party correction and one limited bench test.
  - Confidence limitation: bench unit build 3.1.2 differs from named build 3.1.4; one unit only.
- Answer 2: `concl-29w` revision 1, recorded `candidate`, claim form `absence`.
  - Confidence: not assessed.
- Explanation 1: `hyp-33x` revision 1, recorded `proposed`.
- Explanation 2: `hyp-2te` revision 1, recorded `proposed`.
- Explanation 3: `hyp-34w` revision 1, recorded `proposed`.
- Assessment 1: `assess-2zq` revision 1, recorded `current`, effective `needs_review`, relation `supports`, about `hyp-33x` revision 1.
- Assessment 2: `assess-1xf` revision 1, recorded `current`, relation `supports`, about `hyp-2te` revision 1.
- Assessment 3: `assess-3ut` revision 1, recorded `current`, relation `supports`, about `hyp-34w` revision 1.
- Observation 1: `obs-1xn` revision 2, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-b10` revision 1 of source `src-ubt` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 2: `obs-3db` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1vg` revision 1 of source `src-659` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 3: `obs-2ts` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1da` revision 1 of source `src-1hi` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 4: `obs-2ee` revision 3, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1vg` revision 1 of source `src-659` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 5: `obs-3ms` revision 2, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-z7u` revision 1 of source `src-bik` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 6: `obs-9vk` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-b10` revision 1 of source `src-ubt` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 7: `obs-25n` revision 1, recorded `active`, effective `needs_review`, validity `valid`, evidence kind `observational`; quotes artifact `art-b10` revision 1 of source `src-ubt` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 8: `obs-go2` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-1vg` revision 1 of source `src-659` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 9: `obs-hir` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-z7u` revision 1 of source `src-bik` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 10: `obs-9wj` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-z7u` revision 1 of source `src-bik` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 11: `obs-1g6` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-b10` revision 1 of source `src-ubt` revision 1.
  - Extraction method: Quoted the passage byte for byte from the retained document.
- Observation 12: `obs-2ap` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2hw` revision 1 of source `src-6f9` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 13: `obs-32h` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2hw` revision 1 of source `src-6f9` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 14: `obs-2on` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2hw` revision 1 of source `src-6f9` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Observation 15: `obs-2ct` revision 1, recorded `active`, validity `valid`, evidence kind `observational`; quotes artifact `art-2hw` revision 1 of source `src-6f9` revision 1.
  - Extraction method: Read result_count from the retained search log.
- Run 1: `run-28m` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Corvin errata register for errata and conformance statements.
- Run 2: `run-1t2` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Corvin edition index for errata and conformance statements.
- Run 3: `run-1mx` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Interoperability lab results registry for errata and conformance statements.
- Run 4: `run-3c7` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Vendor advisory archive for errata and conformance statements.
- Run 5: `run-1fj` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: Search Standards cross-reference index for errata and conformance statements.
- Review 1: `rev-1wz` revision 1, recorded `submitted`, kind `validation`, verdict `supports`, of `concl-mjq` revision 2; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Re-read every cited passage against its retained source and check which edition the erratum names.
  - Basis digest: `sha256:9a24265b621b73387b8814d50d1e287295770959dbe70213cc5cb1fdb4bef596`
- Review 2: `rev-s8v` revision 1, recorded `submitted`, kind `blindspot`, verdict `gaps_identified`, of `concl-mjq` revision 3; in a separate session that saw the answer (`fresh_context_unblinded`); it shares its evidence.
  - Method: Read each audit finding against the cited passages and their origins.
- Retrospective 1: `retro-1b2` revision 1, describes the case at sequence 51, head `sha256:9cd11490fdda7b79b9c1a7a9c09aa8e07d1df57b309d68e52ec72f4c0705b6df`.
  - Method attempted: Trace each passage to its origin and search the registries for corrections
  - Effective step: Tracing restatements to one origin kept three acquisitions from counting as three confirmations. (support `assess-2zq`)
  - Invalid or misleading step: The earlier 64-frame judgment rested on the edition the erratum corrected. (support `assess-2zq`)
  - Residual unknown: No measurement on a build of the named edition.
  - No reusable lesson: One source family; no method was compared with another.
- Source 1: `src-ubt` revision 3, primary-specification.txt / primary-specification.txt.
  - File 1 (original): `art-lw7` revision 1, the acquired bytes, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-ubt` was withdrawn. Partly withdrawn from use as evidence.
  - File 2 (derivative): `art-b10` revision 1, decode_utf8 of `art-lw7` revision 1, the same bytes, bytes `sha256:50996abbec8177f12b4d4c7b326a7cdba3e5def484c90315d46890d43168b587`, 692 bytes. Needs review: `src-ubt` was withdrawn. Partly withdrawn from use as evidence.
  - File 3 (manifest): `art-isx` revision 1, the retained import request, bytes `sha256:92d64bbeded56bb9ca9bca323a0d883663fe656e4d089f209b8af1312e485370`, 426 bytes. Needs review: `src-ubt` was withdrawn. Partly withdrawn from use as evidence.
- Source 2: `src-659` revision 2, trade-article.txt / trade-article.txt.
  - File 4 (original): `art-c7z` revision 1, the acquired bytes, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 5 (derivative): `art-1vg` revision 1, decode_utf8 of `art-c7z` revision 1, the same bytes, bytes `sha256:61b7f0969528e5236078ef9db4b89a5f3efaee8a994319c96a449aa1f5691775`, 815 bytes.
  - File 6 (manifest): `art-1py` revision 1, the retained import request, bytes `sha256:409be110c1be09712260f88fb925daba5a026d219a68de315ad25e56b32ec0f5`, 229 bytes.
- Source 3: `src-1hi` revision 2, blog-post.txt / blog-post.txt.
  - File 7 (original): `art-3eu` revision 1, the acquired bytes, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 8 (derivative): `art-1da` revision 1, decode_utf8 of `art-3eu` revision 1, the same bytes, bytes `sha256:92b6ba80e9389f9505f0fa74cf3de2ee6073f44b94aa255b170da8ecc02e3c03`, 355 bytes.
  - File 9 (manifest): `art-3sb` revision 1, the retained import request, bytes `sha256:66137ee9857a86ec247480d639aa79fb8aa115e2eb72c66932cf94888c68075b`, 221 bytes.
- Source 4: `src-bik` revision 2, first-party-erratum.txt / first-party-erratum.txt.
  - File 10 (original): `art-7bs` revision 1, the acquired bytes, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 11 (derivative): `art-z7u` revision 1, decode_utf8 of `art-7bs` revision 1, the same bytes, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 12 (manifest): `art-3ay` revision 1, the retained import request, bytes `sha256:579b2645b769d44d8b19fa1544c71754f574f997042a22458e1926bec16b554e`, 241 bytes.
- Source 5: `src-6f9` revision 1, search-coverage-input.json / search-coverage-input.json.
  - File 13 (original): `art-2hw` revision 1, the acquired bytes, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 14 (derivative): `art-1pm` revision 1, decode_utf8 of `art-2hw` revision 1, the same bytes, bytes `sha256:ed8f73dd46d8083b041394322c40a5cefa6caea0ad1fb261be163dd331a060af`, 1220 bytes.
  - File 15 (manifest): `art-yp9` revision 1, the retained import request, bytes `sha256:dbd88764f821e1f3fff512e1ef6680b09f97a1c3dcd5dccb395265fde31b96fd`, 253 bytes.
- Source 6: `src-2ok` revision 1, Corvin errata register entry E-3.1-004 (not retained) / register:∕∕corvin-errata/E-3.1-004; no observation cites it.
  - File 16 (original): `art-2j9` revision 1, the acquired bytes, bytes `sha256:e09cdd7d9dea13c84c43e278c7b2d7de47e38f289d106219c2800ca87d6e62c4`, 446 bytes.
  - File 17 (manifest): `art-dmg` revision 1, the retained import request, bytes `sha256:43329a3a496a864b6d6a99c9bdc76752f6571e2dc951c9fc1745da122e1079d0`, 359 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-16h brief --snapshot 52 --head-hash sha256:79fc00a68bf2a8a9ba5f9f3ba62d28ea432eecef4d0a88da096c540a30ecb8b2`
- A verifiable copy: `investigation --case case-16h export --kind case-report --audience internal --snapshot 52 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
