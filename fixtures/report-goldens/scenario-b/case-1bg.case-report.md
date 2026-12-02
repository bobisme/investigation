# Ledgerd p99 after the Marlin 1.9 upgrade

> Case report rendered by Investigation from one verified snapshot, with no model call. It lists what the case records; it does not replace the primary evidence. export-manifest.json beside this file names the snapshot, the audience policy, whether anything was withheld, and the digest of every file.

## Basis

| Basis | Value |
|---|---|
| Kind | `case-report` |
| Case | `case-1bg` |
| Snapshot | sequence 76, head `sha256:d65c0391e0461aa8fc98f61dfa35405cdef53244f4dca043300e812bd2a6866c` |
| Audience | `internal` |
| Renderer | `inv.export.case-report.v9` |

## Status and outcome

- Case status: `closed`
- Outcome: `inconclusive`. This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.
- Closure reason: A regression is shown for this workload; its cause and optimization A's effect are unresolved.
- Reopen condition: Run the frozen confirmatory repeat plan with the allocator reverted alone.
- Unresolved at closure:
  - `q-2ro` revision 1: After the Marlin runtime upgrade from 1.8 to 1.9, did the change to the Ledgerd allocator cause a p99 latency…; status `open`

## Objective

- Objective: Decide whether the allocator change regressed p99 and whether optimization A improves it
- Decision relevance: Whether to keep slab-v2 and ship arena reuse on this workload
- Mode: `explain`
- `q-2ro` After the Marlin runtime upgrade from 1.8 to 1.9, did the change to the Ledgerd allocator cause a p99 latency…: status `open`
- `q-1xs` Which monitor health and window conditions must hold before a capture is interpreted?: status `open`

## Methods

- `inq-esm` Bound the p99 difference between optimization A and the treatment build.: status `frozen`
  - Purpose: Bound the p99 difference between optimization A and the treatment build.
  - Method: Compare an externally supplied interval with the prespecified margin.
  - Inquiry mode: `exploratory`
  - Control: none recorded
  - Limit: Only intervals supplied by the producer are used.
  - Desired observation: An interval for the p99 difference, optimization A minus treatment.
- `inq-38w` Decide whether the regression is repeatable and whether it follows the allocator.: status `frozen`
  - Purpose: Decide whether the regression is repeatable and whether it follows the allocator.
  - Method: Three interleaved repeat pairs, then the allocator alone reverted on marlin-1.9.
  - Inquiry mode: `confirmatory`
  - Control: Same workload and read90-write10 mix
  - Control: 30 s warm-up and 120 s window
  - Control: Open-loop load timed from intended send
  - Control: Debug logging off and monitor self-check passing
  - Control: At least 299 samples per capture
  - Control: Interleaved order
  - Limit: Stop after three pairs and one revert pair.
  - Desired observation: p99 per capture with its sample count and attempt counts
