# Sealed release trial result: RC 0.1.0-038d6b1f

**Verdict: WITHHELD.** The preregistered rule is in [docs/release-trial.md](../../../docs/release-trial.md). Neither threshold was met:

- The accuracy difference (CLI minus notes) was +2.3 pp, with a 95% interval of [−1.4, +6.1] pp. The lower endpoint needed to reach +10 pp.
- The ratio of mean wall time (CLI / notes) was 1.254. The rule requires at most 1.25.

The record reconciles: 846 of 846 assignments were attempted, 672 of them primary, with none missing and no reused sessions. There were 15 disclosed deviations, all `run_stopped_before_assignment`, which were login waits that left no attempt. No improvement claim is made.

## Provenance

The models were haiku and gpt-6-luna, and the 84 sealed families came from the opened bundle `opened-038d6b1f`. The run was graded and frozen on 2026-11-28.

| Item | Value |
|---|---|
| Frozen digest | `d4b27dc1180d2bd46235e3cf3773c1ca621b1b40e6082a513aab13cd0d39a14d` |
| Plan sha256 | `06b0554fca33de23edd08dcc7007a8a866b6dcc3a70c0058793550711d0ee112` |
| Analysis script | `scripts/analyze-release-trial.py` at 9ed8dc2f, sha256 `22c429e9edb65f86457d497037900f3a512313ee5807c240a941a40acf5dc916` |
| Bootstrap | seed 872308, 10,000 resamples |
| analysis.json sha256 | `480f7345da50de9624b085b797c0b324691024dfed4a49e9bfd5af232c46af7f` (byte-identical to the analysis output) |

The analysis ran once, on 2026-11-28 (bn-2jxs). [analysis.md](analysis.md) is the Markdown rendering, with the evaluator directory path shortened to `<evaluator>/`. [analysis.json](analysis.json) is the full report, including the secondary outcomes and the per-arm cost counters.

## Failure investigation

[investigation.md](investigation.md) is a post-hoc investigation of the two findings, done after grading on the spent families (bn-jua2). It covers haiku's −3.9 pp with the CLI and the 21 CLI-arm runs that exhausted a budget. [investigation-tables.md](investigation-tables.md) holds the tables it cites, from `scripts/investigate-release-trial.py`. These are hypotheses for testing on fresh held-out families. They do not change the verdict, and they support no improvement claim.

## Correction: task-5/6/7 rows (2026-11-29)

The secondary task-5, task-6 and task-7 rows in analysis.json were graded against the wrong keys: all instances of a task type were scored with one family's key (bn-2lm8). The corrected rows are in [task-rows-corrected.md](task-rows-corrected.md). The verdict uses the family rows only and does not change.

## Post-hoc validity note (2026-11-28, after the verdict)

The failure investigation is in [investigation.md](investigation.md).

**The Codex host problem**
- In most gpt-6-luna investigator sessions, the model stopped and said its shell was unavailable ("code-mode host is disabled").
- The harness's `shell` tool was working. The message is Codex's reply to its own built-in tool, which the adapter disables on purpose.
- The adapter's conformance checks did not catch this.
- Both arms were affected equally, so the paired comparison stays balanced.
- But the luna observations say little about agentic CLI use. Luna's +8.6 pp comes almost entirely from successors that submitted no answer. With those cells left out, it is +0.5 pp.

**Haiku's −3.9 pp** is concentrated in a CLI handoff that marks the late update as "not in the case store". All 21 budget exhaustions were haiku CLI investigators at the output-token cap, driven by help and schema reads and by `ingest` misuse.

**The verdict stands.** It was produced by the preregistered rule, and the frozen plan has no invalidation policy.
