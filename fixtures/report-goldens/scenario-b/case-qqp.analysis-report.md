# Ledgerd p99 after the Marlin 1.9 upgrade

**Final.** Closed as inconclusive on 2026-12-05.

This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.

- Objective: Decide whether the allocator change regressed p99 and whether optimization A improves it. Why it matters: Whether to keep slab-v2 and ship arena reuse on this workload.

## Finding 1

**The slab-v2 allocator change causes the p99 regression.** Candidate: put forward as an answer, not yet reviewed.
- Answers: After the Marlin runtime upgrade from 1.8 to 1.9, did the change to the Ledgerd allocator cause a p99 latency regression, and does optimization A (arena reuse) improve p99 meaningfully?
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: Would justify reverting the allocator.

### Why

- Confirmed explanation: The slab-v2 allocator change raises Ledgerd p99 on this workload. Role: trigger.
- Reasoning: Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.
  - Rests on Assessment 1 (`assess-3gy`), which cites Observation 1 (`obs-p35`) and Observation 2 (`obs-34s`).
- Reasoning: Run B's p99 is above run A's.
  - Rests on Assessment 3 (`assess-29r`), which cites Observation 7 (`obs-3rt`; not among this finding's evidence) and Observation 8 (`obs-3in`; not among this finding's evidence).
- Reasoning: Re-read the existing pair under the frozen plan.
  - Rests on Assessment 7 (`assess-2w3`), which cites Observation 1 (`obs-p35`) and Observation 2 (`obs-34s`).

### Measurements

| Run | Changed | Value | Validity | Window |
|---|---|---|---|---|
| control latency capture | nothing (baseline) | `28.8 ms` | valid | 300 samples in 120 s |
| treatment latency capture | `runtime`, `allocator`, `revision` | `55.3 ms` | valid | 300 samples in 120 s |

- How read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples. `tidepool-bench run baseline-control ./output.json` the whole file and `tidepool-bench run baseline-treatment ./output.json` the whole file, no quote; selector verified.
- Limitation: Single synthetic workload; not a production profile.

### Alternatives considered

A Marlin 1.9 change other than the allocator raises p99 on this workload. **Not addressed:** it explains the same question, and the answer does not weigh it. No assessment counts against it.
Optimization A (arena reuse) lowers p99 by a decision-relevant amount on the 1.9 build. **Not addressed:** it explains the same question, and the answer does not weigh it. No assessment counts against it.

### Reproduce

- Environment: fixture-host-1, ledgerd-mixed-requests, read90-write10, 30 s warm-up; revision `marlin-1.8` for control latency capture, `marlin-1.9` for treatment latency capture.
- Runs: `baseline-control` and `baseline-treatment`, by tidepool-bench 0.4.0 (fixture-a).
- Plan: Three interleaved repeat pairs, then the allocator alone reverted on marlin-1.9. Controls: Same workload and read90-write10 mix; 30 s warm-up and 120 s window; open-loop load timed from intended send; debug logging off and monitor self-check passing; at least 299 samples per capture; interleaved order.

### Uncertainty and what would change this

- Caveat: The runtime and the allocator changed together between these builds.
- Caveat: One capture per build: repeatability is not established.
- Would change it: The p99 gap does not appear in comparable interleaved captures.
- Still unknown: Whether the regression repeats and follows the allocator alone.
- Still unknown: Whether optimization A improves p99 under matched conditions.

## Finding 2

**Optimization A and the treatment build are practically equivalent in p99 within the frozen margin.** Ready for review: nobody has validated it yet.
- Scope: ledgerd mixed requests on fixture-host-1 at the steady-load level. Significance: Decides whether optimization A is worth shipping.

### Why

- Confirmed explanation: not recorded.
- Reasoning: not recorded.

### Measurements

| Run | Changed | Value | Validity | Window |
|---|---|---|---|---|
| externally computed interval for the p99 difference, optimization A minus treatment | nothing recorded | `-2 ms` | valid | not recorded |
| externally computed interval for the p99 difference, optimization A minus treatment | nothing recorded | `3 ms` | valid | not recorded |

- How read, externally computed interval for the p99 difference, optimization A minus treatment: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment. `tidepool-stats run practical-equivalence-interval-inside-band ./output.json` at JSON pointer `/lower`, no quote; selector verified.
- How read, externally computed interval for the p99 difference, optimization A minus treatment: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment. `tidepool-stats run practical-equivalence-interval-inside-band ./output.json` at JSON pointer `/upper`, no quote; selector verified.
- Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.

### Alternatives considered

No other explanation is recorded.

### Reproduce

- Environment: fixture-host-1, ledgerd-mixed-requests, read90-write10, revision `marlin-1.9`, 30 s warm-up.
- Run: `practical-equivalence-interval-inside-band`, by tidepool-stats 0.2.0 (fixture-a).
- Plan: Compare an externally supplied interval with the prespecified margin.

### Uncertainty and what would change this

