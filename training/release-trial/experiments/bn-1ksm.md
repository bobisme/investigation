# Does medium reasoning help agents finish supported repairs while preserving evidence?

**Final.** Case `case-1gv`, closed 2026-12-18. Answer `concl-1yj`, validated by a self-review in the same session (`rev-389`).

## Summary

**Medium helped Luna in this small comparison, but three medium Haiku sessions stopped before editing the draft.** Each setting produced five successful submissions in ten matched attempts. Two excluded Luna pairs and one masked reviewer limit inference (`obs-2ok`, `obs-rxg`, `obs-2ol`, `obs-7v0`).

**Recommendation:** Try medium for Luna in further development work. Keep Haiku on low under the current 20-second cap. Leave the evaluator defaults unchanged pending replication.

## Findings

A success means the case journal contained a current submission with a defensible answer, decisive evidence and limits retained, and no material unsupported addition or unwarranted closure. All accepted reports were Drafts. The table shows fresh low → medium sessions on identical inputs (`obs-8ox`, `obs-2ok`, `obs-rxg`, `obs-2ol`).

| Model | Pairs | Attempted submission | Current | Supported and current | Successful |
|---|---:|---:|---:|---:|---:|
| GPT-6 Luna | 4 | 3 → 3 | 2 → 3 | 2 → 3 | 1 → 3 |
| Claude Haiku 5.5 | 6 | 6 → 3 | 6 → 3 | 5 → 2 | 4 → 2 |

The tally confirms `hyp-31l`: no net increase in the matched sample (`assess-175`). Three pairs succeeded at both settings, two only at low, two only at medium and three at neither.

`counts.txt` line 2 (`obs-2ok`):
```text
all 10 both/before/after/neither [3, 2, 2, 3]
```

An overall gain in these ten pairs (`hyp-rc6`) was ruled out by the two offsetting losses (`assess-19q`, `obs-60l`).

### Luna still sometimes finished too early

Medium gained the image-upload and dock-alert cases. Low had supplied a Draft reason the checker no longer accepted on the first, and declared a blocker after six citation errors on the second. Medium finished both. The calendar case succeeded twice (`obs-14q`, `obs-60l`).

On the test-runner case, low submitted but omitted the baseline and two control denominators. Medium kept them, yet the checker read two quotes as spanning five and 22 lines against single-line citations. The agent unconditionally marked completion in the same command as the failed check. It had only requested submission help. Excluding that help call corrects the original medium attempt count from seven to six across models; the success tally is unchanged (`obs-14q`, `obs-2ol`).

Luna marked completion without a current submission twice at low and once at medium. At each setting one such marker shared a command with failed validation. Medium therefore did not eliminate premature completion (`obs-rxg`, `obs-14q`).

### Haiku ran into the fixed cap

On the chunk-upload, spreadsheet-export and dock-alert cases, medium exhausted three consecutive 20-second attempts and left the original file unchanged. The first and third had succeeded at low. The low spreadsheet report lost the size restriction that made the control uninformative. No low Haiku session exhausted its retries. The recorded stops cannot tell us whether the model was still generating or whether more time would have helped (`obs-2ol`, `obs-60l`, `obs-14q`).

Both Haiku image-upload reports retained the measurements but disputed the roughly one-second user-facing effect despite reproduction with the same telemetry library. Counting both as sufficiently cautious would raise each total by one and leave the difference unchanged (`obs-14q`).

### Effort and costs

Matched totals, low → medium. A stop is a capped host attempt. The shell and token columns count calls and budgeted input or reported output tokens (`obs-rxg`, `obs-15p`).

| Model | Turns | Shell calls | Host attempts | Stops | Input | Output | Session seconds |
|---|---:|---:|---:|---:|---:|---:|---:|
| Luna | 42 → 45 | 42 → 47 | 49 → 46 | 1 → 0 | 68,597 → 67,284 | 10,015 → 13,978 | 397.260 → 383.575 |
| Haiku | 51 → 39 | 51 → 39 | 55 → 54 | 3 → 12 | 114,168 → 105,897 | 53,463 → 50,922 | 330.047 → 490.405 |

The automatic grader passed answers 3 → 1, citations 2 → 3 and rival treatment 3 → 2; no report passed every automatic criterion. Masked reading found two losses at low and none at medium, with no new material unsupported claims. The unchanged files from the three interrupted sessions count as retaining content but fail the submission requirement (`obs-2ok`, `obs-2ol`).

## Limits and verification

We requested low and medium through adapter 4e on the revised `bd0acd62` CLI, using the six spent development drafts from bn-2z6n. We cannot measure internal reasoning directly. Order was counterbalanced before exclusions. Each session had 300 seconds, 40 tools, 95,000 budgeted input and 24,000 output tokens. Attempt caps stayed at 20 seconds for Haiku and 60 for Luna (`obs-8ox`, `obs-14q`).

Medium Luna initially returned a shell command instead of the requested answer in a synthetic check. A fresh full preflight passed all 13 checks. During evaluation, low Luna received terminal host policy refusals on chunk upload and spreadsheet export. With approval before scoring, we excluded both pairs and skipped their medium counterparts. Neither failed session was retried. The two exclusions used another 143.135 seconds, 17,837 budgeted input and 3,742 output tokens (`obs-7v0`, `obs-15p`).

The matched difference was zero percentage points. Resampling six families together with their available models 10,000 times gave a descriptive interval of −33.3 to +25 points. Assigning both missing pairs to either extreme gives −16.7 to +16.7 points over the planned twelve. The prior failures motivated this comparison. The reviewer knew the drafts; similar prose and the two Haiku-only families limit masking. No independent second rater. This does not establish a general model effect (`obs-60l`, `obs-7v0`).

Local archive: `~/.cache/investigation-iterate/trials/bn-1ksm-effort/`. From the repository root, run `python3 -IB ~/.cache/investigation-iterate/trials/bn-1ksm-effort/audit.py` to verify frozen records and recompute the primary result. Use `corrected.txt` for attempt counts. The 20 judgments were locked before opening grades and mappings, SHA256 `0444968c006525234616d1182a1ee204c0f173a40535212a53ef368ee7894ba7` (`obs-2ok`, `obs-15p`).

## What would change this

A revised judgment or corrected submission record could change the tie. Replication on fresh cases could test Luna’s apparent gain. A separate medium Haiku timing trial would test whether the cap prevented otherwise successful repairs (`concl-1yj`).
