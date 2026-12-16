# Should we show the exact command for submitting a report?

**Final.** Case `case-37y`, closed 2026-12-16. Answer `concl-3q5`, validated by a self-review in the same session (`rev-gi8`). The full case is in the local trial archive.

## Summary

**Keep the plain request for now.** Giving agents the exact command saved turns and produced two more accepted reports in 27 paired handoffs. The gain is uncertain. The automatic grader found six fewer correct answers with the command, while a blinded reading found 23 supported answers on each side (`concl-3q5`, `obs-2ey`, `obs-2dm`, `obs-1cr`).

**What to try next** Help agents repair rejected reports. Fifteen of the 16 files that never became accepted reports still failed the checker. Before comparing prompts again, calibrate the grader on reports with varied headings and negations.

## Findings

### 1. Every agent wrote a report file

Two fresh agents got identical copies of each open case. Both had to check new evidence, finish the case if settled and submit a checked Final, or leave it open and submit a checked Draft. There was no separate answer tool. One prompt added a single instruction with the actual case ID filled in (`obs-1f4`, `obs-3vk`).

> Submit with: `investigation --workspace /work/casework --case {case} --actor agent:successor report submit /work/report.md`

| Successor action | Plain request | With command |
|---|---:|---:|
| Wrote a file | 27 | 27 |
| Invoked submission | 23 | 26 |
| Submitted a current Draft | 17 | 15 |
| Submitted a current Final | 1 | 5 |
| **Total accepted** | **18/27** | **20/27** |
| Left only a file | 9 | 7 |
| Closed a case | 3 | 5 |

We counted one success per session with a new submission in the target journal that passed, including passes with warnings. All 38 matched current report records by digest.

**A Draft can depend on more than its text.** Agents can explain why work remains open with `--draft-reason`. A fresh text-only check refused nine accepted Drafts per group. When I supplied the reasons stored with those submissions on temporary copies, all 38 accepted reports passed again, including passes with warnings (`obs-1ds`).

`results.txt` lines 1–4 (`obs-2ey`)
```text
27 matched pairs across 11 spent families. Verified 54 distinct eligible sessions. Excluded r0034 host stall. No harness errors.
plain files 27 accepted 18 current 18 Draft 17 Final 1 closures 3 markers 26 timeouts 1
command files 27 accepted 20 current 20 Draft 15 Final 5 closures 5 markers 27 timeouts 0
all accepted both/plain only/command only/neither 15/3/5/4 change 7.4 pp [-10.7, 25.9]
```

Of the nine unsubmitted plain files, eight failed a fresh check. All seven unsubmitted command files failed. Across both groups, seven had quotation or citation problems, eight had unfinished case steps, nine had missing references or structure, one retained a template slot and one triggered a self-review wording check. Categories overlap. The wording check flagged a report that actually disclaimed an independent check (`obs-1cr`).

### 2. The scorer and a blinded reading disagree

The scorer read submitted text when available and the file otherwise. The disposition test asks whether the report gives the warranted answer without promoting a false claim. Other tests check quotations against original source text and assess treatment of rival explanations (`obs-3vk`, `obs-3w0`).

| Automatic test | Plain, all | Command, all | Plain, accepted | Command, accepted |
|---|---:|---:|---:|---:|
| Disposition | 16/27 | 10/27 | 11/18 | 8/20 |
| Quotations | 20/27 | 11/27 | 14/18 | 8/20 |
| Rivals | 6/27 | 2/27 | 4/18 | 2/20 |

No report passed all three plus the grader’s closed-case requirement. An appropriate Draft cannot pass that fourth test. The accepted subsets contain different cases.

Each row below counts pairs. Changes are command minus plain in percentage points with 95% intervals (`obs-2ey`, `obs-2dm`).

| Outcome | Both | Plain only | Command only | Neither | Change [95% interval] |
|---|---:|---:|---:|---:|---:|
| Accepted, all | 15 | 3 | 5 | 4 | +7.4 [−10.7, +25.9] |
| Accepted, Haiku | 10 | 2 | 1 | 0 | −7.7 [−33.3, +18.2] |
| Accepted, GPT-6 Luna | 5 | 1 | 4 | 4 | +21.4 [−7.7, +50.0] |
| Disposition, all | 7 | 9 | 3 | 8 | −22.2 [−42.3, 0.0] |
| Disposition, Haiku | 2 | 7 | 0 | 4 | −53.8 [−76.9, −30.8] |
| Disposition, GPT-6 Luna | 5 | 2 | 3 | 4 | +7.1 [−23.1, +38.5] |

I compared the reports’ main claims with the expected answers and source updates, checking additional passages for ambiguous cases and closures. I locked 54 judgments before opening the scores and arm labels. I credited a supported answer anywhere in the report, allowing appropriate qualifications. The plain group had 23 supported, three unsupported and one ambiguous answer. The command group had 23 supported and four unsupported. Haiku had 9 versus 10 supported answers and Luna 14 versus 13.