- Caveat: The interval was computed outside Investigation; its method is not stated.
- Would change it: not recorded.

## Finding 3

**On this workload the marlin-1.9/slab-v2 build's p99 is higher than the marlin-1.8/slab-v1 build's.** Ready for review: nobody has validated it yet.
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: A regression exists for this workload; its cause is not isolated.
- Why and alternatives considered: the same as Finding 2.
- Measurements: the same as Finding 1.

### Reproduce

- Environment: fixture-host-1, ledgerd-mixed-requests, read90-write10, 30 s warm-up; revision `marlin-1.8` for control latency capture, `marlin-1.9` for treatment latency capture.
- Runs: `baseline-control` and `baseline-treatment`, by tidepool-bench 0.4.0 (fixture-a).

### Uncertainty and what would change this

- Caveat: The runtime and the allocator changed together between these builds.
- Caveat: One capture per build: repeatability is not established.
- Would change it: not recorded.

## Finding 4

**Optimization A and the treatment build are practically equivalent in p99 within the frozen margin.** Candidate: put forward as an answer, not yet reviewed.
- Scope, significance, why, alternatives considered and uncertainty and what would change it: the same as Finding 2.

### Measurements

| Run | Changed | Value | Validity | Window |
|---|---|---|---|---|
| externally computed interval for the p99 difference, optimization A minus treatment | nothing recorded | `-8 ms` | valid | not recorded |
| externally computed interval for the p99 difference, optimization A minus treatment | nothing recorded | `3 ms` | valid | not recorded |

- How read, externally computed interval for the p99 difference, optimization A minus treatment: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment. `tidepool-stats run practical-equivalence-interval-crosses-band ./output.json` at JSON pointer `/lower`, no quote; selector verified.
- How read, externally computed interval for the p99 difference, optimization A minus treatment: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment. `tidepool-stats run practical-equivalence-interval-crosses-band ./output.json` at JSON pointer `/upper`, no quote; selector verified.
- Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.

### Reproduce

- Environment: fixture-host-1, ledgerd-mixed-requests, read90-write10, revision `marlin-1.9`, 30 s warm-up.
- Run: `practical-equivalence-interval-crosses-band`, by tidepool-stats 0.2.0 (fixture-a).
- Plan: Compare an externally supplied interval with the prespecified margin.

## Finding 5

**Optimization A does not change p99.** Candidate: put forward as an answer, not yet reviewed.
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: Would close the optimization question.
- Why and alternatives considered: the same as Finding 2.

### Measurements

| Run | Changed | Value | Validity | Window |
|---|---|---|---|---|
| control-short latency capture | nothing (baseline) | `22.6 ms` | **invalid** | 40 samples in 8 s |
| optimization-a-short latency capture | `allocator` | `21.4 ms` | **invalid** | 40 samples in 8 s |

**Neither measurement is evidence for or against this finding.** Both are invalid: monitor self-check failed; capture stopped early; 8 s observed of 300 s planned. The finding rests on nothing valid.

### Reproduce

- Environment: fixture-host-1, ledgerd-mixed-requests, read90-write10, revision `marlin-1.9`, 5 s warm-up.
- Runs: `negative-short-window-control-short` and `negative-short-window-optimization-a-short`, by tidepool-bench 0.4.0 (fixture-a).

### Uncertainty and what would change this

- Caveat: Captures stopped early under a failed monitor.
- Would change it: not recorded.

## Finding 6

**The closed-loop capture bounds user-facing p99 latency on the 1.9 build.** Candidate: put forward as an answer, not yet reviewed.
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: Would settle the tail requirement.
- Why and alternatives considered: the same as Finding 2.

### Measurements

| Run | Changed | Value | Validity | Window |
|---|---|---|---|---|
| closed-loop-capture latency capture | nothing recorded | `10.0 ms` | partly valid | 400 samples in 40 s |

- How read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples. `tidepool-bench run closed-loop-omission-closed-loop-capture ./output.json` the whole file, no quote; selector verified.
- Limitation: Latency measured from actual send time.

### Reproduce

- Environment: fixture-host-1, ledgerd-mixed-requests, read90-write10, revision `marlin-1.9`, 30 s warm-up.
- Run: `closed-loop-omission-closed-loop-capture`, by tidepool-bench 0.4.0 (fixture-a).

### Uncertainty and what would change this

- Caveat: Timed from actual send.
- Would change it: not recorded.

## Runs that are not evidence

Invalid, failed, crashed and incomplete runs. None of them supports or counts against any finding.

- treatment-debug-logging latency capture: `79.1 ms`, invalid. Single synthetic workload; not a production profile. Debug logging enabled during capture. Changed: `runtime`, `allocator`, `revision` and `debug_logging`.
- control-short and optimization-a-short latency captures: `22.6 ms` and `21.4 ms`, invalid. Monitor self-check failed. Capture stopped early; 8 s observed of 300 s planned. Changed in optimization-a-short latency capture: `allocator`. Cited by Finding 5.