- Runs:
  - `run-22g` control latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-3kt` treatment latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-27r` treatment-debug-logging latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-p4z` optimization-a latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-1a1` control-short latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-28s` optimization-a-short latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-199` a-first-control latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-1x4` b-second-treatment latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-1b8` closed-loop-capture latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-23b` timeout-capture latency capture: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-23f` externally computed interval for the p99 difference, optimization A minus treatment: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`
  - `run-398` externally computed interval for the p99 difference, optimization A minus treatment: execution `completed`, evidence completeness `complete`, evidence validity `unknown`; status `recorded`

## Original observations

Each observation is cited by its source file and the lines its quote occupies (or its byte range, for a source without lines), with the state of the quote in plain words. A quote shows what the cited bytes say, not that the statement is true.

- `obs-37u` Measured 28.8 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `28.8` `ms`
  - Cites `tidepool-bench run baseline-control ./output.json` the whole file (no quote; selector verified); artifact `art-2e0` revision 1 of source `src-11j` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Limitation: Single synthetic workload; not a production profile.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Validity of the instrument only; comparability is judged separately.
  - From run:
    - `run-22g` revision 1: control latency capture
- `obs-24b` Measured 55.3 ms: validity `unknown`, evidence kind `interventional`; status `active`
  - Value: `55.3` `ms`
  - Cites `tidepool-bench run baseline-treatment ./output.json` the whole file (no quote; selector verified); artifact `art-q8d` revision 1 of source `src-3bn` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Variables changed: runtime; allocator; revision
  - Limitation: Single synthetic workload; not a production profile.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Validity of the instrument only; comparability is judged separately.
  - From run:
    - `run-3kt` revision 1: treatment latency capture
- `obs-3qq` Measured 79.1 ms: validity `unknown`, evidence kind `interventional`; status `active`
  - Value: `79.1` `ms`
  - Cites `tidepool-bench run baseline-treatment-debug-logging ./output.json` the whole file (no quote; selector verified); artifact `art-211` revision 1 of source `src-2cf` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Variables changed: runtime; allocator; revision; debug_logging
  - Limitation: Single synthetic workload; not a production profile.
  - Limitation: Debug logging enabled during capture.
  - Measurement validity: effective `invalid` (recorded with the observation `unknown`)
    - Judgment `invalid` by `agent:scenario-b`
      - Rationale: Debug logging was switched on for this capture only, so the instrumentation differs from every run it would be compared with.
      - Limit: measurement.instrumentation_changed: debug logging enabled during capture
  - From run:
    - `run-27r` revision 1: treatment-debug-logging latency capture
- `obs-2oz` Measured 40.4 ms: validity `unknown`, evidence kind `interventional`; status `active`
  - Value: `40.4` `ms`
  - Cites `tidepool-bench run baseline-optimization-a ./output.json` the whole file (no quote; selector verified); artifact `art-1b5` revision 1 of source `src-w54` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Variables changed: allocator
  - Limitation: Single synthetic workload; not a production profile.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Validity of the instrument only; comparability is judged separately.
  - From run:
    - `run-p4z` revision 1: optimization-a latency capture
- `obs-2xe` Measured 22.6 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `22.6` `ms`
  - Cites `tidepool-bench run negative-short-window-control-short ./output.json` the whole file (no quote; selector verified); artifact `art-2ed` revision 1 of source `src-2lc` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Limitation: Monitor self-check failed.
  - Limitation: Capture stopped early; 8 s observed of 300 s planned.
  - Measurement validity: effective `invalid` (recorded with the observation `unknown`)
    - Judgment `invalid` by `agent:scenario-b`
      - Rationale: The monitor failed its self-check and the capture stopped early, so the instrument did not measure the planned window.
      - Limit: fixture.monitor_self_check_failed: the producer's monitor-self-check control reported a failure
      - Limit: fixture.observation_window_below_intended: the recorded window 8 s is below the intended 300 s
  - From run:
    - `run-1a1` revision 1: control-short latency capture
- `obs-32c` Measured 21.4 ms: validity `unknown`, evidence kind `interventional`; status `active`
  - Value: `21.4` `ms`
  - Cites `tidepool-bench run negative-short-window-optimization-a-short ./output.json` the whole file (no quote; selector verified); artifact `art-17i` revision 1 of source `src-2st` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Variables changed: allocator
  - Limitation: Monitor self-check failed.
  - Limitation: Capture stopped early; 8 s observed of 300 s planned.
  - Measurement validity: effective `invalid` (recorded with the observation `unknown`)
    - Judgment `invalid` by `agent:scenario-b`
      - Rationale: The monitor failed its self-check and the capture stopped early, so the instrument did not measure the planned window.
      - Limit: fixture.monitor_self_check_failed: the producer's monitor-self-check control reported a failure
      - Limit: fixture.observation_window_below_intended: the recorded window 8 s is below the intended 300 s
  - From run:
    - `run-28s` revision 1: optimization-a-short latency capture
- `obs-306` Measured 49.1 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `49.1` `ms`
  - Cites `tidepool-bench run sequential-order-a-first-control ./output.json` the whole file (no quote; selector verified); artifact `art-2is` revision 1 of source `src-1zc` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Limitation: Run order was A then B with no interleaving or repeat.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Run order is a comparability matter and is not judged here.
  - From run:
    - `run-199` revision 1: a-first-control latency capture
- `obs-2wj` Measured 55.1 ms: validity `unknown`, evidence kind `interventional`; status `active`
  - Value: `55.1` `ms`
  - Cites `tidepool-bench run sequential-order-b-second-treatment ./output.json` the whole file (no quote; selector verified); artifact `art-2li` revision 1 of source `src-4mq` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Variables changed: runtime; allocator; revision
  - Limitation: Run order was A then B with no interleaving or repeat.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: Run order is a comparability matter and is not judged here.
  - From run:
    - `run-1x4` revision 1: b-second-treatment latency capture
- `obs-367` Measured 10.0 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `10.0` `ms`
  - Cites `tidepool-bench run closed-loop-omission-closed-loop-capture ./output.json` the whole file (no quote; selector verified); artifact `art-17h` revision 1 of source `src-2l9` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Limitation: Latency measured from actual send time.
  - Measurement validity: effective `partial` (recorded with the observation `unknown`)
    - Judgment `partial` by `agent:scenario-b`
      - Rationale: The capture is a correct record of service time from actual send, but a closed-loop generator delayed later sends, so it is not user-facing latency.
      - Limit: Latency is measured from actual, not intended, send time.
  - From run:
    - `run-1b8` revision 1: closed-loop-capture latency capture
- `obs-rm9` Measured 10.0 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `10.0` `ms`
  - Cites `tidepool-bench run missing-outcome-timeout-capture ./output.json` the whole file (no quote; selector verified); artifact `art-22k` revision 1 of source `src-4rc` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples
  - Limitation: Reported p99 covers completed requests only.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The harness and monitor are named and the producer's steady-load control passed; the instrument behaved as specified.
      - Limit: The producer's p99 covers completed requests only; unfinished requests have no latency value.
  - From run:
    - `run-23b` revision 1: timeout-capture latency capture
- `obs-arm` Measured -2 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `-2` `ms`
  - Cites `tidepool-stats run practical-equivalence-interval-inside-band ./output.json` at JSON pointer `/lower` (no quote; selector verified); artifact `art-1cl` revision 1 of source `src-1er` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment
  - Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The bound is read exactly as the producer supplied it; how the producer computed the interval is not judged here.
      - Limit: The producer states neither method nor confidence level for the interval.
  - From run:
    - `run-23f` revision 1: externally computed interval for the p99 difference, optimization A minus treatment
- `obs-1bb` Measured 3 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `3` `ms`
  - Cites `tidepool-stats run practical-equivalence-interval-inside-band ./output.json` at JSON pointer `/upper` (no quote; selector verified); artifact `art-1cl` revision 1 of source `src-1er` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment
  - Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The bound is read exactly as the producer supplied it; how the producer computed the interval is not judged here.
      - Limit: The producer states neither method nor confidence level for the interval.
  - From run:
    - `run-23f` revision 1: externally computed interval for the p99 difference, optimization A minus treatment
- `obs-2pl` Measured -8 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `-8` `ms`
  - Cites `tidepool-stats run practical-equivalence-interval-crosses-band ./output.json` at JSON pointer `/lower` (no quote; selector verified); artifact `art-38m` revision 1 of source `src-26x` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment
  - Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The bound is read exactly as the producer supplied it; how the producer computed the interval is not judged here.
      - Limit: The producer states neither method nor confidence level for the interval.
  - From run:
    - `run-398` revision 1: externally computed interval for the p99 difference, optimization A minus treatment
- `obs-132` Measured 3 ms: validity `unknown`, evidence kind `observational`; status `active`
  - Value: `3` `ms`
  - Cites `tidepool-stats run practical-equivalence-interval-crosses-band ./output.json` at JSON pointer `/upper` (no quote; selector verified); artifact `art-38m` revision 1 of source `src-26x` revision 1
  - No quoted text is recorded; the citation names the exact bytes.
  - Extraction method: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment
  - Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.
  - Measurement validity: effective `valid` (recorded with the observation `unknown`)
    - Judgment `valid` by `agent:scenario-b`
      - Rationale: The bound is read exactly as the producer supplied it; how the producer computed the interval is not judged here.
      - Limit: The producer states neither method nor confidence level for the interval.
  - From run:
    - `run-398` revision 1: externally computed interval for the p99 difference, optimization A minus treatment

## Alternatives

- `hyp-2y9` The slab-v2 allocator change raises Ledgerd p99 on this workload.: hypothesis; status `proposed`
  - Applicability: ledgerd-mixed-requests on fixture-host-1
  - Possible falsifier: The p99 gap does not appear in comparable interleaved captures.
  - `assess-qld` Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.: assessment, relation `supports`; effective `current` (recorded `current`): Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.
  - `assess-8ay` Run B's p99 is above run A's.: assessment, relation `supports`; effective `current` (recorded `current`): Run B's p99 is above run A's.
  - `assess-1hz` Re-read the existing pair under the frozen plan.: assessment, relation `supports`; effective `current` (recorded `current`): Re-read the existing pair under the frozen plan.
- `hyp-2uh` A Marlin 1.9 change other than the allocator raises p99 on this workload.: hypothesis; status `proposed`
  - Applicability: ledgerd-mixed-requests on fixture-host-1
  - Possible falsifier: The p99 gap does not appear in comparable interleaved captures.
- `hyp-3ej` Optimization A (arena reuse) lowers p99 by a decision-relevant amount on the 1.9 build.: hypothesis; status `proposed`
  - Applicability: ledgerd-mixed-requests on fixture-host-1
  - Possible falsifier: The p99 gap does not appear in comparable interleaved captures.
  - `assess-39a` Optimization A's p99 is lower than the treatment's.: assessment, relation `supports`; effective `superseded` (recorded `superseded`): Optimization A's p99 is lower than the treatment's.
  - `assess-1ps` No improvement was detected, under a failed monitor and a cut-short window.: assessment, relation `inconclusive`; effective `current` (recorded `current`): No improvement was detected, under a failed monitor and a cut-short window.
  - `assess-3o5` Read the supplied interval against the frozen margin.: assessment, relation `supports`; effective `current` (recorded `current`): Read the supplied interval against the frozen margin.
  - `assess-3lb` Read the supplied interval against the frozen margin.: assessment, relation `supports`; effective `current` (recorded `current`): Read the supplied interval against the frozen margin.
  - `assess-1uu` Warm-up (30 s against 5 s) and workload mix differ, so the p99 difference is not attributable to optimization A.: assessment, relation `inconclusive`; effective `current` (recorded `current`): Warm-up (30 s against 5 s) and workload mix differ, so the p99 difference is not attributable to optimization A.
- `opt-2es` Keep the Marlin 1.9 build with slab-v2: option; status `eligible`

## Supported conclusions

Each conclusion shows its effective disposition beside its recorded status. Negative and inconclusive results are listed like any other; a superseded conclusion names its successor.

- `concl-sc8` On this workload the marlin-1.9/slab-v2 build's p99 is higher than the marlin-1.8/slab-v1 build's.: effective `review_ready` (recorded `review_ready`)
  - Statement: On this workload the marlin-1.9/slab-v2 build's p99 is higher than the marlin-1.8/slab-v1 build's.
  - Applicability: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build
  - Significance: A regression exists for this workload; its cause is not isolated.
  - Evidence:
    - `assess-qld` revision 1: Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.
  - Alternatives addressed: none listed
  - Recorded against it: none listed
  - Strongest contradiction: none listed
  - Uncertainty:
    - Recorded caveat: The runtime and the allocator changed together between these builds.
    - Recorded caveat: One capture per build: repeatability is not established.
    - Confidence: `moderate`. Rationale: Matched interleaved captures with a qualified instrument.
      - Limitation: The runtime and the allocator changed together between these builds.
      - Limitation: One capture per build: repeatability is not established.
  - Validating review: none accepted; the recorded claim is not validated
  - Dissent and other reviews: none listed
  - What would invalidate it: not recorded
- `concl-35g` The slab-v2 allocator change causes the p99 regression.: effective `candidate` (recorded `candidate`)
  - Statement: The slab-v2 allocator change causes the p99 regression.
  - Applicability: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build
  - Significance: Would justify reverting the allocator.
  - Evidence:
    - `assess-qld` revision 1: Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.
  - Alternatives addressed:
    - Not addressed: `hyp-2uh` revision 1: A Marlin 1.9 change other than the allocator raises p99 on this workload.; status `proposed`
    - Not addressed: `hyp-3ej` revision 1: Optimization A (arena reuse) lowers p99 by a decision-relevant amount on the 1.9 build.; status `proposed`
  - Recorded against it: none listed
  - Strongest contradiction: none listed
  - Uncertainty:
    - Recorded caveat: The runtime and the allocator changed together between these builds.
    - Recorded caveat: One capture per build: repeatability is not established.
  - Validating review: none accepted; the recorded claim is not validated
  - Dissent and other reviews: none listed
  - What would invalidate it:
    - The p99 gap does not appear in comparable interleaved captures. (falsifier of `hyp-2y9`)
  - Causal account:
    - `hyp-2y9` revision 1: The slab-v2 allocator change raises Ledgerd p99 on this workload.; factor role `trigger`
- `concl-2cp` The closed-loop capture bounds user-facing p99 latency on the 1.9 build.: effective `candidate` (recorded `candidate`)
  - Statement: The closed-loop capture bounds user-facing p99 latency on the 1.9 build.
  - Applicability: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build
  - Significance: Would settle the tail requirement.
  - Evidence:
    - `obs-367` revision 2: Measured 10.0 ms; value `10.0` `ms`; cites `tidepool-bench run closed-loop-omission-closed-loop-capture ./output.json` the whole file (no quote; selector verified)
  - Alternatives addressed: none listed
  - Recorded against it: none listed
  - Strongest contradiction: none listed
  - Uncertainty:
    - Recorded caveat: Timed from actual send.
  - Validating review: none accepted; the recorded claim is not validated
  - Dissent and other reviews: none listed
  - What would invalidate it: not recorded
- `concl-182` Optimization A does not change p99.: effective `candidate` (recorded `candidate`)
  - Statement: Optimization A does not change p99.
  - Claim form: `absence`
  - Applicability: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build
  - Significance: Would close the optimization question.
  - Evidence:
    - `assess-1ps` revision 1: No improvement was detected, under a failed monitor and a cut-short window.
  - Alternatives addressed: none listed
  - Recorded against it: none listed
  - Strongest contradiction: none listed
  - Uncertainty:
    - Recorded caveat: Captures stopped early under a failed monitor.
  - Validating review: none accepted; the recorded claim is not validated
  - Dissent and other reviews: none listed
  - What would invalidate it: not recorded
- `concl-268` Optimization A and the treatment build are practically equivalent in p99 within the frozen margin.: effective `review_ready` (recorded `review_ready`)
  - Statement: Optimization A and the treatment build are practically equivalent in p99 within the frozen margin.
  - Claim form: `equivalence`
  - Applicability: ledgerd mixed requests on fixture-host-1 at the steady-load level
  - Significance: Decides whether optimization A is worth shipping.
  - Evidence:
    - `assess-3o5` revision 1: Read the supplied interval against the frozen margin.
  - Alternatives addressed: none listed
  - Recorded against it: none listed
  - Strongest contradiction: none listed
  - Uncertainty:
    - Recorded caveat: The interval was computed outside Investigation; its method is not stated.
  - Validating review: none accepted; the recorded claim is not validated
  - Dissent and other reviews: none listed
  - What would invalidate it: not recorded
- `concl-1z6` Optimization A and the treatment build are practically equivalent in p99 within the frozen margin.: effective `candidate` (recorded `candidate`)
  - Statement: Optimization A and the treatment build are practically equivalent in p99 within the frozen margin.
  - Claim form: `equivalence`
  - Applicability: ledgerd mixed requests on fixture-host-1 at the steady-load level
  - Significance: Decides whether optimization A is worth shipping.
  - Evidence:
    - `assess-3lb` revision 1: Read the supplied interval against the frozen margin.
  - Alternatives addressed: none listed
  - Recorded against it: none listed
  - Strongest contradiction: none listed
  - Uncertainty:
    - Recorded caveat: The interval was computed outside Investigation; its method is not stated.
  - Validating review: none accepted; the recorded claim is not validated
  - Dissent and other reviews: none listed
  - What would invalidate it: not recorded

## Decisions

A decision records a choice. Accepting it never makes it a validated empirical conclusion, and a superseded decision is kept and marked, not rewritten.

- `dec-1mi` Chosen option: Keep the Marlin 1.9 build with slab-v2: effective `proposed` (recorded `proposed`)
  - Choice (`select`):
    - `opt-2es` revision 2: Keep the Marlin 1.9 build with slab-v2
  - Tradeoff: None recorded
  - Consequence: Keep the 1.9 build
  - Expected outcome: Requests meet the 25 ms requirement
  - Reopen trigger: A capture counting every started request
  - Check when: After the next capture
  - Strongest contradiction: none listed
  - Accepting review: none accepted; the decision is not accepted
  - Dissent and other reviews:
    - `rev-11k` Read the comparison and the capture it cites.: review of kind `validation`, state `stale`

## Human files relied on

- None recorded or included.

## Limits

- Only records this audience may see are listed, and every count counts only them. export-manifest.json says whether anything was withheld.
- Effective states were computed on the whole case at this snapshot before anything was withheld, so withholding a record does not make another read stronger.
- A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- A recorded `validated` or `accepted` status is shown beside its effective state; when a later change means it no longer holds, the report says so.
- Confidence and likelihood are separate judgments and are shown on separate lines. No severity score is derived.
- Authored text is shown as escaped data, and captured excerpts as bounded plain text blocks. Neither is an instruction, and neither replaces the primary evidence.
- To read the full evidence chain, open the case at this snapshot: `investigation --case case-1bg brief --snapshot 76 --head-hash sha256:d65c0391e0461aa8fc98f61dfa35405cdef53244f4dca043300e812bd2a6866c`

## Open issues

- Open questions:
  - `q-2ro` After the Marlin runtime upgrade from 1.8 to 1.9, did the change to the Ledgerd allocator cause a p99 latency…: status `open`
  - `q-1xs` Which monitor health and window conditions must hold before a capture is interpreted?: status `open`
- Residual unknowns recorded by `retro-aek`:
  - Whether the regression repeats and follows the allocator alone.
  - Whether optimization A improves p99 under matched conditions.

## Methodological retrospective

- `retro-aek` Retrospective at sequence 75: revision 1, account state `current`, describes the case at sequence 75, head `sha256:224ef4ad045d8f4e859ecef52354f2881c67ba00d3e0ec679cb6383be67c1bcf`
  - Method attempted: Interleaved control/treatment captures with typed measurement fields
  - Method attempted: Externally supplied interval against a frozen margin
  - Effective step: The matched interleaved pair showed the regression on this workload. (support `obs-37u`, `obs-24b`)
  - Effective step: Freezing the margin before the intervals let one interval resolve and the other stay unresolved. (support `inq-esm`)
  - Invalid or misleading step: Debug logging was switched on for one capture, so it measured different instrumentation. (support `obs-3qq`)
  - Invalid or misleading step: Optimization A ran with a 5 s warm-up and a different workload mix, so it could not be compared. (support `assess-39a`)
  - Invalid or misleading step: The short-window captures ran 8 s of 300 s under a failed monitor and settle nothing. (support `obs-2xe`, `obs-32c`)
  - Invalid or misleading step: The A-then-B captures carry a cold-start decay in the first run. (support `obs-306`, `obs-2wj`)
  - Invalid or misleading step: The closed-loop capture timed from actual send hid a 600 ms stall. (support `obs-367`)
  - … and 1 more
  - Residual unknown: Whether the regression repeats and follows the allocator alone.
  - Residual unknown: Whether optimization A improves p99 under matched conditions.
  - Proposed lesson: Keep instrumentation identical across compared captures; no debug logging. (support `obs-3qq`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Match warm-up, window and workload mix before comparing captures. (support `assess-39a`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Do not interpret a capture whose monitor self-check failed or whose window was cut short. (support `obs-2xe`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Interleave or randomise run order. (support `obs-306`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Time latency from the intended send with an open-loop generator. (support `obs-367`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - … and 1 more
  - A lesson is a bounded proposal with stated transfer limits; recording one changes no method pack and no other case.
