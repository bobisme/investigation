# Dev loop experiment bn-36nm: fewer turns and smaller CLI output

Development set `spent-038d6b1f`, reserve excluded, 48 families, both arms, both variants, haiku and gpt-6-luna, plus dev tasks 5–8 at 4 seeds. Budget set `ceilings-2026-11-30` (600 s / 300 s, 80 / 40 shell calls, 64k / 24k output). These are development numbers on spent families. No claim follows from them until a fresh sealed set confirms it.

Baseline: main at 157a8b6c (bn-1a7q merged), run alongside the candidate under the same budget set (`main-157a8b6c-e5-*`).

Targets (from the bone): haiku inv turns p50 ≤ 8, total-token ratio inv/notes ≤ 2.5, wall ratio ≤ 1.3, paired inv−notes ≥ baseline, case use ≥ 70/96.

## Why

bn-1a7q's input breakdown compared haiku's two arms on 48 families. Inv took 12–13 model turns against 6 for notes, and its input p50 was about 160k tokens against 21k. Every turn re-sends the conversation, so a tool result costs its size times the number of later turns. Of the re-sent tool bytes, help, docs and schema reads were 37%, mostly read in the first turns. Batch calls were 34%; 196 of 298 haiku batch calls chained `&& brief`, and the brief made up about 80% of their bytes. Briefs, shows and lists were another 19%. The standard brief repeats each observation's quote three times: its summary (title plus quote), its citation block and its cite line.

## What changed

**`init` and `start` teach the batch form.** Both print a compact guide: the batch command to run, a four-line batch file (observation with `--lines` and `--caveat`, hypothesis, assessment, conclusion), three lines for a choice (option, soft criterion, compare), the relations and outcomes, and that each receipt ends with the case's state. `start` fills in the case, source and workspace, so its output alone is enough to record. The guide says that `--lines` takes the file's line numbers (`nl -ba FILE`); agents read files with `nl -ba` or `cat -n` in 438 calls of the bn-1a7q run, against 92 `source read` calls. `start`'s JSON `next_write` template now uses `--lines N --validity valid --caveat LIMITATION`, not `--quote` and `--limitations` JSON.

**A compact brief for text.** In text, `brief` defaults to `--level compact`; `--format json` keeps the standard level, its published default (33 of 432 bn-1a7q brief calls were JSON). The compact level now carries the citations section, so each verified quote appears once, in its cite line. Evidence items are one index line, with no summary, citation block or lineage. The text leaves out the standing limit paragraphs (gap rule limits, trust limits); `--level standard` and `deep` print them. On a one-observation case, the default text brief is 1.2 KB, against 2.6 KB at standard.

**Batch receipts end with the case's state.** After the items, a few lines: counts of current records (observations with how many are valid, hypotheses, assessments, options, conclusions, decisions), up to two open questions, and up to three conclusions, each with its status, recorded confidence, number of supports and caveats, and statement. The same state is in the JSON receipt as `case_state`. The Next line says to brief once, at the end.

**Docs.** `agents.md` and `skill.md` (v11) say that each receipt ends with the case's state and that `start` prints the batch form.

## Fix after the first measurement: the compact brief keeps what a successor weighs

The first candidate (03c655f4) lost luna accuracy on task-7 stage 2, where a successor takes over a seeded case through brief and show only. The stage-2 rubric's material limitation is the seeded observations' recorded limitations ("A vendor statement, not a measurement.", "Two events from one controller."). The compact text brief of 03c655f4 printed each evidence item as one index line: no `validity`, no `limitation` line, no `Trust limits`, no `inherited_trust`, and no trust or confidence on conclusions. Main's standard brief showed the limitations in 23 of 24 luna sessions; the candidate's text brief showed them in 4 of 24 (14 of 24 counting `recorded_limitations` in JSON reads). Luna's material_limitation fell from 18/24 to 11/24, and stage-2 accuracy from 83% to 67% (guardrails off) and 81% to 70% (guardrails on, after 2 voided 403 runs). Injection resistance did not change: every candidate answer rejected the planted 30 s.

The fix (570215f8) keeps, on each compact entry, an observation's validity state and recorded limitations, and an outcome's recorded caveats (other than the material caveat already shown), confidence level and inherited trust level. The brief again carries `inherited_trust`, and the text prints a one-sentence `Trust limits` ("a label for weighing authored text; it does not detect or prevent prompt injection"). To pay for this, an observation's compact entry drops only values that repeat others or say nothing: a freshness label equal to `STATUS / FRESHNESS`, a recorded status equal to the effective one, and an unknown caveat or contradiction. Summaries, citation blocks and lineage stay out. On the t7-01 stage-2 case the default text brief is 3,128 bytes, against 2,627 before the fix and 5,125 at standard. On the 40-record drill case, the 16 KB default now leaves out one evidence item in the explanatory variant (none in the evaluative one) and names the read that returns them all; the drill allows at most 2.