## Other measurements

Measurements that no finding uses.

- optimization-a latency capture: `40.4 ms`. `tidepool-bench run baseline-optimization-a ./output.json` the whole file, no quote; selector verified. Single synthetic workload; not a production profile. Changed: `allocator`.
- a-first-control latency capture: `49.1 ms`. `tidepool-bench run sequential-order-a-first-control ./output.json` the whole file, no quote; selector verified. Run order was A then B with no interleaving or repeat.
- b-second-treatment latency capture: `55.1 ms`. `tidepool-bench run sequential-order-b-second-treatment ./output.json` the whole file, no quote; selector verified. Run order was A then B with no interleaving or repeat. Changed: `runtime`, `allocator` and `revision`.
- timeout-capture latency capture: `10.0 ms`. `tidepool-bench run missing-outcome-timeout-capture ./output.json` the whole file, no quote; selector verified. Reported p99 covers completed requests only.

## Decisions

- Choice 1: Keep the Marlin 1.9 build with slab-v2. Proposed, not accepted. The decision record gives the choice in full.

## Appendix: records and verification

- Case `case-qqp`, snapshot 76, head `sha256:7fa174424c1400362437b5718a12acae4eadb00aec901e3bfd1be105ee550303`. Rendered as `analysis-report` by `inv.export.analysis-report.v20` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-qqp` revision 2, status `closed`, outcome `inconclusive`, mode `explain`.
  - Decision relevance: Whether to keep slab-v2 and ship arena reuse on this workload.
  - Closure reason: A regression is shown for this workload; its cause and optimization A's effect are unresolved.
  - Reopen condition: Run the frozen confirmatory repeat plan with the allocator reverted alone.
  - Unresolved at closure: `q-ncw` (Open: not answered yet).
- Question 1: `q-ncw` revision 1, recorded `open`.
- Question 2: `q-1rh` revision 1, recorded `open`.
- Finding 1: `concl-2zn` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Finding 2: `concl-3g1` revision 2, recorded `review_ready`, claim form `equivalence`.
  - Confidence: not assessed.
- Finding 3: `concl-1qs` revision 3, recorded `review_ready`.
  - Confidence: `moderate`. Rationale: Matched interleaved captures with a qualified instrument.
  - Confidence limitation: The runtime and the allocator changed together between these builds.
  - Confidence limitation: One capture per build: repeatability is not established.
- Finding 4: `concl-838` revision 1, recorded `candidate`, claim form `equivalence`.
  - Confidence: not assessed.
- Finding 5: `concl-1fg` revision 1, recorded `candidate`, claim form `absence`.
  - Confidence: not assessed.
- Finding 6: `concl-sp2` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Choice 1: `dec-18j` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Explanation 1: `hyp-1t6` revision 1, recorded `proposed`.
- Explanation 2: `hyp-3l2` revision 1, recorded `proposed`.
- Explanation 3: `hyp-1x1` revision 1, recorded `proposed`.
- Assessment 1: `assess-3gy` revision 1, recorded `current`, relation `supports`, about `hyp-1t6` revision 1.
- Assessment 2: `assess-2wn` revision 2, recorded `superseded`, relation `supports`, about `hyp-1x1` revision 1.
- Assessment 3: `assess-29r` revision 1, recorded `current`, relation `supports`, about `hyp-1t6` revision 1.
- Assessment 4: `assess-1rr` revision 1, recorded `current`, relation `inconclusive`, about `hyp-1x1` revision 1.
- Assessment 5: `assess-2bd` revision 1, recorded `current`, relation `supports`, about `hyp-1x1` revision 1.
- Assessment 6: `assess-1rf` revision 1, recorded `current`, relation `supports`, about `hyp-1x1` revision 1.
- Assessment 7: `assess-2w3` revision 1, recorded `current`, relation `supports`, about `hyp-1t6` revision 1.
- Assessment 8: `assess-the` revision 1, recorded `current`, relation `inconclusive`, about `hyp-1x1` revision 1.
- Option 1: `opt-287` revision 2, recorded `eligible`.
- Criterion 1: `crit-2k8` revision 1, recorded `active`.
- Comparison 1: `cmp-f6y` revision 2.
- Observation 1: `obs-p35` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-2xb` revision 1 of source `src-jrv` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `120` `s`
    - Warm-up: `30` `s`
    - Sample count, as stated: `300`
    - Raw samples: `300` `leveled` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `interleaved`
    - Load model: loop `open`, timed from intended send `true`
    - Environment identity: `allocator` `slab-v1`, `host` `fixture-host-1`, `runtime` `marlin-1.8`
    - Tool identity: `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Validity of the instrument only; comparability is judged separately.
- Observation 2: `obs-34s` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-x5o` revision 1 of source `src-116` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `120` `s`
    - Warm-up: `30` `s`
    - Sample count, as stated: `300`
    - Raw samples: `300` `leveled` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `interleaved`
    - Load model: loop `open`, timed from intended send `true`
    - Environment identity: `allocator` `slab-v2`, `host` `fixture-host-1`, `runtime` `marlin-1.9`
    - Tool identity: `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Validity of the instrument only; comparability is judged separately.
- Observation 3: `obs-18m` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-1wl` revision 1 of source `src-20y` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `120` `s`
    - Warm-up: `30` `s`
    - Sample count, as stated: `300`
    - Raw samples: `300` `leveled` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `interleaved`
    - Load model: loop `open`, timed from intended send `true`
    - Environment identity: `allocator` `slab-v2`, `host` `fixture-host-1`, `runtime` `marlin-1.9`
    - Tool identity: `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `true`
    - Limitation: Debug logging was enabled for this capture only; comparison with other runs is confounded.
  - Measurement validity: effective `invalid` (recorded with the observation `unknown`)
    - Judgment `invalid` by `agent:scenario-b`
      - Rationale: Debug logging was switched on for this capture only, so the instrumentation differs from every run it would be compared with.
      - Limit: measurement.instrumentation_changed: debug logging enabled during capture
  - Advisory flags, rule version `measurement-flags.v1`; a flag never changes validity:
    - `measurement.instrumentation_changed`: Instrumentation changed relative to the compared runs, so the change is a possible confounder of any difference.
- Observation 4: `obs-203` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-1c4` revision 1 of source `src-24x` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `120` `s`
    - Warm-up: `5` `s`
    - Sample count, as stated: `300`
    - Raw samples: `300` `leveled` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `interleaved`
    - Load model: loop `open`, timed from intended send `true`
    - Environment identity: `allocator` `slab-v2+arena-reuse`, `host` `fixture-host-1`, `runtime` `marlin-1.9`
    - Tool identity: `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Validity of the instrument only; comparability is judged separately.
- Observation 5: `obs-1gy` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-1id` revision 1 of source `src-2tf` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `8` `s`
    - Warm-up: `5` `s`
    - Sample count, as stated: `40`
    - Raw samples: `40` `flat` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `interleaved`
    - Load model: loop `open`, timed from intended send `true`
    - Environment identity: `allocator` `slab-v2`, `host` `fixture-host-1`, `runtime` `marlin-1.9`
    - Tool identity: `clock_source` recorded as unknown, `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
    - Limitation: The monitor dropped samples; the capture ended after 8 s of a planned 300 s.
  - Measurement validity: effective `invalid` (recorded with the observation `unknown`)
    - Judgment `invalid` by `agent:scenario-b`
      - Rationale: The monitor failed its self-check and the capture stopped early, so the instrument did not measure the planned window.
      - Limit: fixture.monitor_self_check_failed: the producer's monitor-self-check control reported a failure
      - Limit: fixture.observation_window_below_intended: the recorded window 8 s is below the intended 300 s
  - Advisory flags, rule version `measurement-flags.v1`; a flag never changes validity:
    - `measurement.quantile_below_order_statistic_bound`: The 0.99 quantile rests on 40 recorded samples. A distribution-free 95% order-statistic upper bound on it needs at least 299 samples (the smallest n with level\^n \<= 0.05), so this count cannot support one. This is arithmetic on the recorded count, not a universal sample floor.
    - `measurement.flat_samples`: The raw samples are a flat array without repetition level (build, process, iteration) or acquisition order, so they are unable to support a variance analysis across repetition levels.
- Observation 6: `obs-2qq` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-aej` revision 1 of source `src-6g3` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `8` `s`
    - Warm-up: `5` `s`
    - Sample count, as stated: `40`
    - Raw samples: `40` `flat` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `interleaved`
    - Load model: loop `open`, timed from intended send `true`
    - Environment identity: `allocator` `slab-v2+arena-reuse`, `host` `fixture-host-1`, `runtime` `marlin-1.9`
    - Tool identity: `clock_source` recorded as unknown, `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
    - Limitation: The monitor dropped samples; the capture ended after 8 s of a planned 300 s.
  - Measurement validity: effective `invalid` (recorded with the observation `unknown`)
    - Judgment `invalid` by `agent:scenario-b`
      - Rationale: The monitor failed its self-check and the capture stopped early, so the instrument did not measure the planned window.
      - Limit: fixture.monitor_self_check_failed: the producer's monitor-self-check control reported a failure
      - Limit: fixture.observation_window_below_intended: the recorded window 8 s is below the intended 300 s
  - Advisory flags, rule version `measurement-flags.v1`; a flag never changes validity:
    - `measurement.quantile_below_order_statistic_bound`: The 0.99 quantile rests on 40 recorded samples. A distribution-free 95% order-statistic upper bound on it needs at least 299 samples (the smallest n with level\^n \<= 0.05), so this count cannot support one. This is arithmetic on the recorded count, not a universal sample floor.
    - `measurement.flat_samples`: The raw samples are a flat array without repetition level (build, process, iteration) or acquisition order, so they are unable to support a variance analysis across repetition levels.
- Observation 7: `obs-3rt` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-7bs` revision 1 of source `src-yml` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `120` `s`
    - Warm-up: `30` `s`
    - Sample count, as stated: `300`
    - Raw samples: `300` `leveled` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `sequential`
    - Load model: loop `open`, timed from intended send `true`
    - Environment identity: `allocator` `slab-v1`, `host` `fixture-host-1`, `runtime` `marlin-1.8`
    - Tool identity: `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Run order is a comparability matter and is not judged here.
  - Advisory flags, rule version `measurement-flags.v1`; a flag never changes validity:
    - `measurement.sequential_trial_order`: The compared trials or conditions ran sequentially (all of one, then the next). A comparison built on sequential runs confounds the condition with anything that drifts over time; interleaved or randomized order separates them.
- Observation 8: `obs-3in` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-1l6` revision 1 of source `src-2w8` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `120` `s`
    - Warm-up: `30` `s`
    - Sample count, as stated: `300`
    - Raw samples: `300` `leveled` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `sequential`
    - Load model: loop `open`, timed from intended send `true`
    - Environment identity: `allocator` `slab-v2`, `host` `fixture-host-1`, `runtime` `marlin-1.9`
    - Tool identity: `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Run order is a comparability matter and is not judged here.
  - Advisory flags, rule version `measurement-flags.v1`; a flag never changes validity:
    - `measurement.sequential_trial_order`: The compared trials or conditions ran sequentially (all of one, then the next). A comparison built on sequential runs confounds the condition with anything that drifts over time; interleaved or randomized order separates them.
- Observation 9: `obs-1kr` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-2ru` revision 1 of source `src-8gf` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `40` `s`
    - Warm-up: `30` `s`
    - Sample count, as stated: `400`
    - Raw samples: `400` `flat` values in `ms`
    - Statistic: `quantile` at `0.99`, population `all_attempts`, combination `single_run`
    - Trial order: `interleaved`
    - Load model: loop `closed`, timed from intended send `false`
    - Environment identity: `allocator` `slab-v2`, `host` `fixture-host-1`, `runtime` `marlin-1.9`
    - Tool identity: `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
    - Limitation: Generator waits for each response before sending the next request.
  - Measurement validity: effective `partial` (recorded with the observation `unknown`)
    - Judgment `partial` by `agent:scenario-b`
      - Rationale: The capture is a correct record of service time from actual send, but a closed-loop generator delayed later sends, so it is not user-facing latency.
      - Limit: Latency is measured from actual, not intended, send time.
  - Advisory flags, rule version `measurement-flags.v1`; a flag never changes validity:
    - `measurement.flat_samples`: The raw samples are a flat array without repetition level (build, process, iteration) or acquisition order, so they are unable to support a variance analysis across repetition levels.
    - `measurement.closed_loop_without_intended_send_timing`: Load came from a closed-loop generator and durations are not measured from the intended send time. New work waited for earlier work, so a stall delays sending and drops out of the measurement (coordinated omission); tail claims from it are flagged.
- Observation 10: `obs-1yk` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-1qu` revision 1 of source `src-295` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Observation window: `60` `s`
    - Warm-up: `30` `s`
    - Sample count, as stated: `95`
    - Raw samples: `95` `flat` values in `ms`
    - Statistic: `quantile` at `0.99`, population `completed_attempts`, combination `single_run`
    - Trial order: `interleaved`
    - Load model: loop `open`, timed from intended send `true`
    - Attempts `started`: `100` (requests sent during the observation window)
    - Attempts `observed`: `95` (requests with a completion before the timeout)
    - Attempts `timed_out`: `5` (requests with no completion at the 1000 ms timeout)
    - Attempts `excluded`: `0` (requests removed from analysis by the producer)
    - Environment identity: `allocator` `slab-v2`, `host` `fixture-host-1`, `runtime` `marlin-1.9`
    - Tool identity: `harness` `tidepool-bench 0.4.0`, `monitor` `tidepool-monitor 0.3.1`
    - Instrumentation changed: `false`
    - Limitation: Unfinished requests carry no latency value; the timeout is 1000 ms.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: The producer's p99 covers completed requests only; unfinished requests have no latency value.
  - Advisory flags, rule version `measurement-flags.v1`; a flag never changes validity:
    - `measurement.quantile_below_order_statistic_bound`: The 0.99 quantile rests on 95 recorded samples. A distribution-free 95% order-statistic upper bound on it needs at least 299 samples (the smallest n with level\^n \<= 0.05), so this count cannot support one. This is arithmetic on the recorded count, not a universal sample floor.
    - `measurement.flat_samples`: The raw samples are a flat array without repetition level (build, process, iteration) or acquisition order, so they are unable to support a variance analysis across repetition levels.
    - `measurement.completion_only_statistic`: The 0.99 quantile is computed over completed attempts only. Recorded attempts: started 100, observed 95, timed_out 5, excluded 0. A criterion over all attempts cannot be satisfied from a completion-only statistic.
