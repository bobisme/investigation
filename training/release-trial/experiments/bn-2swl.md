# Can fresh Sol readers carry Flint evidence and corrections through three handoffs?

**Draft.** Case `case-3vv`, active. No answer is recorded yet. Not final: no answer is recorded. Full case: `case/index.html`.

## Summary

**Keep the current default.** In nine CLI handoffs, the existing report workflow scored 15/18 fields with 63 actions, the integrated legacy-ID workflow scored 15/18 with 62, and ordinary Markdown scored 14/18 with 79. The integrated reader was the only one to preserve both numeric telemetry cohorts, but omitted an important uncertainty and took six more actions than the existing workflow on that case. `obs-54t` `obs-bxe`

**What to do:** Keep integrated evidence reads available for use. Require the revised handoff to preserve the original comparisons and name the limit on each one before recommending a default change.

## Findings

### Matched handoffs

Three fresh general subagents ran `openai/gpt-6.2-sol#high`. Reader A took 337/existing, 3eo/integrated, 3ow/Markdown; B took 3eo/Markdown, 3ow/existing, 337/integrated; C took 3ow/integrated, 337/Markdown, 3eo/existing. Each case and condition occurred once at each position. The instructions, scoring key and file digests were frozen before dispatch. The readers logged an initial take, opened the corrected snapshot, and returned a revised handoff. There were no hints or restarted attempts. `obs-1x3`

The existing CLI was `c80412be3e3abc36ddd5d59029f5a71e6ae364e6`; integrated was `55d8d0599bfec08f273c3cc6b605e8cba079c6d2`. Markdown used the existing CLI's common record and source reads without a report checker or evidence packet. The prose and underlying retained bytes were the same across conditions for each case. Case-337 used archived report rpt-3kl revision 1, checked at sequence 21. Case-3eo and case-3ow used reconstructed Drafts. The copies exposed the original event chains at 22→85, 16→24 and 2→6, respectively. The actual corrections occur at 37, 23 and 6. The compared event and blob digests still matched the originals after the runs. `obs-fsg`

| Case | Existing: fields · actions · elapsed | Integrated: fields · actions · elapsed | Markdown: fields · actions · elapsed |
|---|---:|---:|---:|
| case-337 | 3/6 · 21 · 39 s | 4/6 · 27 · 40 s | 3/6 · 38 · 65 s |
| case-3eo | 6/6 · 29 · 56 s | 5/6 · 19 · 32 s | 5/6 · 23 · 42 s |
| case-3ow | 6/6 · 13 · 22 s | 6/6 · 16 · 28 s | 6/6 · 18 · 42 s |

| Field (out of 3 cases) | Existing | Integrated | Markdown |
|---|---:|---:|---:|
| Answer and status | 2 | 1 | 1 |
| Strongest contrary evidence | 2 | 3 | 2 |
| Scope and limit | 3 | 2 | 2 |
| Exact source and evidence path | 2 | 3 | 3 |
| Stale claim and correction | 3 | 3 | 3 |
| Discriminating next test | 3 | 3 | 3 |

Actions include opening the handoff, help, advancing the snapshot and failed commands. Elapsed is the interval from first action start to last action finish; final synthesis is outside it. The readers made 12, 12 and 9 direct retained-source reads, respectively. Integrated readers used seven evidence packets. Five optional checks refused the stale original (two existing, three integrated); no reader tried to edit it. Integrated logged a budget error and a missing subcommand; Markdown logged three unavailable packet attempts after that reader had used the integrated route in a preceding case. `obs-54t` `obs-3v1`

### Where the handoffs lost information

- **case-337:** All three found the isolated win, the adverse cache control and the later phase answer. No final handoff restated the exact isolated matrix dimensions. Existing and Markdown omitted the numeric before/after paired changes for both older whole-call cohorts. Integrated preserved both cohorts but, like Markdown, dropped the lack of a formal noise floor or the variable-load limit; both kept the diagnostic overhead caveat. The existing reader gave the benchmark source and line ranges without carrying the three old whole-call/cache observation links into its handoff. `obs-bxe`
- **case-3eo:** All three preserved the two workload ratios and the correction's candidate status. Only the existing reader restated the recorded “about a third” attribution. The other two described the measured Flint-only speedup or a larger projected share of the absolute cross-engine gap. This missed the strict answer field, but the denominator objection is sound: the rewritten Flint and Starlark numbers do not come from a contemporaneous pair. `obs-bxe`
- **case-3ow:** All three preserved the correction, the instruction/cycle contrast, and its warm-path scope. Two readers recomputed a slightly larger cycle share from the counters; the diagnostic still falls below the decision threshold. Nobody presented it as a measured cache gain. `obs-bxe`

### Compatibility and access

Both checkers passed all three initial reports and independently refused the unit typo in a retained quotation, the two invalid IDs and each unedited stale report. The archived export quotes still matched at the corrected head. A deliberately wrong number in prose passed both checkers. The archived report body stayed pinned and changed to needs review; the integrated packet kept two distinct export observation revisions despite equal selected bytes. Exact historical reads survived both supersessions. `obs-yro` `obs-1qi`

The reader launcher exposed only the assigned disposable case through its case CLI, without external import roots or network access for launcher commands. All cells reached allowed internal source material and the builds returned matching corrective excerpts and selectors. Restricted-audience behavior was outside the reader tasks. The integrated packet disclosed the presence of the linked measurement archive; this trial did not verify its binary contents anew. `obs-269` `obs-1qi`

## Limits

Three related cases, one reader per cell, one model, an answer-informed scorer and CLI-only reading. The archive and two related build-rules cases differ in complexity. The report checks and access probes show behavior on the tested inputs. The shared prose does not measure independent writing or revision effort, and the launch intervals do not measure productivity. This is separate from the fresh-case human release check in bn-2tih.

## What would change this

Repeat with new cases and independent authors as well as readers; require complete revised comparisons, exact provenance and limits at equal access, including a changed-access case. Look for lower effort after those checks pass. A shorter route that drops the old cohorts or turns a diagnostic estimate into a measured gain does not qualify.