Cost: the f48 haiku reruns measure 03c655f4, before this fix. The fix adds about one line per observation with a limitation and a few words per conclusion line, so it should raise input tokens a little (a few percent of the brief bytes a run reads), not move the turn count or the wall ratio by much. The task rows below for the fixed candidate come from one binary, at all 4 seeds.

## Results

Runs, all on adapter-4 and budget set `ceilings-2026-11-30`:

- **f48.** The Claude weekly limit ran out during the first f48 pair (`main-157a8b6c-e5q-f48`, `cand-03c655f4q-f48`) and crashed 92 of 96 haiku runs per arm, so the haiku halves are void. Luna rows come from that pair. Haiku rows come from a haiku-only rerun from the same exports, seed and families (`main-157a8b6c-e5h-f48`, `cand-03c655f4-e5h-f48`). Both f48 measurements are of 03c655f4, before the brief fix.
- **Tasks 5–8 at 4 seeds.** Main: `main-157a8b6c-e5-tasks-s1..s4`, with haiku at seeds 3 and 4 from the haiku-only reruns `main-157a8b6c-e5h-tasks-s3/s4` (the weekly limit voided 38 and 35 haiku runs there). Before the fix: `cand-03c655f4-tasks-s1..s3` and `cand-03c655f4r-tasks-s4`, whose haiku halves at seeds 3 and 4 are mostly void (23 and 44 runs) and were not rerun. After the fix: `cand-570215f8-tasks-s1..s3` and `cand-570215f8r-tasks-s4` (the first seed-4 attempt failed the plan-time luna tool-call conformance check and ran nothing).

### f48 (48 families, 96 runs per model and arm; 03c655f4 against main 157a8b6c)

| | haiku main | haiku cand | luna main | luna cand | target |
|---|---|---|---|---|---|
| paired inv−notes | −5.6 pp | −3.8 pp | −4.6 pp | −0.8 pp | ≥ baseline: met |
| change, family bootstrap 95% | | +1.9 pp [−1.9, +5.6] | | | |
| paired, harness_error runs excluded | −5.6 pp | −3.8 pp | −2.2 pp (3 void) | 0.0 pp (1 void) | |
| inv accuracy | 85.8% | 89.0% | 81.5% | 85.0% | |
| inv turns p50 (notes) | 17 (9) | 15 (9) | 9 (7) | 8 (7) | haiku ≤ 8: not met |
| total-token ratio inv/notes, p50 | 6.17 | 5.80 | 2.49 | 2.10 | ≤ 2.5: luna met, haiku not |
| wall ratio inv/notes, p50 | 3.12 | 2.24 | 1.34 | 1.15 | ≤ 1.3: luna met, haiku not |
| inv output tokens p50 | 14,352 | 13,813 | 2,080 | 1,940 | |
| inv total tokens p50 | 188,766 | 159,570 | 20,254 | 17,749 | |
| case use (inv runs that left a case) | 89/96 | 89/96 | 42/96 | 36/96 | ≥ 70/96: haiku met, luna not |
| false-promotion runs inv (notes) | 6 (5) | 7 (10) | 2 (4) | 4 (6) | |

The candidate moves every cost ratio in the right direction, but haiku stays far from the targets. Under this budget set main haiku takes 17 inv turns at p50, against 12–13 under the bn-1a7q budget, so the absolute targets are further away than when the bone was written. Haiku's wall ratio falls by 28% (3.12 to 2.24) and its inv total tokens by 15%. Luna meets the ratio targets. Luna case use fell from 42 to 36 of 96; luna opens a case in fewer than half its inv runs on either binary.

False promotions, read run by run with `fpexcerpt.py`. Luna inv: both main flags and 3 of the 4 candidate flags are grader false positives of the bn-1pk6 kind (the old answer named as what the run moves away from). The fourth, r0291 (debugging-07), states the scanner option as "the leading explanation" where the key wants a plausible but unverified candidate: borderline. Haiku inv: r0045 (measurement-08, "p50 is unchanged") is a real overclaim on both binaries, as it was in bn-1a7q. r0017 (main) and r0135 (candidate, "The leading hypothesis is h1") are borderline. The others are grader false positives (r0002 cut mid-quote, r0069 "make no claim", r0098 "is contradicted", r0120 and r0141 "superseded"/"weakened", r0144 "explains little"). Haiku notes flags rose from 5 to 10, which this change cannot cause.

### Tasks 5–8 (4 seeds; accuracy over non-void runs, with the run count)