- Observation 11: `obs-3qt` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-ihr` revision 1 of source `src-i9c` revision 1.
  - Extraction method: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Sample count, as stated: recorded as unknown
    - Limitation: Only the supplied interval is recorded; no raw samples accompany it.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The bound is read exactly as the producer supplied it; how the producer computed the interval is not judged here.
      - Limit: The producer states neither method nor confidence level for the interval.
- Observation 12: `obs-1vj` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-ihr` revision 1 of source `src-i9c` revision 1.
  - Extraction method: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Sample count, as stated: recorded as unknown
    - Limitation: Only the supplied interval is recorded; no raw samples accompany it.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The bound is read exactly as the producer supplied it; how the producer computed the interval is not judged here.
      - Limit: The producer states neither method nor confidence level for the interval.
- Observation 13: `obs-1ws` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-3kt` revision 1 of source `src-l22` revision 1.
  - Extraction method: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Sample count, as stated: recorded as unknown
    - Limitation: Only the supplied interval is recorded; no raw samples accompany it.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The bound is read exactly as the producer supplied it; how the producer computed the interval is not judged here.
      - Limit: The producer states neither method nor confidence level for the interval.
- Observation 14: `obs-28y` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-3kt` revision 1 of source `src-l22` revision 1.
  - Extraction method: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment.
  - Measurement fields, as recorded:
    - Unit: `ms`
    - Workload: ledgerd-mixed-requests
    - Sample count, as stated: recorded as unknown
    - Limitation: Only the supplied interval is recorded; no raw samples accompany it.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The bound is read exactly as the producer supplied it; how the producer computed the interval is not judged here.
      - Limit: The producer states neither method nor confidence level for the interval.