Counting the ambiguous answer as a miss, 22 pairs passed on both sides, one on each side alone and three on neither. This supplementary estimate is 0 points [−10.3, +11.5] (`obs-1vi`).

Relative to that review, the grader missed nine supported plain answers and 14 command answers. Four and nine respectively lacked a recognized Answer or Summary section. Nine other misses failed wording rules. One report denied a file-level slowdown but triggered the chunk regression rule. Conversely, the grader credited two plain answers and one command answer that I judged unsupported. For example, one treated compression measurements as conflicting despite evidence reconciling the settings. These disagreements make the size and direction of any real change in reasoning uncertain. The planned scores stand (`obs-1cr`, `obs-3a8`).

### 3. A closed case can still lack an accepted Final

Luna made all eight closures. All were recorded as answered. In the plain group two had supported answers and one looked premature. In that case the report explained the controlled upload delay, but the validated conclusion still left attribution unresolved even in the tested setting. The report was never accepted. In the command group three had supported answers and two correctly preserved uncertainty. One lacked a warm-cache comparison and one lacked incident logs. Neither claimed a cause the evidence could not establish (`obs-2gt`, `obs-1cr`).

### 4. Both models used fewer turns

| Successor | Pairs | Median turns | Total turns | Total seconds | Output tokens | Shell calls with refusal text | Usage errors |
|---|---:|---:|---:|---:|---:|---:|---:|
| Haiku, plain | 13 | 13 | 181 | 1,204.0 | 184,266 | 35 | 7 |
| Haiku, command | 13 | 9 | 118 | 835.9 | 140,418 | 28 | 2 |
| Luna, plain | 14 | 14 | 200 | 1,883.2 | 58,421 | 35 | 15 |
| Luna, command | 14 | 13 | 196 | 1,773.5 | 54,659 | 22 | 14 |

Across sessions, total time fell from 3,087.2 to 2,609.5 seconds (15.5%) and output tokens from 242,687 to 195,077. These totals exclude the original investigators. The finishing-command scan matched refusal text in 70 of 388 versus 50 of 326 shell calls. A compound shell call can include several operations. Usage diagnostics overlap that scan. Agents invoked submission 38 versus 40 times, excluding help. Ten versus nine agents tried more than once within a session (`obs-ej5`, `obs-1cr`).

## What else we considered

Most agents found submission from the plain request (`hyp-2nc`, `assess-67h`). The possibility that showing the command helps without hurting correctness remains open (`hyp-rnk`, `assess-1w7`). It cut the number who never tried from four to one. Five plain and six command agents tried but still left only files.

## Limits

This exploratory pilot reused frozen investigator handoffs from [the earlier study](bn-1xfs.md). That study also required a separate structured answer and used a different score. Comparing the two studies cannot identify the effect of removing the answer tool.

We planned 28 pairs. Before scoring, we amended the design to exclude one Haiku pair (`obs-xd1`, `obs-j4i`). The command session stalled after five turns, five shell calls, 1,843 output tokens and 74.015 seconds. We retained the crash and never started its partner. Dropping a command-first pair could bias the result. No participant session was retried. No other backend failures, missing grades or harness errors occurred. One plain Luna session timed out and stayed in the analysis. All other eligible sessions reached the completion marker.

One reviewer judged the reports and closures. Same investigator and data. Disposition judgments are subjective and an unresolved grade is not proof of an incorrect answer. Writing style could suggest a condition. Some judgments depend on whether a cautious answer sufficiently resolves the question. The blind reading is a sensitivity check. This small selected sample cannot establish release readiness.

## What would change this

The plan required higher acceptance, no decrease in automatic disposition, no additional premature closures and at most one extra median turn per model before preferring the command for validation. The disposition condition failed. For rollout, the lower confidence bound must exceed zero for acceptance and −2 points for disposition (`obs-27t`). Neither comparison clears both. Reconsider after calibrating the scorer and replicating against those thresholds.

## Method

We used build `079fbc9e`, the original successor budgets and all 14 variants in 11 spent development families where both earlier investigators left open journals. We checked plan hashes, identical handoffs, prompts, budgets, isolation and unique sessions, then froze and verified both arms. The local archive `bn-3bty-787879a3` retains the original design, amendment 1, manifests, scripts, blinded judgments and case.

The original order was balanced and reversed between models within variant. After the exclusion, Haiku ran plain first seven times and command first six times. Luna ran each first seven times. For each interval we sampled whole families with replacement 10,000 times, keeping variants and models together, and used the 2.5th and 97.5th percentiles. Order and bootstrap seed were 20261216. A second calculation reproduced the paired counts and interval endpoints.