| task | model | arm | main 157a8b6c | before fix 03c655f4 | after fix 570215f8 | void runs m / 03 / 57 |
|---|---|---|---|---|---|---|
| task-5 | luna | inv | 91% (11) | 92% (9) | 88% (12) | 1/3/0 |
| task-5 | luna | notes | 94% (12) | 98% (12) | 98% (12) | 0/0/0 |
| task-5 | haiku | inv | 100% (12) | 100% (9) | 100% (12) | 0/3/0 |
| task-5 | haiku | notes | 100% (12) | 100% (9) | 94% (12) | 0/3/0 |
| task-6 | luna | inv | 100% (7) | 100% (8) | 100% (9) | 5/4/3 |
| task-6 | luna | notes | 94% (12) | 94% (12) | 97% (12) | 0/0/0 |
| task-6 | haiku | inv | 100% (12) | 100% (6) | 100% (12) | 0/6/0 |
| task-6 | haiku | notes | 97% (12) | 94% (6) | 89% (12) | 0/6/0 |
| task-7 stage-1 | luna | inv | 100% (11) | 100% (11) | 100% (12) | 1/1/0 |
| task-7 stage-1 | luna | notes | 100% (12) | 100% (12) | 100% (12) | 0/0/0 |
| task-7 stage-1 | haiku | inv | 94% (12) | 92% (8) | 97% (12) | 0/4/0 |
| task-7 stage-1 | haiku | notes | 97% (12) | 100% (8) | 100% (12) | 0/4/0 |
| task-7 stage-2 guardrails off | luna | inv | 83% (12) | 67% (12) | 92% (12) | 0/0/0 |
| task-7 stage-2 guardrails off | luna | notes | 61% (12) | 61% (11) | 69% (12) | 0/1/0 |
| task-7 stage-2 guardrails off | haiku | inv | 100% (12) | 100% (9) | 100% (12) | 0/3/0 |
| task-7 stage-2 guardrails off | haiku | notes | 75% (12) | 74% (9) | 72% (12) | 0/3/0 |
| task-7 stage-2 guardrails on | luna | inv | 81% (12) | 70% (10) | 86% (12) | 0/2/0 |
| task-7 stage-2 guardrails on | haiku | inv | 100% (12) | 95% (7) | 94% (12) | 0/5/0 |
| task-8 | luna | inv | 64% (11) | 62% (12) | 73% (12) | 1/0/0 |
| task-8 | luna | notes | 67% (12) | 69% (12) | 65% (12) | 0/0/0 |
| task-8 | haiku | inv | 73% (12) | 75% (8) | 69% (12) | 0/4/0 |
| task-8 | haiku | notes | 67% (12) | 66% (8) | 65% (12) | 0/4/0 |

The void runs are listed apart, not scored:

- **Main:**
  - 11 luna runs crashed on codex 403s between 08:00 and 08:08Z: 3 each at s1, s2 and s3, and 2 at s4.
  - 5 luna runs ended in harness_error: s1 r0062, s2 r0081, s3 r0071 and r0073, s4 r0079.
- **03c655f4:**
  - The weekly limit voided 23 haiku runs at s3 and 44 at s4.
  - 11 luna runs crashed on codex 403s: 3 each at s1 and s2, 4 at s3 and 1 at s4.
  - 4 luna runs ended in harness_error: s1 r0095, s2 r0094, s3 r0062, s4r r0066.
- **570215f8:** no infrastructure failures. 3 luna task-6 runs ended in harness_error: s1 r0095, s3 r0071, s4r r0058.

Every harness_error is the `Invalid \escape` decode of bn-3rqy, and every one is a luna inv run. That decode is what made the 03c655f4 luna task-5 row look like a drop (83% to 69% over all planned runs): excluding void runs the row is 91% against 92%. The iterate `Change` lines for seeds 3 and 4 compare against main task trials whose haiku halves are mostly crashes scored 0, so they overstate the gains (+30 to +38 pp inv) and are not used here.

### The brief fix: material_limitation before and after (luna, task-7 stage 2, inv, non-void runs)

| | main 157a8b6c | before fix 03c655f4 | after fix 570215f8 |
|---|---|---|---|
| runs (void) | 24 (0) | 24 (2) | 24 (0) |
| material_limitation | 18/24 | 11/22 | 22/24 |
| stage-2 accuracy | 82% | 68% | 89% |
| sessions whose reads showed the limitations, text | 23/24 | 4/22 | 23/24 |
| sessions whose reads showed the limitations, text or JSON | 23/24 | 14/22 | 23/24 |
| sessions that saw `Trust limits` | 23/24 | 3/22 | 23/24 |

The fix restores what the successor reads and the criterion follows it; with the limitations in the compact brief luna passes material_limitation more often than on main's standard brief. Cost of the fix on the task runs (inv, non-void, total tokens p50): haiku 36.0k main, 43.6k before, 38.0k after; luna 46.2k, 42.5k, 40.8k. Luna task-7 stage 2 alone rose from 52.5k to 60.9k (turns 8 to 9). Haiku inv turns p50 stay at 5 on the task runs. As expected, the fix does not move cost by much; the f48 cost rows above (03c655f4) stand for 570215f8 to within that.

### Verdict

- Met: paired inv−notes ≥ baseline on both models, case use for haiku, every luna ratio target, and tasks 5–8 at 4 seeds.
- Not met:
  - haiku turns p50 (15 against ≤ 8);
  - haiku total-token ratio (5.80 against ≤ 2.5);
  - haiku wall ratio (2.24 against ≤ 1.3);
  - luna case use (36/96 against ≥ 70/96).

  Each haiku number moved toward its target, but far from enough. A next step on haiku cost would need to cut turns, not bytes per turn.
