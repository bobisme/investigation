# Do the existing Flint citations need additional syntax?

**Draft.** Case `case-17x`, active. No answer is recorded yet. Not final: no answer is recorded. Full case: `case/index.html`.

## Summary

**Stop the additional syntax for now.** In a matched replay of one Flint case, the integrated workflow preserved both workload sizes, the adverse arithmetic control, and the measurement caveats with 4 evidence-discovery commands instead of 16 and no copied source quotations instead of two. Contextual disclosure put both cache passages beside the claim, but going to a full record and back did not restore the exact place. `obs-10v` `obs-23u`

**What to do:** Keep the existing IDs. Fix return from a pinned full record to the originating citation, and make the permitted read beyond a passage easy to find. Keep checking what the evidence supports in review. `obs-v15` `obs-23u`

## Findings

### Matched inputs and routes

Build both CLIs with `cargo build --locked -p investigation-cli`: baseline `c80412be3e3abc36ddd5d59029f5a71e6ae364e6` from [bn-c0wc](bn-c0wc.md) and integrated `09d25690c001b848d6270908169364ee4c3d990f`. Use audience `internal` and the four frozen questions in bn-c0wc. [bn-2egr](bn-2egr.md) identifies the sole archived report and the separate raw archive task. [ADR 0042](../../../docs/adr/0042-report-evidence-at-the-cited-revision.md) makes grammar conditional on what this comparison finds. `obs-3hz`

Copy only Flint case-337: workspace marker and config, case genesis, the selected event prefix and the retained blobs named by events and artifacts. Both author copies start at sequence 21, head `4c29f8f4294be3e5922a085d0ac1eaa469cb20eefdde8cac65ce6208653d4c19` (48 files each). Both archived readers start at sequence 85, head `c46582537c81fdf59f294859a46d983a26f73dfdfd09f957bfc32fc4433946c9` (162 files each). Paths and SHA-256 matched, including a recheck against Flint after both submissions. The two primary readers opened the same rpt-3kl revision 1, checked at sequence 21 and submitted in event 22: 3,734 bytes, SHA-256 `1f0b0ffe6b339af8fe951aff6a622fa7bfc0354a9007a95abc2e71eb90373dba`. A second pair of private browser sessions opened the same newly authored, ID-only report at sequence 22 to isolate what direct citations change in the viewer. `obs-3hz`

### Authoring from the same starter

Both `report draft --starter` outputs had ten writing slots and six material blocks and matched after normalizing the copy path. I wrote shared prose from the starter and checked evidence, with two inline quotations in the baseline arm: the export result and the final arithmetic value, each shortened from a starter excerpt. The integrated arm used the same legacy backticked IDs and no source quotations. Commands below count actual invocations for the completed writing paths. They exclude pin checks, later correction reads and deliberately damaged probes. `obs-10v`

| Operation | Baseline | Integrated |
| --- | ---: | ---: |
| Starter | 1 | 1 |
| Evidence discovery: export and harness | 8 | 3, including the packet shared with whole calls |
| Evidence discovery: whole calls | 3 | 0 additional |
| Evidence discovery: cache and controls | 5 | 1 |
| Checks before submit | 2 | 2 |
| Submit | 1 | 1 |
| Total CLI commands | 20 | 8 |

The baseline ran 12 `show --depth full` calls and four `source read` calls. The integrated CLI ran `report evidence` for concl-3va and concl-2pf and two context reads, art-hh3 6–11 and art-35v 53–88. The export packet had 11 IDs, 12 revisions and 18 links; the cache packet had nine IDs, 11 revisions and 18 links. The export packet marked its harness preview truncated. In the export graph, assess-wi7 points to obs-dd9 revision 1; assess-2q6 and the conclusion point to revision 2. Both select the same bytes, but only revision 2 offered a copyable citation. The cache graph kept two revisions each of obs-llg and obs-dco. `obs-239` `obs-1w9`

Both initial checks had zero refusals and three warnings: the wording of the paired-ratio caveat did not match the validating review closely enough, and two still-open phase explanations were unnamed. One edit pass spelled out the existing caveat and named the two open explanations. Both final checks had 21 resolved references and zero warnings. The baseline submitted rpt-2jt revision 1 with two verified inline quotes; the integrated arm submitted rpt-2aq revision 1 with zero quotes. Both checked snapshot 21. A separate unit typo inside the manual export quote was refused by both binaries; a wrong derived telemetry median in prose passed in both, even beside a valid arithmetic quote, and also passed in the ID-only report. Neither damaged version was submitted. `obs-10v` `obs-v15`

### Reading the four frozen questions

