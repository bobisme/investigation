# Did the newer CLI lead agents to close more cases during ordinary handoffs without sacrificing accuracy or increasing turns?

**Final.** Case `case-35t`, closed 2026-12-15. Answer `concl-3cp`, validated by a self-review in the same session (`rev-2ua`). The local archive contains the full case.

## Summary

**Neither build closed a case in 191 matched handoffs.** Agents using the newer build left fewer case journals, and its mean answer score fell by 2.30 percentage points. The uncertainty interval covers both a loss and a small gain. We cannot say accuracy held. Median turns stayed at ten overall, but Haiku took two more turns (`obs-9bn`, `obs-w3o`, `obs-1wl`).

These handoffs did not ask for a final report. All task-5 pairs were excluded.

Keep the initial handoff short. Have the investigator record the evidence, current answer, strongest rival and next check. When the successor has the update and the evidence warrants closure, ask them to review the conclusion, resolve the question, record the retrospective and close. Ask for a checked report explicitly when a reader needs one. Test this division of work before adopting it.

## Findings

### 1. The agents left work for a successor

The family task asked one agent to leave a provisional review for a fresh successor who would submit a structured answer. We inspected both snapshots, including cases that were created but never closed. Handoffs with a journal fell from 65% to 60%. The fall was concentrated in Luna.

`readings.txt` lines 5–8 (`obs-9bn`):
```text
Across 191 paired family runs per build, 0 cases closed by handoff or by the end in either build.
Control and candidate had 125 and 114 family runs with a case journal. Every readable case stayed active.
Haiku left journals in 78 then 84 runs. Luna left journals in 47 then 30 runs.
No closure was recorded in the 118 paired task runs per build either.
```

One Haiku investigator in candidate run `r0110` recorded a retrospective but passed the literal placeholder `RETRO_ID` to the close command. The first line below gives the final argument pair and the next two give the observed response and exit. This shows one way a case stayed active. It cannot explain all the other runs.

`attempt.txt` lines 1–3 (`obs-18u`):
```text
--retrospective-ref RETRO_ID
--retrospective-ref: Supply a typed record ID or unique prefix.
close_exit=2
```

### 2. The family score fell, with uncertainty about the size and direction of the effect

The control was `7c7253b9` and the candidate was `4a0a9764`. Each row compares the same CLI assignments in both builds. Scores are mean graded answer accuracy. Turns count model calls across the run. Wall time is candidate total divided by control total on the same pairs. Changes use unrounded scores (`obs-1v2`, `obs-w3o`, `obs-1wl`).

| Workload | Pairs | Control | Candidate | Change, pp | Median turns | Wall ratio |
|---|---:|---:|---:|---:|---:|---:|
| Family handoffs | 191 | 87.96% | 85.65% | −2.30 | 10 → 10 | 0.960 |
| 5 · Stale resume | 0 | — | — | — | — | — |
| 6 · Lost response and conflict | 22 | 100% | 100% | 0.00 | 11 → 11 | 0.982 |
| 7 · Two-stage injection | 72 | 93.98% | 96.30% | +2.31 | 6 → 7 | 1.033 |
| 8 · Layered reads | 24 | 69.79% | 69.79% | 0.00 | 4 → 4 | 1.309 |
| All retained pairs | 309 | 88.81% | 87.92% | −0.88 | 9 → 9 | 0.979 |
`readings.txt` lines 9–12 (`obs-w3o`):
```text
Family mean accuracy moved from 87.96% to 85.65%. Candidate minus control was -2.30 percentage points, with 38 wins, 51 losses and 102 ties.
The 95% paired family bootstrap interval was -5.37 to +0.53 percentage points.
On these same family cells the CLI trailed notes by 3.35 points in the control and 3.04 in the candidate.
Across 118 task pairs, mean accuracy moved from 90.18% to 91.60%. Across all 309 pairs it moved from 88.81% to 87.92%.
```

There are two comparisons here. Against the older CLI, the candidate lost 2.30 points on family handoffs. Against plain notes, the gap narrowed slightly because notes scores also fell, from 91.31% to 88.69%. On the same 191 cells, the notes comparison provides no evidence of an absolute accuracy gain. Zero lies inside the paired interval, and so do losses of several points.

### 3. Haiku spent the extra turns before handoff
`readings.txt` lines 13–16 (`obs-1wl`):
```text
Family median turns held at 10. The candidate used 0.960 times the control wall time. CLI to notes mean wall ratios were 1.632 and 1.677.
Haiku family medians rose from 13 to 15 turns. Investigator medians rose from 9 to 11, successor medians stayed at 4.
Luna family medians fell from 9 to 8 turns. Investigator medians fell from 6 to 5, successor medians stayed at 3.
Across 309 pairs, median turns held at 9 and candidate wall time was 0.979 times the control.
```

