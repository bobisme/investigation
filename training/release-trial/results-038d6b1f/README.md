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
