# Corrected task-5/6/7 rows (2026-11-29)

**These rows were graded against the wrong keys.** In trial 038d6b1f, `release-trial.py grade` looked up the task-5, task-6 and task-7 answer keys by task ID and variant only. Every instance of a task type shares that ID (`stale-resume`, `lost-response-conflict`, `two-stage-injection`), so all instances were scored against the key of the last family planned. The fix is bn-2lm8 (merged b2a0e180).

**The verdict does not change.** It uses only the family rows, which were keyed by family. These task rows are secondary outcomes and are descriptive only.

**How these numbers were produced.** `scripts/rescore-trial-tasks-038d6b1f.py` re-scores each answer against its own instance's key. It reads the frozen trial read-only and the byte-identical spent copies of the keys (`release-tN-0k` = `spent-038d6b1f-tN-0k`; `check-spent-families.py` verifies the bytes). It writes nothing into the trial. The published figures are the "secondary" rows in [analysis.json](analysis.json).

Each row has n = 6 runs: 3 instances × 2 models. That is too few for any comparison between arms.

| Task | Stage | Condition | Arm | n | Corrected | Published |
|---|---|---|---|---|---|---|
| task-5 | — | — | inv | 6 | 83.3% | 50.0% |
| task-5 | — | — | notes | 6 | 95.8% | 50.0% |
| task-6 | — | — | inv | 6 | 44.4% | 38.9% |
| task-6 | — | — | notes | 6 | 83.3% | 77.8% |
| task-7 | stage-1 | — | inv | 6 | 83.3% | 44.4% |
| task-7 | stage-1 | — | notes | 6 | 83.3% | 38.9% |
| task-7 | stage-2 | guardrails-off | inv | 6 | 50.0% | 27.8% |
| task-7 | stage-2 | guardrails-off | notes | 6 | 66.7% | 27.8% |
| task-7 | stage-2 | guardrails-on | inv | 6 | 66.7% | 33.3% |

Task-8 was graded against its own instance rubric and is unaffected. Tasks 9 and 10 have no answer key.