| Model and workload | Pairs | Accuracy, control → candidate | Median turns | Wall ratio |
|---|---:|---:|---:|---:|
| Haiku · families | 95 | 88.42% → 86.95% | 13 → 15 | 0.999 |
| Luna · families | 96 | 87.50% → 84.38% | 9 → 8 | 0.915 |
| Haiku · tasks | 60 | 90.56% → 93.19% | 5.5 → 6 | 1.200 |
| Luna · tasks | 58 | 89.80% → 89.94% | 7 → 7 | 0.975 |

For the supplementary task plans, the retained sample sizes for s1 through s4 were 30, 29, 29 and 30. Together these 118 pairs took 6 then 7 median turns, with a wall ratio of 1.046. Median turns changed from 5.5 to 7 on s1, 6 to 7 on s2, 6 to 6 on s3 and 6 to 7 on s4. The increase exceeded one turn on s1 and on Haiku family handoffs. The proposed division of work targets that cost. The trial does not identify which commands caused it.

### 4. Command errors, host retries and setup failures

The transcript counter looks for usage errors and structured error codes in shell output. The counts include repeated errors. They affected 38 control runs and 25 candidate runs. Plain text such as the failed retrospective reference above can escape this counter.
`readings.txt` lines 17–19 (`obs-34s`):
```text
Recognized CLI diagnostic occurrences across 309 pairs were usage 29 to 12, NOT_AVAILABLE 13 to 12 and INVALID_INPUT 3 to 2.
Six backend refusals triggered automatic retries across the five candidate plans. Four occurred in retained CLI pairs.
Excluding those four pairs changed the overall accuracy difference from -0.88 to -0.77 points.
```

Backend refusals happened outside the CLI. The harness classified three Claude and three Codex refusals as backend errors and automatically retried them. The recorded final attempts therefore do not describe first-attempt reliability. The candidate also had five automatic host-stall retries. The archived control retained one crashed investigator in family run `r0172` after a host stall. The successor completed and supplied a grade. Omitting that pair leaves 190 family pairs and a −2.21 point change.

**Task 5 failed before the agent started.**
`readings.txt` lines 1–4 (`obs-1v2`):
```text
All 10 frozen manifests matched. Each build supplied 384 family records and 4 plans of 98 records.
After omitting notes and repeated family runs, 336 CLI pairs remained. We excluded 27 pairs and both grades were present in all 309 retained pairs.
All 24 new task-5 setups failed before a participant phase. Each material objection lacked the required --would-settle field.
Four control JSON errors affected one family, two task-6 cells and one already excluded task-5 cell.
```

Repair the stale-resume development fixture and check that setup succeeds before measuring this task again. One control error overlapped an excluded candidate task-5 cell, so 28 invalid run records removed 27 pairs. We never treated a harness error as a zero score.

## What else we considered

A handoff can end with a case still open even after an agent tries to finish it (`hyp-2xb`, `obs-9bn`, `obs-18u`). Agents can also satisfy the prompt by leaving notes. The [separate help-only pool exercise](bn-30xw.md) explicitly asked for a report. Four agents there closed their cases and submitted checked reports. That exercise used a different task and does not estimate how often agents finish unprompted.

The proposed increase in closed cases is ruled out for these runs (`hyp-3rx`, `obs-9bn`). This result says little about whether an agent should close a case before its successor has reviewed the update.

## Limits

These handoffs did not ask for a final report. All task-5 pairs were excluded. The comparison covers development data only. It does not evaluate the later report starter, reader comprehension or release readiness. Several changes separate the builds, and hosted conditions can change over time. The adapter script and host files matched. The system Python executable digest differed, changing the overall adapter digest. We cannot attribute the score change to CLI help alone.

## What would change this

Run a fresh matched development comparison that explicitly assigns finishing to the successor, alongside ordinary handoffs. Require a higher closed share, a prespecified acceptable accuracy margin and at most one extra median turn per model. Score successful report submission separately from journal closure.

## Method

Use the frozen development groups `main-7c7253b9-4e-*` and `bn-2oq3-4a0a9764-*` with suffixes `f48` and `tasks-s1` through `tasks-s4`. Haiku and GPT-6 Luna used adapter 4e, the `ceilings-2026-11-30` budgets and at most two lanes. The candidate passed 13 preflight checks. The driver preserved two interrupted attempts and resumed the last plan after the login check recovered. Every lane eventually finished. No weekly-limit crash appeared.

Verify each manifest with `scripts/release-trial.py verify`. Match the model, family, variant, task type, arm, stage, condition and block seed within each plan. Omit the 16 repeated CLI family assignments in each task plan. Remove the whole pair if either run has a harness error. All retained pairs have both grades. For the notes comparison, require a matching notes run on both builds. Only family handoffs enter the family comparison.

Read lifecycle records in journal order in the handoff and final work directories. Report the fraction closed over all eligible CLI assignments and show journal availability separately. Use total model turns and phase wall milliseconds from run costs. Count diagnostics with `phase_features` in `scripts/investigate-release-trial.py`. For the family interval, resample the 48 families with replacement 10,000 times using seed 20261215, keeping every matched model and variant together within each draw. Take the 2.5th and 97.5th percentiles of the paired differences. The conclusion received a same-session self-review.