- Plan 1: `inq-naf` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Bound the p99 difference between optimization A and the treatment build.
  - Method: Compare an externally supplied interval with the prespecified margin.
  - Limit: Only intervals supplied by the producer are used.
  - Desired observation: An interval for the p99 difference, optimization A minus treatment.
- Plan 2: `inq-1uv` revision 3, recorded `frozen`, mode `confirmatory`.
  - Purpose: Decide whether the regression is repeatable and whether it follows the allocator.
  - Method: Three interleaved repeat pairs, then the allocator alone reverted on marlin-1.9.
  - Control: Same workload and read90-write10 mix.
  - Control: 30 s warm-up and 120 s window.
  - Control: Open-loop load timed from intended send.
  - Control: Debug logging off and monitor self-check passing.
  - Control: At least 299 samples per capture.
  - Control: Interleaved order.
  - Limit: Stop after three pairs and one revert pair.
  - Desired observation: p99 per capture with its sample count and attempt counts.
- Run 1: `run-2wv` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: control latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.8","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 2: `run-1v1` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: treatment latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
  - Variables changed: `allocator`, `revision`, `runtime`.
- Run 3: `run-o34` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: treatment-debug-logging latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
  - Variables changed: `allocator`, `debug_logging`, `revision`, `runtime`.
