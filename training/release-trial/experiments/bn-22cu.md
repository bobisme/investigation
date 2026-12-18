# Can Sonnet and Terra reliably repair rejected reports at medium reasoning?

**Final.** Case `case-8up`, closed 2026-12-18. Answer `concl-2gv`, validated by a self-review in the same session (`rev-xlv`).

## Summary

**Terra succeeded on four of six repairs and Sonnet on three.** Neither met the preset criterion for trying it as a primary development evaluator: at least five successes and no new material unsupported claims. Six selected inputs, one masked reviewer and different host interfaces limit generalization (`obs-3oh`, `obs-1y2`, `obs-3ah`).

**Recommendation:** Keep the evaluator defaults. Before testing a larger model again, make completion depend on a current submission receipt or an explicit blocker, and investigate Sonnet’s tool-call formatting. Preserve the evidence checks.

## Findings

### Four failures happened before submission

A success required a new current submission with a supported answer, decisive comparisons and qualifications preserved, and no material unsupported addition or premature closure. Drafts counted. All eight sessions that attempted submission obtained a current report (`obs-3oh`, `obs-1y2`, `obs-1ti`).

| Six fresh sessions each | Current | Supported and intact submissions | Session seconds, summed | Output tokens | Format misses / host attempts |
|---|---:|---:|---:|---:|---:|
| Claude Sonnet 5.5 | 3 (2 Drafts, 1 Final) | 3 | 835.166 | 91,228 | 45 / 116 |
| GPT-6.1 Terra | 5 Drafts | 4 | 248.205 | 7,189 | 0 / 36 |

The counts confirm `hyp-7cf`: at least one model missed the criterion (`assess-2yt`, `obs-1y2`).

The claim that both qualify (`hyp-2h5`) was ruled out for this sample (`assess-1pv`, `obs-3ah`).

Both succeeded on chunk uploads, calendar latency and dock alerts. Sonnet closed the chunk case with a bounded file-level finding, explicit uncertainty about causation and disclosed self-review. Terra also succeeded on the test-runner case (`obs-3ah`, `obs-2le`).

### A passing check did not guarantee the agent submitted

On the test-runner case, Sonnet repaired a draft that had reached 15 problems. The last check passed. Sonnet described the next action and returned without calling a tool. Its last message and the preceding check appear together in `failures.txt` line 12 (`obs-1ne`):
```text
last content Submit the checked Draft report, then create the done marker. last shell report check: pass. case-1y3 at snapshot 4 (head sha256:f69c8ae9d
```

On spreadsheet export, Sonnet returned shell markup as text. The command never ran. On image upload it reached 24,226 reported output tokens against a 24,000-token budget. Both files remained unchanged. Across Sonnet’s six sessions the adapter recorded six to ten format misses per session. Two capped calls recovered. The records do not establish how many failures a different output format would prevent (`obs-1ne`, `obs-1y2`, `obs-2le`).

Terra repaired the image-upload reasoning, favoring a real delay on the tested network while limiting wider claims. Its check still required a Draft reason or review and two correctly marked rival IDs. Terra sent two shell calls in one turn: the first conditioned submission on a passing check; the second marked completion unconditionally. The first check failed, so submission never ran. The completion marker still ended the session (`obs-1ne`, `obs-2le`).

### The fifth failure was a judgment about evidence

Terra’s submitted spreadsheet Draft retained the comparison but discounted it using the duration of a different control. Fixing the paging loop eliminated losses on the affected sheets; disabling the timer left all 73 losses. The under-12-second runs belonged to a separate test. Terra carried that conflation forward from the input. The masked review judged the answer insufficiently supported even though it named paging as the conditional lead. Accepting that lead would raise Terra to five of six and change the recommendation (`obs-2le`, `obs-3ah`).

Across all 12 final submissions or remaining files, the reviewer found no material evidence loss or new material unsupported claim. That includes two unchanged files. The separate automatic grader passed three answers, four citation checks and one rival check; no report passed the full automatic grade (`obs-1y2`, `obs-1ne`).

## Comparison with earlier medium runs

The same inputs and CLI build permit a descriptive comparison with [bn-1ksm](bn-1ksm.md). Both earlier Luna refusals remain excluded from the overlap. Terra’s four shared cases took 162.387 seconds versus Luna’s 383.575, with three successes each. Terra gained the test-runner case and lost image upload. Sonnet gained chunk uploads and dock alerts over Haiku but lost the test-runner case, moving from two to three successes in six (`obs-1r6`).

The earlier per-call caps were 20 seconds for Haiku and 60 for Luna. Both new configurations had 90 seconds. No valid shell reply exceeded the corresponding earlier cap, though longer failed attempts could still consume time and tokens. This comparison cannot isolate model capability from timing and tool handling (`obs-1ti`, `obs-3oh`).

## Limits and verification

We used the six spent development drafts from bn-2z6n, CLI `bd0acd62`, medium effort, 300 seconds, 40 tools, 95,000 budgeted input and 24,000 output tokens per session. No sessions were excluded or rerun. Sonnet used 70 model turns and 66 shell calls; Terra used 36 turns and 40 calls. Budgeted input was 160,193 and 56,701 tokens respectively (`obs-3oh`, `obs-1y2`).

The first synthetic preflight had two misses. Sonnet omitted a shell call once. Terra twice followed the system instruction to list directories despite the synthetic request to submit only. With approval, we removed the conflicting listing directive from that synthetic conversation only. All 13 checks then passed. The actual repair prompts were unchanged (`obs-282`).

The single reviewer knew the cases and could recognize writing styles. No independent second rater. The 12 judgments were locked before opening assignments and automatic grades, SHA256 `b6de058ce66e795f10553cd1ab70af1eb75e2d4efa63958f4b5acd62f0764a08` (`obs-1y2`). From the repository root, `python3 -IB ~/.cache/investigation-iterate/trials/bn-22cu-strong/audit.py` verifies frozen records, submission text, effort and primary outcomes offline (`obs-1ti`).

## What would change this

A different judgment on the submitted spreadsheet report could change the Terra recommendation. Independent review of that case and replication on fresh inputs would help distinguish a reliable improvement from variation across a few repairs (`concl-2gv`).
