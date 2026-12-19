# ADR 0042 – Read report evidence at the cited revision

2026-12-19 · bn-24fa · Design for the existing syntax. Additional syntax is conditional on bn-2kug. No format change or migration is authorized here.

## Why

In the [Flint report](../../training/release-trial/experiments/bn-c0wc.md), the same result appears under two assessments. One cites observation revision 1 and the other revision 2. The source bytes agree. Treating them as one revision loses the basis for review. Both quotes in the original report still match after its open question has an answer.

The [handoff cases](../../training/release-trial/experiments/bn-2egr.md) separate three more questions: can we read the bytes, is the observation sound, and should we still act on the conclusion? A superseded conclusion can have current freshness. A measurement's raw archive may be linked only through a judgment.

## Decision for existing reports

Keep [ADR 0035](0035-the-agent-writes-the-final-report-and-the-tool-checks-it.md). An author chooses the evidence and writes the reasoning. Investigation verifies identity, access and byte equality. A reviewer judges support, including whether the selected passage omits a contrary result. A verification badge must name its object, such as “Quoted lines match the retained source.” Never label the claim verified on that basis.

Start with the existing checker’s backticked IDs, hand-written quotes, CLI discovery and web disclosure. Example:

```markdown
Export improved on the retained matrix (`obs-dd9`). The two whole-call
cohorts gave mixed results (`obs-2jc`, `obs-2qa`). `hyp-vr5` remains open.
```

1. **Identify the report.** Select the exact case, audience, report ID and revision. Verify the journal, report text digest and checked snapshot. Derive occurrences from the original UTF-8 bytes in document order. Each carries a half-open byte span, one-based start line, kind, ordinal and target. Preserve CRLF and Unicode offsets; generated footnotes, viewer markup and code-point counts cannot supply offsets. Never store a second copy of the prose or passages.
2. **Resolve at the checked snapshot.** For a new check use that snapshot's exact record IDs and revisions, with the existing case and audience checks. On stored reports bind direct record occurrences through `ReportBody.cited_refs`. Repetition produces several occurrences but only one direct revision per ID. Follow each record's own revision references independently, including assessments, judgments and linked artifacts. Keep separate paths even if their bytes agree. A derived support link does not add a direct citation, expand the report's review basis or alter its freshness rules.
3. **Preserve manual quotations.** Keep all existing inline and fenced quote forms, line ranges, limits, caveat warnings, validation and diagnostics. A matching source line in an old report need not have an explicit observation in `cited_refs`. Verify using the legacy rule at the checked snapshot. Label any inferred match separately; never invent a stored binding. If several records fit, do not choose one for disclosure by title or iteration order. Preserve the original verdict; offer only disclosable alternatives. An exact selector must be contained in one recorded passage (ADR 0034).
4. **Apply today's disclosure rules before returning data.** Intersect the stored audience, requested audience and current policy for every step. Honor withdrawal, erasure, restriction and retention even during historical reads. Use the same checks for HTML, JSON, text, exports, search, errors and commands. Suppress restricted titles, IDs, content, selectors, digests, counts and links, including hidden markup and accessible labels. If the authored text itself would disclose protected evidence, withhold the affected report from that output. Preserve canonical bytes under existing retention rules. Do not use cached passages to bypass a failed read.
5. **Return facts separately.** For permitted evidence show the pinned ID and revision, source and artifact identity, selector, digest, integrity, exact bytes or a reason unavailable, validity, use, lifecycle, limits, freshness and safe read action. Keep historical status distinct from a labeled current update or correction (ADR 0037). Use a generic unavailable result where a more specific reason would leak information. Unknown, ambiguous, missing, corrupt or inconsistent bindings never fall back to latest. A restricted record must be indistinguishable from an unknown one to an unauthorized reader.
6. **Keep submission atomic.** Recheck at submission. Refuse a changed case, wrong snapshot, digest mismatch, mismatched direct revision or duplicate stored reference. Preserve existing warnings, Draft reasons, stance, rival, review and closure checks. A correction is a new report revision; leave earlier reviews and objections on their original basis. A historical read never resubmits, silently updates or certifies a report. Show the recorded verdict separately from any present-day failure to reproduce it.

Use one deterministic resolver for the checker and readers, with no model call. The CLI should expose the evidence paths and runnable reads. The viewer should disclose the selected passage beside the claim and return to the initiating occurrence even when another link has the same ID. A portable rendition may number evidence by first occurrence and reuse a note for the same pinned target and selector. Keep a return link per occurrence. Export the authored Markdown separately, byte for byte when permitted. Treat evidence as inert data throughout.

## Conditional grammar

Only proceed if matched Flint tasks show residual quotation or navigation errors or effort after the existing-ID improvements. Record the decision in bn-2kug. If those improvements suffice, defer both additions. The following is a specification for that decision, not syntax available today.

