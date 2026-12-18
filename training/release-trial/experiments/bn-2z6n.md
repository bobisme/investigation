# Did clearer citation suggestions help agents keep the evidence?

**Final.** Case `case-1rs`, closed 2026-12-18. Answer `concl-22e`, validated by a self-review in the same session (`rev-7d8`).

## Summary

**Both builds produced 8 successful reports in 12 attempts.** A success required a current submission, a defensible answer, the decisive comparisons and limits, and no material unsupported addition. Haiku gained three successes and GPT-6 Luna lost three. Six selected families are too few to predict either model’s behavior on new cases (`obs-1mj`, `obs-3uz`, `obs-1pe`).

**What to do:** Keep validation strict. Treat the revised suggestions as help finding evidence. This trial gives no basis to claim they improve overall report quality. Next, measure whether a reader can trace each decisive claim to its source. The release-time human check remains outstanding.

## Findings

### 1. The same total hides eight changes of outcome

Each model repaired the same six rejected reports once per build. All accepted submissions were Drafts that remained current in the case journal. The middle column counts those whose conclusions the evidence supported. The last column additionally requires preservation of the evidence and its limits (`obs-1mj`, `obs-3uz`).

| Model (six pairs each) | Current, old → new | Supported and current | Successful |
|---|---:|---:|---:|
| Haiku | 5 → 6 | 3 → 6 | 3 → 6 |
| GPT-6 Luna | 6 → 3 | 6 → 3 | 5 → 2 |
| Total | 11 → 9 | 9 → 9 | 8 → 8 |

Four pairs succeeded on both builds. Four gains offset four losses, confirming `hyp-20d` (`assess-24l`).

A net gain in this sample (`hyp-1a7`) was ruled out (`assess-8ck`).

`counts.txt` line 2 (`obs-1mj`):
```text
all 12 both/before/after/neither [4, 4, 4, 0]
```

### 2. More agents followed individual suggestions

All 24 agents ran the check first. Across 30 affected passages per build, 18 suggestions named existing observations. The suggested ID appeared in the resulting text for 15 → 17 passages (14 → 15 newly present); agents ran the exact suggested source read for 2 → 6. For the other 12, agents recorded covering observations for 6 → 9 and cited them for 5 → 9. Full passage text appeared for 14 targets at entry and 15 → 21 at exit. These counts include unsubmitted files. One ID can cover several passages, and a text match alone cannot establish why an agent made an edit (`obs-1mj`, `obs-3uz`).

The automatic grader separately passed answers 2 → 3 times, citations 0 → 2 and rival treatment 3 → 3. No report passed the full automatic grade. Those checks and the masked reading measure different things (`obs-1mj`).

### 3. Three revised Luna drafts never reached submission

The chunk-upload and spreadsheet-export drafts still had four and twenty problems respectively, including quotations the checker could not verify. The image-upload draft ended with one rival ID missing its backticks. The sole unsubmitted baseline, Haiku’s chunk report, ended with an unquoted source reference (`obs-1xk`, `obs-1pe`).

Across submitted reports and remaining files, masked review found one evidence loss before and two after. The old test-runner report omitted the 300-run denominator for a control. The revised calendar report kept the dashboard comparison but omitted the 9.8 million and 9.65 million request counts. The unsubmitted revised chunk report dropped the warning about untraced source origins and described a chunk-request rival as a file-level slowdown. That was the sole material unsupported addition (`obs-1xk`, `obs-1mj`).

Two baseline Haiku answers retained evidence but received negative judgments: one discounted the paging intervention, the other disputed the approximate user-facing delay despite the same-library comparison. These are close calls. Accepting both as sufficiently cautious would make the result 10 → 8. The registered tally retains the locked judgments (`obs-1xk`, `obs-1pe`).

### 4. Effort varied by host

Totals include the baseline Luna session that timed out after submitting. All five host stops recovered. The installed adapter also retried two flagged Luna requests per build within sessions. No session crashed, was excluded or rerun. Elapsed time cannot identify the cause of a stop (`obs-1mj`, `obs-3uz`, `obs-1pe`, `obs-1xk`).

| Six sessions per cell, old → new | Model turns | Shell calls | Host attempts | Format misses / stops | Budgeted input | Output tokens | Session seconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| Haiku | 50 → 49 | 50 → 49 | 53 → 53 | 1 / 2 → 3 / 1 | 123571 → 110286 | 54686 → 59653 | 315.374 → 309.525 |
| Luna | 56 → 58 | 57 → 59 | 60 → 62 | 0 / 2 → 2 / 0 | 92997 → 81950 | 22264 → 18139 | 777.511 → 579.789 |

## Limits and verification

One masked reviewer, six selected families and opposite host movements limit generalization. The net change was zero percentage points; resampling six families together with both hosts 10,000 times gave a descriptive interval of −25 to +25 points (`obs-1pe`, `obs-5py`). Similar prose could reveal related repairs. Review limitation: No independent second rater.

The six spent development drafts came from the command arm of bn-3bty, selected before the timer pilot was opened. Four cases overlap that pilot with different reports. Both builds rejected the same 28 issues; 15 suggestions changed. We compared `a8c5c04f` and `bd0acd62` in counterbalanced order with identical prompts, adapter 4e, 20/60-second host caps and 300 seconds, 40 tools, 95,000 budgeted input and 24,000 output tokens per session (`obs-5py`, `obs-1xk`).

Local archive: `~/.cache/investigation-iterate/trials/bn-2z6n-guidance/`. From the repository root, run `python3 -IB ~/.cache/investigation-iterate/trials/bn-2z6n-guidance/audit.py` to verify frozen records and recompute primary counts without hosted calls. Registration SHA256 `f70d0a600f3398431a5274663a859d874b45f95a2bfcf84ba325cb7c40c96b0f`; masked judgment SHA256 `6fdc2c6797d0fe5c5543baaa3043b93cae3e712af95edfd8612bb8314c47c408` (`obs-1xk`, `obs-1mj`).

## What would change this

An independent audit correcting a decisive judgment or submission record could change the observed tie. A larger comparison on fresh families could test whether the opposite model results persist (`concl-22e`).
