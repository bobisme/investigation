# Can the paired report traceability pilot support a larger development comparison as scored?

**Final.** Case `case-1zz`, closed 2026-12-15. Answer `concl-3oy`, validated by a self-review in the same session (`rev-2f3`). The local archive contains the full case.

## Summary

**Hold the larger comparison.** The pilot delivered all 16 reports. Half could reach a blinded reader. All four Haiku reports in the CLI arm were excluded (`obs-1lt`, `obs-84i`). The parser also missed valid citations in reports from both arms (`obs-16k`, `obs-17x`). A model reader cannot establish human comprehension. The revised parser was checked on examples that motivated the change.

**Review blinding losses on matched examples from both arms.** Retain the original location even when a citation cannot be verified. Preserve every quotation, and flag any report that cannot be safely transformed.

## Findings

### 1. What we tested

`design.txt` lines 1–3 (`obs-aky`):
```text
Two spent development families, original and twin, both arms and both participant models. 16 assignments.
Participants gpt-6-luna, haiku. Fixed reader haiku. Budget set ceilings-2026-11-30.
Manual audit sample fixed to all eight original-variant reports before evaluating participants.
```

Both participants answered first. The final participant then received the same report instruction and a fresh budget in either arm. For each eligible report, a fresh reader saw only the blinded report, original sources and four questions. It could look up lines in the supplied material. Its answers measured verification with sources available.

### 2. The reader comparison lost half the reports

`results.txt` lines 1–3 (`obs-1lt`):
```text
16 scheduled. 16 original tasks completed. 16 readable reports. 8 reader sessions attempted.
Blinding excluded 5 CLI reports and 3 notes reports. These reports have no reader score.
8 completed readers. 32 question records. Distinct phase sessions, unchanged answer hashes, read-only reader inputs and network isolation verified.
```

`results.txt` lines 10–11 (`obs-84i`):
```text
gpt-6-luna retained 2 of 4 matched reader pairs. Weighted difference —.
haiku retained 0 of 4 matched reader pairs. Weighted difference —.
```

A missing reader score says nothing about report quality. Even a perfect score on the remaining reports cannot recover the missing comparisons. With only two families we report no confidence intervals.

| Participant | Arm | Assignments | Answer | Coverage | Quote accuracy | Promotions | Reader score | Reader n | Calls | Seconds |
| --- | --- | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: | ---: |
| gpt-6-luna | CLI | 4 | 0.950 | 0.243 | 0.457 | 0.000 | 0.844 | 3 | 2.000 | 11.213 |
| gpt-6-luna | Notes | 4 | 0.900 | 0.332 | 0.640 | 0.000 | 0.885 | 3 | 2.000 | 26.157 |
| haiku | CLI | 4 | 0.800 | 0.247 | 0.547 | 0.250 | — | 0 | — | — |
| haiku | Notes | 4 | 0.850 | 0.329 | 0.343 | 0.250 | — | 2 | — | — |

These are the frozen results from the four participant and arm rows in the retained results file. Answer is successor correctness. Coverage is the fraction of extracted claims carrying a citation. Quote accuracy is the fraction of citation occurrences whose text could be verified at the cited location. Promotions is the share of reports triggering a keyed overclaim. Higher values for that column mean more flagged reports. None of these checks establishes entailment.

The means weight domains equally. A dash means a domain has no usable observations. Both Haiku readers for notes saw the same family, so the domain-weighted score is unavailable. Reader n counts scored reports. Calls and seconds cover attempts with observable effort. Reader scores use lexical rubric matches and may miss equivalent answers or accept an incorrect addition.

### 3. The parser missed ordinary Markdown

`audit.txt` lines 1–2 (`obs-16k`):
```text
In r0009, nine source selectors sat entirely inside Markdown code spans. The frozen parser found zero citations.
In r0003, the frozen parser accepted zero of fifteen citations. It treated single-quoted excerpts as missing.
```

`audit.txt` lines 3–4 (`obs-17x`):
```text
On scratch copies the revised parser verified nine occurrences in r0009 and nine in r0003 against the original sources.
All eight original-variant reports were audited. The valid counts for the other six were unchanged. No frozen scores changed.
```

One report wrote the filename and line range together inside backticks. Another used single quotation marks. On copies of the reports, we changed how the parser recognizes those forms. The new matches passed the source check. The table above still uses the original parser. The scratch check shows the problem is reproducible. It does not estimate how often this happens elsewhere.

### 4. Removing tool clues can lose a report

`audit.txt` lines 5–6 (`obs-24u`):
```text
Blinding failed for r0002 and r0004 on record IDs, r0003 on a notes filename, and r0011 on the word investigation.
The original parser counted isolated attribution words and comma-separated line fragments as claims in some reports.
```

The transform must preserve the substance and source mapping of a report. It withheld the report when an identifying marker remained. One exclusion was the ordinary noun “investigation”. A safer transformation needs to handle generic wording and distinct record references while leaving quotations intact.

## What else we considered

We ruled out using the frozen measures unchanged for a wider comparison (`hyp-2x5`). The same source text earned different credit after a parser change (`obs-17x`).

The evidence supports the explanation that citation syntax and blinding losses affect what the pilot can measure (`hyp-1ir`, `obs-16k`, `obs-24u`). We cannot infer which tool produces easier reading.

## Limits

A model reader cannot establish human comprehension. The revised parser was checked on examples that motivated the change. We used two spent families and a same-session self-review. Segmentation and quote attachment are approximate. Timing includes host contention.

## What would change this

A fresh matched pilot with independently audited citation recovery and usable blinded readers in both arms for every family and model. Test readers unfamiliar with the cases before making claims about people.

## Method

The participant was build `586a6fb9`. The pilot used adapter 4e, assignment seed 1, subset seed 20261128 and two participant lanes. Debugging-07 and measurement-17 each supplied the original and the assigned twin. We checked the frozen manifest, original answers, report digests, phase identities, reader isolation, all question records and the per-arm denominators. The eight original-variant reports were the prespecified audit sample. The citation corrections were made in a separate workspace after the pilot plan was frozen. No reserve or sealed families were used.

The trial is `bn-6yda-586a6fb9-pilot`. The plan digest is `2bd234b91fd330323e57458b6387a0eda97f57e7619d3f7583144eefdd46052e`.