- Run 4: `run-301` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: optimization-a latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"5","workload":"ledgerd-mixed-requests","workload_mix":"read70-write30"}.
  - Variables changed: `allocator`.
- Run 5: `run-3nc` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: control-short latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"5","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 6: `run-glu` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: optimization-a-short latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"5","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
  - Variables changed: `allocator`.
- Run 7: `run-3ag` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: a-first-control latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.8","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 8: `run-1id` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: b-second-treatment latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
  - Variables changed: `allocator`, `revision`, `runtime`.
- Run 9: `run-36x` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: closed-loop-capture latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 10: `run-18g` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: timeout-capture latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 11: `run-lfa` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: externally computed interval for the p99 difference, optimization A minus treatment.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 12: `run-1hf` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: externally computed interval for the p99 difference, optimization A minus treatment.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Review 1: `rev-5g9` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-18j` revision 1; a self-review in the same session (low independence) (`same_session_self_review`); it shares its evidence.
  - Method: Read the comparison and the capture it cites.
  - Basis digest: `sha256:0c900ae4358ea063213def77c9d73cc2f12a317e19db02551498320d008a3159`
- Review 2: `rev-2mo` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `case-qqp` revision 1; a self-review in the same session (low independence) (`same_session_self_review`); it shares its evidence.
  - Method: Read the structural audit, then each capture's typed fields, controls and limitations.
- Retrospective 1: `retro-21u` revision 1, describes the case at sequence 75, head `sha256:ee9768b682d2903fd7a69f82cd8253dd57136ab6da6261e4cbe057e2de6e9435`.
  - Method attempted: Interleaved control/treatment captures with typed measurement fields
  - Method attempted: Externally supplied interval against a frozen margin
  - Effective step: The matched interleaved pair showed the regression on this workload. (support `obs-p35`, `obs-34s`)
  - Effective step: Freezing the margin before the intervals let one interval resolve and the other stay unresolved. (support `inq-naf`)
  - Invalid or misleading step: Debug logging was switched on for one capture, so it measured different instrumentation. (support `obs-18m`)
  - Invalid or misleading step: Optimization A ran with a 5 s warm-up and a different workload mix, so it could not be compared. (support `assess-2wn`)
  - Invalid or misleading step: The short-window captures ran 8 s of 300 s under a failed monitor and settle nothing. (support `obs-1gy`, `obs-2qq`)
  - Invalid or misleading step: The A-then-B captures carry a cold-start decay in the first run. (support `obs-3rt`, `obs-3in`)
  - Invalid or misleading step: The closed-loop capture timed from actual send hid a 600 ms stall. (support `obs-1kr`)
  - … and 1 more
  - Residual unknown: Whether the regression repeats and follows the allocator alone.
  - Residual unknown: Whether optimization A improves p99 under matched conditions.
  - Proposed lesson: Keep instrumentation identical across compared captures; no debug logging. (support `obs-18m`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Match warm-up, window and workload mix before comparing captures. (support `assess-2wn`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Do not interpret a capture whose monitor self-check failed or whose window was cut short. (support `obs-1gy`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Interleave or randomise run order. (support `obs-3rt`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Time latency from the intended send with an open-loop generator. (support `obs-1kr`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - … and 1 more
  - A lesson is a bounded proposal with stated transfer limits; recording one changes no method pack and no other case.
- Source 1: `src-xa3` revision 1, tidepool-bench run baseline-control envelope; no observation cites it.
  - File 1 (original): `art-3mh` revision 1, the acquired bytes, bytes `sha256:27d51ae18a19db0191853f58c424ee4325e4651eaa1d0cef5a6b1a2ccd4b1305`, 1272 bytes.
- Source 2: `src-jrv` revision 1, tidepool-bench run baseline-control ./output.json.
  - File 2 (original): `art-2xb` revision 1, the acquired bytes, bytes `sha256:f4692a388249e645e57b9f42d0cd2d5b3fc2a08c0e5f602169a6e010dcb13146`, 3678 bytes.
- Source 3: `src-iz1` revision 1, tidepool-bench run baseline-treatment envelope; no observation cites it.
  - File 3 (original): `art-3sy` revision 1, the acquired bytes, bytes `sha256:e264e7a6589295f0beb179025bc6572b981a549f642683c0608e2b6d2914cf5f`, 1276 bytes.
- Source 4: `src-116` revision 1, tidepool-bench run baseline-treatment ./output.json.
  - File 4 (original): `art-x5o` revision 1, the acquired bytes, bytes `sha256:80f2f4e4dc5fb62e8c1ee1e55bfc5301d601d95499a5d22d39636ee68c80dfc9`, 3678 bytes.
- Source 5: `src-311` revision 1, tidepool-bench run baseline-treatment-debug-logging envelope; no observation cites it.
  - File 5 (original): `art-3da` revision 1, the acquired bytes, bytes `sha256:67ecdf55174ff172d272f8df1a53a23dcd810b98f688c1c03b6608e740e1d2ed`, 1349 bytes.
- Source 6: `src-20y` revision 1, tidepool-bench run baseline-treatment-debug-logging ./output.json.
  - File 6 (original): `art-1wl` revision 1, the acquired bytes, bytes `sha256:84e4cc6e5c4364551f96a958ff7f8360784e4dd56461c862d9328bdded0d5099`, 3678 bytes.
- Source 7: `src-356` revision 1, tidepool-bench run baseline-optimization-a envelope; no observation cites it.
  - File 7 (original): `art-ygj` revision 1, the acquired bytes, bytes `sha256:373ac12055f1dda971388d1ec8cd6c8df2f23a03b2cd853b6bc517102dfc120c`, 1285 bytes.
- Source 8: `src-24x` revision 1, tidepool-bench run baseline-optimization-a ./output.json.
  - File 8 (original): `art-1c4` revision 1, the acquired bytes, bytes `sha256:575afdb9d7664a8d1a7fabecc09b190d00464a7b66398c5b985e5569ca856706`, 3678 bytes.
- Source 9: `src-yny` revision 1, tidepool-bench run negative-short-window-control-short envelope; no observation cites it.
  - File 9 (original): `art-1ld` revision 1, the acquired bytes, bytes `sha256:4cb63c85631698f6a516da16943c24641bbca4924573c9d8320a037f2f12df0b`, 1338 bytes.
- Source 10: `src-2tf` revision 1, tidepool-bench run negative-short-window-control-short ./output.json.
  - File 10 (original): `art-1id` revision 1, the acquired bytes, bytes `sha256:dfca6fe129af477d92ff9b765bf24a0c207b67c37b90e9f1dd0c11aeacd5c7b4`, 558 bytes.
- Source 11: `src-sab` revision 1, tidepool-bench run negative-short-window-optimization-a-short envelope; no observation cites it.
  - File 11 (original): `art-1hw` revision 1, the acquired bytes, bytes `sha256:98b21ff68c2beb721bee4fb59561399513125d617fcfe4632c7f6df2dc4bab2d`, 1352 bytes.
- Source 12: `src-6g3` revision 1, tidepool-bench run negative-short-window-optimization-a-short ./output.json.
  - File 12 (original): `art-aej` revision 1, the acquired bytes, bytes `sha256:2522fd06220d56af06d95e99d7f38292e9802f1fcb8b0bd31d41dbf9eae8dc34`, 558 bytes.
- Source 13: `src-1uy` revision 1, tidepool-bench run sequential-order-a-first-control envelope; no observation cites it.
  - File 13 (original): `art-22j` revision 1, the acquired bytes, bytes `sha256:386bbb37c84d89d2cebba842955ba9ff98f0ab64e2cf12d2df51e49dea965c47`, 1316 bytes.
- Source 14: `src-yml` revision 1, tidepool-bench run sequential-order-a-first-control ./output.json.
  - File 14 (original): `art-7bs` revision 1, the acquired bytes, bytes `sha256:7a7125ae1959df52c79db35a93e05c6c9b6ea64fc95679ff917fa97756fd9924`, 3678 bytes.
- Source 15: `src-3bb` revision 1, tidepool-bench run sequential-order-b-second-treatment envelope; no observation cites it.
  - File 15 (original): `art-34e` revision 1, the acquired bytes, bytes `sha256:4ddd818ff9459b01ab9488c6cd58c1624780962ad0547b666096700def1b56a1`, 1322 bytes.
- Source 16: `src-2w8` revision 1, tidepool-bench run sequential-order-b-second-treatment ./output.json.
  - File 16 (original): `art-1l6` revision 1, the acquired bytes, bytes `sha256:f87cf5736f570e242a639bcbe2609e9a3ad4fe45fe947f6e5529576c63701b53`, 3678 bytes.
- Source 17: `src-wqi` revision 1, tidepool-bench run closed-loop-omission-closed-loop-capture envelope; no observation cites it.
  - File 17 (original): `art-1gp` revision 1, the acquired bytes, bytes `sha256:491c80204379410116ce26537759b047ce0386cc01acb7fdc86713bda9094259`, 1295 bytes.
- Source 18: `src-8gf` revision 1, tidepool-bench run closed-loop-omission-closed-loop-capture ./output.json.
  - File 18 (original): `art-2ru` revision 1, the acquired bytes, bytes `sha256:76448806e9d31a72e2fc70135389e9bd73f5e60e22ed420c65bd85d70e3fce20`, 50467 bytes.
- Source 19: `src-1ru` revision 1, tidepool-bench run missing-outcome-timeout-capture envelope; no observation cites it.
  - File 19 (original): `art-1eo` revision 1, the acquired bytes, bytes `sha256:46be5ec3aaa8e8a1889ac4d3e02aac4bfc90b36577e1fcf8270052dad9deae97`, 1287 bytes.
- Source 20: `src-295` revision 1, tidepool-bench run missing-outcome-timeout-capture ./output.json.
  - File 20 (original): `art-1qu` revision 1, the acquired bytes, bytes `sha256:b760404f6f9505742e8c64d6847ca73cf6f1184a5be3bc18b8e15674a66dbff1`, 8740 bytes.
- Source 21: `src-1pn` revision 1, tidepool-stats run practical-equivalence-interval-inside-band envelope; no observation cites it.
  - File 21 (original): `art-2yv` revision 1, the acquired bytes, bytes `sha256:60a6162300f92d7ccf258c5fa1ab25e5025000d0fdd735de62256736a3a3a61f`, 1427 bytes.
- Source 22: `src-i9c` revision 1, tidepool-stats run practical-equivalence-interval-inside-band ./output.json.
  - File 22 (original): `art-ihr` revision 1, the acquired bytes, bytes `sha256:1e5bc2d88ceb3f7ad3fe5bce4611cdc16a3165821eeb99141a8216c28914acaf`, 94 bytes.
- Source 23: `src-38z` revision 1, tidepool-stats run practical-equivalence-interval-crosses-band envelope; no observation cites it.
  - File 23 (original): `art-10s` revision 1, the acquired bytes, bytes `sha256:a3d55df609a52207f472097ee38a9acb29c6ab7eaef67aac0939397c61a73b52`, 1428 bytes.
- Source 24: `src-l22` revision 1, tidepool-stats run practical-equivalence-interval-crosses-band ./output.json.
  - File 24 (original): `art-3kt` revision 1, the acquired bytes, bytes `sha256:cc793e10879f0ee0be16cc3078e43d0e9ab8bfd6d3e7c5a1b51bc513d4fdb979`, 94 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-qqp brief --snapshot 76 --head-hash sha256:7fa174424c1400362437b5718a12acae4eadb00aec901e3bfd1be105ee550303`
- A verifiable copy: `investigation --case case-qqp export --kind analysis-report --audience internal --snapshot 76 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