Browser counts are clicks and Back actions on the completed route, including return; they exclude setup, scrolling, waits and diagnostic repeats. Both browser runs used agent-browser 0.45.0 with Chromium 147.0.7727.50. `obs-23u`

| Frozen question | Evidence checked and remaining gap |
| --- | --- |
| **1. What improved?** | The retained log shows 133,991 → 126,911 ns (134.0 → 126.9 µs) on one 512 × 4 string matrix; both printed arrays have 47 values and their middle entries reproduce those medians. The harness checks equal output and conversion charges, alternates 47 batches of 64, and computes ratios before sorting. The reported paired ratio 0.9455 cannot be recovered from the printed marginals. On the archived report, both builds took four clicks from the second concl-3va link through obs-dd9 and src-2cg to art-hh3, then four Back actions restored that exact link at scrollY 672 and top 293.47 CSS px. No array appeared on the artifact page. On the shared new report, both builds could open the result and harness excerpts and return in four actions; neither showed the array or the ratio computation beyond the recorded passage. Both needed the two CLI context reads. |
| **2. Does it carry through to whole calls?** | Seven matched rounds gave +0.21% (128-row warm) and −0.61% (512-row round trip); 21 adjacent pairs gave +1.98% and −0.78%. Both Drafts preserved the marginal latency values in µs separately from the paired changes. The varied host load and lack of a formal noise floor leave hyp-vr5 open; there is no repeatable gain across both sizes. On the shared new report, both builds took four actions to inspect both cohort excerpts and return. The integrated path stayed in the report. |
| **3. Why decline the cache?** | Warm telemetry improved from 122.169 to 96.502 µs while arithmetic regressed from 384.383 to 446.705 µs; later placements mixed signs, and fast hash hurt warm telemetry while helping round trip. Both Drafts retained both sides and kept hyp-1vl ruled out within scope. The original quote captures only the final arithmetic value. On the shared new report, six actions opened and closed the three integrated disclosures, versus eight in the baseline, where obs-llg and obs-3jg each also needed an “Inspect 2 excerpts” click. The integrated viewer showed both ranges separately in each case. |
| **4. What changed?** | At 21, q-2ma revision 1 was open because the phase boundaries were incompatible. At 85, both viewers marked the old Report **Needs review** and showed **What changed (9)**. In each, three clicks (q-2ma, concl-3ag, then the obs-2kc excerpt) exposed the aligned diagnostic, and two Back actions returned. The question is now revision 2, answered by concl-3ag revision 5: guest including result admission leads at 171.153 µs, input 64.757 µs, export 36.710 µs. The diagnostic whole call is about 12% slower than the archived path; the exact split is specific to the diagnostic. Both CLIs rechecked the original at 21 with 12 references and two matching quotes. At 85 both quotes still matched, but three newly current conclusions were uncited (concl-3ag, concl-7vx and concl-97m), and the check refused with one additional open-hypothesis warning. |

The archived report has no direct observation cited for export or cache, so their quotes gained no contextual panel. Its three direct phase observations did: opening obs-lpf showed a verified historical revision 1 excerpt, with no later timing presented as part of it. On the shared new report, both occurrences of obs-dd9 resolved to revision 2. Closing the inline panel focused the second occurrence as intended. Following **Open full record · revision 2** and pressing Back reopened only panel 2, but the occurrence was offscreen and did not have focus (top −506.39 px, versus 307.61 before opening). **Close evidence** restored focus to occurrence 2, at top 62.61 px. The baseline direct link and Back restored the second occurrence to its original 307.70 px. `obs-23u` `obs-1ue`

## Limits

One answer-informed operator, one case, two local builds, no blind or independent reader and no elapsed-time result. The command counts compare the routes taken, not the shortest possible routes or author productivity; the baseline could also have used only IDs. The two authored versions deliberately shared prose. The trial covers internal live viewing and retained text on this case, with neither a fresh case nor a portable-rendering or changed-access exercise. The raw archive task and independent human release gate are separate. `obs-3hz` `obs-10v`

## What would change this

First verify that the full-record return preserves focus and position for a repeated citation, and that the route beyond the selected passage preserves the artifact and revision. Reconsider grammar only if independent matched authors or readers still make quotation or attribution errors that those changes cannot address. The frozen cache and hash examples need two ranges each, the export arrays and ratio computation are outside their respective recorded passages, and changing a citation’s spelling would neither fix return behavior nor check the numbers in prose. An automatic single-passage quote would leave these gaps. `obs-1w9` `obs-v15` `obs-23u`

---
Terms: marginal median = median of one timing series; paired ratio = ratio computed from matched observations before taking the median.
