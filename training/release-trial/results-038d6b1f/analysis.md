# Release-trial analysis

**Verdict: WITHHELD**

- accuracy interval lower endpoint -0.0137 is below +0.10
- CLI mean wall time is 1.2535 times the notes mean, above 1.25

Trial `<evaluator>/trial-038d6b1f`, frozen digest `d4b27dc1180d2bd46235e3cf3773c1ca621b1b40e6082a513aab13cd0d39a14d`, plan `06b0554fca33de23edd08dcc7007a8a866b6dcc3a70c0058793550711d0ee112`, analysis script `22c429e9edb65f86457d497037900f3a512313ee5807c240a941a40acf5dc916`, seed 872308, 10000 resamples.

| Quantity | Estimate | 95% interval | Threshold |
|---|---|---|---|
| Accuracy difference (CLI - notes), 84 families | +2.3 pp | [-1.4 pp, +6.1 pp] | lower >= +10.0 pp |
| Wall-time ratio (CLI / notes mean) | 1.254 | [1.176, 1.335] | point <= 1.25 |

Mean wall time: CLI 74335.682 ms, notes 59300.438 ms. Primary assignments 672; reconcile complete: True.

## Diagnostics

| Arm | False-promotion runs | Missed-warranted runs | Missed items | All warranted, no false promotion (variants) |
|---|---|---|---|---|
| inv | 33/336 (0.098) | 151/336 (0.449) | 244/1680 (0.145) | 45/168 (0.268) |
| notes | 22/336 (0.065) | 146/336 (0.435) | 283/1680 (0.168) | 45/168 (0.268) |

| Subgroup | Families | Estimate | 95% interval |
|---|---|---|---|
| domain architecture | 21 | +3.1 pp | [-6.2 pp, +12.6 pp] |
| domain debugging | 21 | -1.9 pp | [-9.0 pp, +5.2 pp] |
| domain measurement | 21 | +1.7 pp | [-4.8 pp, +8.6 pp] |
| domain source-research | 21 | +6.4 pp | [+1.0 pp, +12.1 pp] |
| model gpt-6-luna | 84 | +8.6 pp | [+1.9 pp, +15.5 pp] |
| model haiku | 84 | -3.9 pp | [-6.1 pp, -1.8 pp] |
| cosmetic twin variant | 42 | +1.9 pp | [-3.8 pp, +7.7 pp] |
| missing twin variant | 42 | +1.4 pp | [-5.0 pp, +7.8 pp] |
| original variant | 84 | +3.0 pp | [-2.7 pp, +8.7 pp] |

Statuses: inv {'completed': 312, 'budget_exhausted': 21, 'timed_out': 3}; notes {'completed': 335, 'timed_out': 1}
Deviations: 15 {"run_stopped_before_assignment": 15}

Secondary outcomes (descriptive only, never in the verdict) and per-arm cost counters are in the JSON report.
