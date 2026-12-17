# How a citation repair lost a rollback and two comparisons

**Final.** Case `case-2s0`, closed 2026-12-17. Answer `concl-155`, validated by a self-review in the same session (`rev-354`). Local archive: `bn-1brl-repair-guidance`.

## Summary

In three of the ten flagged repairs from [the paired trial](bn-2888.md), agents removed evidence after the checker failed to point them to an existing observation. **All three passages could stay in the report.** Correcting the citations and, in one report, copying the exact source wording resolved the relevant refusals on both the trial binary and the patch. These were manual edits on copies (`obs-1zl`, `obs-1h3`, `obs-11h`).

**What to do:** Fix the reference where it failed. Check the full source name, read the cited lines and use the observation that covers them if it supports the claim. Keep the comparison, its denominator and its limits beside the finding.

## Findings

### 1. The checker could point to the right passage

The traces confirm `hyp-1am`: agents sometimes lost evidence after a refusal made the right passage hard to find. An observation is a case record that can link a claim to exact source lines. The checker sometimes suggested recording those lines again or inspecting the observation that covered the wrong lines (`assess-1py`, `assess-3pb`).

| Run and snapshot | What happened in the revised CLI | Local repair | Problems before → after |
|---|---|---|---:|
| r0019, 5 | The short name `update.txt` failed. The agent replaced four quotes with summaries and IDs. Readers learned that the planned test never ran but lost the fact that the team had already rolled back the change. | Use the full name `Corvel follow-up note / update.txt` and the existing observation. Keep the quotes. (`obs-284`, `obs-1zl`) | 4 → 0 |
| r0023, 19 | The cited observation covered line 4. The checker suggested inspecting it again. The agent dropped the line 3 comparison between 73 affected sheets and 2,000 unaffected exports. | Change only the observation ID for line 3. A loose text block, a different missing quote and a rival without a stated status still need work. (`obs-1hm`, `obs-1h3`) | 4 → 3 |
| r0026, 8 | The agent cited the observation for line 2 instead of line 3 and paraphrased source text inside quote blocks. It then removed both blocks, losing the unaffected comparison and the exact timer-off count. | Use the observation covering line 3 and restore the exact text of lines 3 and 4. (`obs-3da`, `obs-11h`) | 2 → 0 |

What a reader saw in the matched original report for r0019:

`r0019.txt` line 11 (`obs-284`):
```text
before result | A restart-excluded re-measurement with tiered compaction was scheduled but never ran; the cluster was rolled back to leveled compaction the next morning.
```

What survived in the revised report:

`r0019.txt` line 19 (`obs-284`):
```text
after result | No restart-excluded tiered re-measurement was run: `obs-3eb`.
```

The patch suggests the full recorded name when a short path uniquely identifies a titled source. It points to a covering observation and a command to read the lines. If names are ambiguous it asks the agent to check the source list. A short name still fails validation. Missing-quote and detached-block guidance now directs agents to keep the comparison and limits rather than substitute an ID alone.

### 2. The other seven losses show the limits of citation guidance

The traces also confirm `hyp-f6q`: information changed in broader rewrites, sometimes before a relevant refusal. An ID alone does not tell us when the loss occurred (`assess-105`, `assess-2gj`).

- **r0020 and r0025:** One agent recorded the rollback but shortened the report before switching to an ID. Its matched original kept the rollback in prose with an ID. Another recorded the unaffected count but omitted it in the rewrite before the checker flagged detached quotes (`obs-1qd`, `obs-3qs`).
- **r0006, r0007 and r0011:** A rewrite dropped a matched filter setting from a different passage. Another introduced a worker count before the citation refusals. A third omitted the qualification that the renamed software's build identity was unverified (`obs-354`, `obs-39r`, `obs-35y`).
- **r0008 and r0010:** The checker caught a paraphrase presented as an exact quote. In the other report, the prose denied checking any earlier artifact despite citing a comparison with an earlier tag (`obs-nn9`, `obs-3lt`).

## Method and limits

I compared the ten flagged outputs from `a8c5c04f` with their inputs, the order of shell commands and replies, and the matched `079fbc9e` reports. Eight matched originals were intact; r0011 and r0025 had losses on both builds (`obs-2gp`). I reconstructed the three refusals above from logged edits and checked temporary copies at the recorded snapshots with the original Draft reasons.

I also compared `a8c5c04f` with the patch on the input and resulting report text at each of the 27 revised sessions' end states. All 54 plain checks agreed on verdict, problem location and type. These checks omit Draft reasons and do not measure submission success. Both frozen manifests verified before and after the replay (`obs-51j`).

Selected on loss; no estimate of frequency or causation. Same analyst and frozen transcripts. No fresh agents or human readers tested the patch.

## What would change this

Test whether fresh agents follow the suggested repair and whether a reader can still recover the decisive comparison and its limits. Revisit the guidance if equivalent passages fail to resolve or agents still drop the comparison after following it.