**Versioning is necessary.** A literal token in an old document can name an observation also cited in backticks. Neither the text nor the reference set distinguishes intent. Legacy is the default forever for unversioned records. Do not infer a dialect from dates, token presence, HTML comments or the installed binary. Before enabling a new dialect require explicit author opt-in and a durable, integrity-bound discriminator on each new submission, covered by replay and review. Specify its wire compatibility and older-reader refusal in a separately approved format decision. Without such a mechanism leave the grammar disabled. No rewriting old journals, automatic upgrades or changes to old digests.

In the proposed dialect retain the legacy checker for legacy forms. Use a Markdown parser with source offsets for the new forms. Inspect original bytes in eligible text runs, before rendering and without decoding entities into tokens. Never rescan output. Recognize only:

- `[@obs-ID]` in ordinary paragraph prose, including list paragraphs and emphasis. ID here stands for the complete nonempty lowercase ASCII base36 suffix. Require the exact case-local observation ID. Each token stands alone syntactically; no whitespace, revision suffix, range or group inside. Adjacent tokens are allowed. A token contributes a reference, never an assertion that a sentence matches a source.
- `{{quote:obs-ID}}` as the sole content of a top-level paragraph on one line, with optional horizontal whitespace that does not create code. Require one eligible, active, valid, in-use, verified text passage at that revision. Expand the entire passage, with provenance. Require matching retained bytes, source digest and selector, permitted disclosure and no supersession or outstanding validity dispute. Refuse multiple passages or over-limit excerpts (more than 12 lines or 1,200 characters); offer a manual exact subrange or an ID. Never trim, concatenate, paraphrase or silently choose the first passage.

An odd run of backslashes immediately before the opening delimiter escapes it; an even run leaves it active. Treat code spans, indented and fenced code, raw HTML including comments, link and image labels, destinations, reference definitions, autolinks and generated content as literal for the new forms. Markdown link syntax takes precedence. Never combine fragments across nodes or lines. Reserve unescaped `[@obs-` and `{{quote:` in eligible prose: malformed attempts there fail with the original line and a safe example or escape. Other bracketed prose remains ordinary Markdown. These exclusions do not relax existing checks on legacy IDs, loose quotes, fences or unfinished material.

## Acceptance and compatibility tests

Run each row on an otherwise passing report. “Literal” means no additional reference or expansion. Independently enforce every existing check. Compare CLI text and JSON verdicts, diagnostic locations, stored revisions, rendered text and permitted read targets. Include both live and portable views.

| Fixture | Required outcome |
| --- | --- |
| Unversioned ADR 0035 samples, old literal `[@obs-a]` or `{{quote:obs-a}}`, even alongside a backticked `obs-a` | Same verdict, citations, warnings, bytes and digest on replay and restore; new forms literal |
| Backticked `obs-a` twice, including after multibyte text and CRLF | Two ordered spans, one stored reference; return to the link used |
| Legacy inline single line and exact fenced subrange | Preserve pass; refuse changed whitespace in source content, invented lines, crossed passages and mismatched fences as before |
| Two titles alike, same text, distinct sources | Explicit ID follows the pinned artifact; unresolved ambiguity never picks a convenient match |
| Same ID at different revisions along two support paths | Preserve both paths; no substitution even for identical selectors |
| Missing, hidden or other-case direct ID; changed head during submit | Refuse new submission without recording it; no hidden detail |
| Valid bytes but invalid, disputed, revised or superseded evidence | Retain legacy warning rules and show states separately; refuse automatic quotation |
| Later restriction, erasure, withdrawal, missing bytes or bad digest | No excerpt or fallback; refuse new dependent quote; protect authored text and explain only as authorized |
| Judgment linked to binary, byte range, structured selector or measurement without a text passage | Allow visible ID; refuse automatic text quote. Offer a permitted digest-bound byte range for binary, never a line read |
| Opted-in `A [@obs-a][@obs-b], again [@obs-a].` with no link definitions | Three occurrences, two direct references; same result mixed with equivalent legacy IDs |
| Opted-in `\[@obs-a]`, `\{{quote:obs-a}}`, code, comments, links or fenced token examples | Literal; no recursive parsing even when verified source text contains tokens, HTML or fence runs |
| Opted-in `[@obs-]`, `[@obs-a,b]`, `[@obs-a:2-4]`, `[@obs-a` or `{{quote:obs-a` | Refuse at opener; show complete syntax and manual range alternative |
| Opted-in standalone `{{quote:obs-a}}` with one eligible passage | Exact inert passage and provenance in derived output only; raw token remains in authored bytes |
| Same request inline, in a list paragraph, duplicated on one line, with a range, or with two recorded passages | Refuse; split paragraphs, cite by ID or hand-quote a single exact range |
| Restore with altered text, missing direct pin, duplicate conflicting pin or unknown dialect | Fail closed on the affected interpretation; never repair a journal by guessing |

The two held-out correction tasks remain outside prototype tuning. A successful mechanical rehearsal does not replace the independent human reading gate.
