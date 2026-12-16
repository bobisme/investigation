# Did asking the next agent to finish the case lead to more closures?

**Final.** Case `case-6bc`, closed 2026-12-16. Answer `concl-38e`, validated by a self-review in the same session (`rev-ki1`). The local archive contains the full case.

## Summary

**More successors opened the brief. None closed a case or submitted a report.** Across 96 matched handoffs, the extra instruction raised total successor time by 11.4%. Median turns stayed the same on both models. The accuracy estimate still allows a loss larger than the prespecified two-point margin (`concl-38e`, `obs-19e`, `obs-123`, `obs-1a3`).

**Recommendation** Keep the initial handoff short. When a reader needs a report, give the successor the exact Investigation command and make a checked report the requested deliverable. Test that change before making it the default. This study tested a plain-language request alongside a separate answer task.

## Findings

### 1. The instruction changed what agents read

Each investigator left one set of files. Two fresh agents got identical copies. Both had to return a four-field answer to the evaluator. One also received this instruction (`obs-3fl`, `obs-1vc`).

> Continue the case from its current brief and check the update against the evidence. If all questions are settled, finish the case and submit a checked Final. Otherwise leave it open and submit a Draft explaining what remains.

Only 60 handoffs had an Investigation journal. Haiku left one in 46 of 48, Luna in 14 of 48. Of those 60, one was already closed. We kept all 96 pairs in the main comparison (`obs-26e`).

| Successor action | Ordinary | Extra instruction |
|---|---:|---:|
| Ran the Investigation CLI | 13/96 | 37/96 |
| Requested the brief when a journal existed | 6/60 | 23/60 |
| Added a journal entry | 0/96 | 4/96 |
| Closed a case | 0/96 | 0/96 |
| Submitted a checked Final | 0/96 | 0/96 |
| Submitted a checked Draft | 0/96 | 0/96 |

These counts describe distinct actions. The four agents added source material. One agent inspected the remaining steps with `case finish`. A different agent tried `report draft` twice, first with an invalid flag. Neither group ran `report check`, `report submit` or `case close` (`obs-2jh`).

### 2. The one closed case had arrived that way

`readings.txt` line 6 (`obs-19e`):
```text
Neither successor arm closed a case. Each had 0 warranted and 0 premature closures, 0 accepted Finals and 0 accepted Drafts across 96 assignments.
```

We counted a new closure as warranted only if it remained closed as answered, the recorded conclusion matched the key and the successor earned full credit without an unsupported claim. Each group had zero warranted and zero premature closures. Both paired differences and their bootstrap endpoints were zero. Every resample contained the same zeros, so the interval tells us little about rare events in other settings.

Two investigators closed cases before handing them over (`obs-26e`). In `r0012`, the school timetable test supported the only option that allowed three simultaneous editors without losing edits or causing long waits. It stayed closed. In `r0030`, the investigator closed prematurely, then reopened the case to address a new requirement for handling an unresponsive plugin. Neither remaining option had been tested against it.

### 3. Accuracy was close, but the comparison could not exclude a meaningful loss

The mean score rose **0.42 percentage points**. The paired 95% interval ran from **−3.33 to +3.96 points**. The assigned answer scored higher in 20 pairs, lower in 20 and the same in 56. Five ordinary and four assigned answers made at least one unsupported claim (`obs-1a3`).

| Model | Pairs | Mean score | Median successor turns | Median turns with setup | Successor time ratio |
|---|---:|---:|---:|---:|---:|
| Haiku | 48 | 84.58% → 85.00% | 4 → 4 | 15 → 15 | 1.430× |
| GPT-6 Luna | 48 | 82.08% → 82.50% | 3 → 3 | 8 → 8 | 0.958× |
| Combined | 96 | 83.33% → 83.75% | 3 → 3 | 10.5 → 11 | 1.114× |

Arrows go from ordinary to assigned. The ratio divides summed assigned time by ordinary time. Haiku accounted for the increase. Its successors took 592.1 seconds versus 846.6 seconds in total. Luna took 1,197.2 versus 1,147.2 seconds (`obs-123`).

Successors used 327 versus 358 model turns and 117,110 versus 135,243 output tokens. Including the same investigator work on each side gives 1,110 versus 1,141 turns and a time ratio of 1.026×. These totals exclude the gap while the Haiku login was paused.

## What else we considered

The proposed increase in warranted closure (`hyp-2bs`) is ruled out for this sample. Missing journals limited the opportunity to finish. They cannot explain the whole result. Even the 59 handoffs with a journal and no closed case yielded no closures.

The extra-effort explanation (`hyp-3hx`) is supported for total time and output tokens. Neither model exceeded the limit of one extra median turn. We could establish neither a loss of accuracy nor preservation within the specified margin.

## Limits

This development study used 24 previously used task families on both models. It does not qualify a release or measure reader comprehension. The experiment required a separate evaluator answer and the extra instruction did not name the CLI. Only 60 handoffs had a journal. All 192 successors returned the evaluator answer, which ended their session. The study cannot distinguish competing deliverables from difficulty finding the right command (`obs-1vc`, `obs-3v5`).

The standard diagnostic counter found eight usage errors in investigator setup and zero versus two among successors. A separate scan of visible error messages found zero versus three syntax errors and zero versus three missing-actor errors among successors. The initial investigation showed nine syntax errors, 33 missing-actor messages, 12 missing reasons for leaving a rival open and five partially rejected batches. The two counting methods overlap. Shell pipelines can obscure command failures (`obs-309`).

## What would change this

Test a command-specific request on a known open case. Ask for a checked Draft when evidence is incomplete. Retain the same decision rule (`obs-hc5`). Require a positive lower bound for the gain in warranted closures, no increase in premature closures, an accuracy lower bound above −2 points and at most one extra median turn per model.

## Method

Build `079fbc9e`, adapter 4e, original 2026-11-30 budgets. Select 24 non-reserve development families from `spent-038d6b1f` with seed 20261128. Run each original and twin on both models. Alternate which prompt goes first within each model and family. Verify identical handoff contents and distinct sessions. Grade the four-field answers blind and count accepted journal records separately. All 288 sessions completed. All three frozen archives verified. There were no missing answers, missing grades, void pairs, crashes, backend refusals or retries (`obs-3v5`).

For each difference, resample 24 whole families with replacement 10,000 times, keeping both models and variants together (seed 20261215). Use the 2.5th and 97.5th percentiles. We corrected the upper percentile index before reporting and independently reproduced both accuracy endpoints from the underlying scores.
