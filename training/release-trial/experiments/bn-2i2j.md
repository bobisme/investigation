# Did ten more seconds help Haiku repair reports?

**Final.** Case `case-3fe`, closed 2026-12-17. Answer `concl-nfb`, validated by a self-review in the same session (`rev-32z`). Local archive: `bn-2i2j-timers`.

## Summary

**Keep the 20-second limit for the next CLI comparison.** At each setting, 7 of 10 agents submitted a current report that supported its answer and preserved the decisive evidence. All four replies that arrived after 20 seconds failed the adapter's format check. Total session time rose 2.22% with the longer limit (`obs-353`, `obs-1wg`).

Ten pairs give a wide interval: the estimated difference was zero percentage points, with a descriptive 95% interval from −30 to +30 points. The pilot supports retaining the current setting. It cannot establish that the timers perform equally in general (`assess-2tf`).

## Findings

### 1. One gain and one loss

Six drafts met the primary criterion under both timers. One succeeded only at 20 seconds, one only at 30, and two under neither. In both split pairs the first session won, once at each setting (`obs-2zb`). Each agent worked on its own copy.

| Outcome, out of ten per setting | 20 s | 30 s |
|---|---:|---:|
| Submitted a changed report still current at session end | 10 | 9 |
| Also gave a supported answer | 8 | 8 |
| Also kept the evidence and limits without adding a material unsupported claim | 7 | 7 |

`counts.txt` lines 4–6 (`obs-353`):
```text
Paired metric: 20s, 30s; both/20 only/30 only/neither
primary: 7, 7; 6/1/1/2
supported_current: 8, 8; 7/1/1/1
```

**The gain, r0001.** Both reports gave the smaller 1.6–2.2 ms latency difference. The 20-second report kept the original 4.7 ms headline and omitted how the follow-up excluded the restart. The 30-second report let a reader check which measurements were comparable (`obs-232`):

`details.txt` line 20 (`obs-232`):
```text
r0001 30 s | Re-measured with tiered compaction on the change day 10:00-14:00 and on the two following days, same mix and rate, restart period excluded: read p99 5.0, 4.8 and 5.2 ms (about 1.2 million reads each).
```

**The loss, r0008.** Both reports identified a paging error. The 30-second report called a test of sheets under 400 rows evidence against the timer explanation. No sheet reached the second 500-row page, so the test could not distinguish the two explanations. The 20-second report kept that distinction (`obs-6pq`, `assess-1i9`).

**The missing submission, r0003.** The 30-second agent retained the link between a metric's old and new names but stopped after a refusal. Its two `--draft-reason` arguments named steps that no longer applied. On a copy, removing just those arguments made the same Draft pass at the same case snapshot. I left it unsubmitted. The 20-second agent submitted but lost the fact that the rename left instrumentation unchanged (`obs-3lp`, `obs-2n8`).

### 2. Every late reply needed a new generation

The [stress test](bn-3ng7.md) showed that long, usable commands can arrive after 20 seconds. On these ordinary tasks the slowest valid reply took 18.91 seconds. Four later replies took 21.05–25.79 seconds and used 17,759 output tokens. Each failed the required message format. The retries returned in 3.92–8.99 seconds. Two misses occurred on r0001, the only gain (`obs-3r4`, `obs-1wg`).

| Total across ten sessions, including retries | 20 s | 30 s |
|---|---:|---:|
| Host attempts | 98 | 98 |
| Stopped attempts / turns that recovered from stops | 5 / 4 | 3 / 3 |
| Seconds spent in stopped attempts | 100.11 | 90.09 |
| Format misses / retries for format | 5 / 5 | 6 / 6 |
| Valid messages / messages with shell commands within 12,000 characters | 88 / 88 | 89 / 88 |
| Agent turns / shell calls | 88 / 88 | 89 / 88 |
| Session seconds | 606.113 | 619.581 |
| Reported input tokens, uncached / cached | 246,427 / 1,045,139 | 238,456 / 1,049,958 |
| Reported output tokens | 99,367 | 100,574 |
| Host list price for metered attempts | $0.109405 | $0.108457 |

All sessions completed. No terminal failures, exhausted budgets, voids, closures or Finals. All 19 submissions were current Drafts (`obs-1uv`, `obs-2lo`). The median paired session was 5.65 seconds faster at 30 seconds even though total time rose (`obs-3r4`). Stopped attempts have no progress or token counts. We cannot tell what those attempts would have returned.

### 3. Fewer stops did not yield more qualifying submissions

The 30-second setting had fewer stops. Across all texts, including the unsubmitted file, nine preserved evidence versus seven at 20 seconds. Two 20-second texts lost context; one text at each setting added an unsupported claim (`assess-xlq`, `obs-1ke`). Preserving evidence alone can leave an existing error untouched. Both compression reports discounted an approximate 18:1 ratio despite a reported median of 17.7:1 on the relevant logs (`obs-2n8`).

The automatic grader passed 6 versus 7 answers, 9 versus 9 citation checks and 3 versus 3 rival checks. Neither arm passed all automatic criteria (`obs-1ke`). I kept those grades separate from the masked judgments.

The pilot rules support retaining 20 seconds (`hyp-jqg`).

The proposed 30-second benefit (`hyp-3gg`) is ruled out **for this pilot**. It met the time and failure limits but missed both required benefits: a net primary gain and a usable late shell reply on a gained pair (`obs-2pp`, `assess-axy`).

## Method and limits

I reconstructed ten rejected reports from completed [development sessions](bn-3bty.md), one per family, at their logged case snapshots. Selection required a literal report and a refusal in the same shell exchange. All ten failed a fresh plain check. None of the cases appeared in the [prior repair trial](bn-2888.md). One earlier check supplied Draft reasons and had eight problems; its plain check had four (`obs-1dc`, `obs-3qx`).

Fresh Haiku 5.5 sessions ran serially in adjacent pairs, with 30 seconds first in five. Both used the same `bd0acd62` binary, prompt, ordinary JSON output and low effort. The local variant changed only the Claude attempt limit and its description. Each session allowed two timeout retries per turn, 300 seconds, 40 tool calls, 95,000 budgeted input tokens and 24,000 output tokens. Both adapters passed eight checks (`obs-375`, `obs-6t9`).

One reviewer judged both versions with timer labels hidden. Text could give clues. I locked all 20 judgments before opening assignments or automatic scores, then checked the submission text, timer logs and counts against frozen records (`obs-24r`). The interval resamples the ten family pairs 10,000 times with seed 20261217. No human comprehension test was performed.

## What would change this

Reconsider 30 seconds if a larger matched study gains supported, intact submissions, shows a usable late reply on a gained pair and adds at most 10% total time without extra terminal failures or budget hits. Keep the timer fixed when testing [citation guidance](bn-1brl.md).

## Reproduction

From the `bd0acd62` checkout, run `/usr/bin/python3 -IB ~/.cache/investigation-iterate/trials/bn-2i2j-timers/finalize.py` with the original development archives present. This checks the locked judgments and recomputes the tables offline.

- Registration SHA-256: `b65aceaef91d5f5c63f8d045a728e35672b0ca8ef47a5f552d021c7ad2a66bb2`
- Judgment SHA-256: `9716eb9d4513a5fddc3fc8bf282a0975bc7598e0bc4ec3aea3d9966571cda4d6`
