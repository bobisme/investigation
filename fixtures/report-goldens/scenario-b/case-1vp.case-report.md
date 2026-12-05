# Ledgerd p99 after the Marlin 1.9 upgrade

**Final.** Closed as inconclusive on 2026-12-05.

This case is inconclusive: the recorded evidence did not settle its question, and nothing below is a settled answer.

- Objective: Decide whether the allocator change regressed p99 and whether optimization A improves it. Why it matters: Whether to keep slab-v2 and ship arena reuse on this workload.

## Answer 1

**The slab-v2 allocator change causes the p99 regression.** Candidate: put forward as an answer, not yet reviewed.
- Answers: After the Marlin runtime upgrade from 1.8 to 1.9, did the change to the Ledgerd allocator cause a p99 latency regression, and does optimization A (arena reuse) improve p99 meaningfully?
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: Would justify reverting the allocator.

### Why

- Confirmed explanation: The slab-v2 allocator change raises Ledgerd p99 on this workload. Role: trigger.
- Reasoning: Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.
  - Rests on Assessment 1 (`assess-aht`), which cites Observation 1 (`obs-2nj`) and Observation 2 (`obs-msg`).
- Reasoning: Run B's p99 is above run A's.
  - Rests on Assessment 3 (`assess-3b7`), which cites Observation 7 (`obs-3o8`; not among this answer's evidence) and Observation 8 (`obs-k4w`; not among this answer's evidence).
- Reasoning: Re-read the existing pair under the frozen plan.
  - Rests on Assessment 7 (`assess-32q`), which cites Observation 1 (`obs-2nj`) and Observation 2 (`obs-msg`).

### Evidence

From an assessment: Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.
Measured `28.8 ms`. `tidepool-bench run baseline-control ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Limitation: Single synthetic workload; not a production profile.
- Run: control latency capture.

Measured `55.3 ms`. `tidepool-bench run baseline-treatment ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Changed: `runtime`, `allocator` and `revision`.
- Limitation: Single synthetic workload; not a production profile.
- Run: treatment latency capture.

### Alternatives considered

A Marlin 1.9 change other than the allocator raises p99 on this workload. **Not addressed:** it explains the same question, and the answer does not weigh it. No assessment counts against it.
Optimization A (arena reuse) lowers p99 by a decision-relevant amount on the 1.9 build. **Not addressed:** it explains the same question, and the answer does not weigh it. No assessment counts against it.

### Caveats and what would change this

- Caveat: The runtime and the allocator changed together between these builds.
- Caveat: One capture per build: repeatability is not established.
- Would change it: The p99 gap does not appear in comparable interleaved captures.
- Still unknown: Whether the regression repeats and follows the allocator alone.
- Still unknown: Whether optimization A improves p99 under matched conditions.

## Answer 2

**Optimization A and the treatment build are practically equivalent in p99 within the frozen margin.** Ready for review: nobody has validated it yet.
- Scope: ledgerd mixed requests on fixture-host-1 at the steady-load level. Significance: Decides whether optimization A is worth shipping.

### Why

- Confirmed explanation: not recorded.
- Reasoning: not recorded.

### Evidence

From an assessment: Read the supplied interval against the frozen margin.
Measured `-2 ms`. `tidepool-stats run practical-equivalence-interval-inside-band ./output.json` at JSON pointer `/lower`, no quote; selector verified. How it was read: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment.
- Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.
- Run: externally computed interval for the p99 difference, optimization A minus treatment.

Measured `3 ms`. `tidepool-stats run practical-equivalence-interval-inside-band ./output.json` at JSON pointer `/upper`, no quote; selector verified. How it was read: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment.
- Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.
- Run: externally computed interval for the p99 difference, optimization A minus treatment.

### Alternatives considered

No other explanation is recorded.

### Caveats and what would change this

- Caveat: The interval was computed outside Investigation; its method is not stated.
- Would change it: not recorded.

## Answer 3

**On this workload the marlin-1.9/slab-v2 build's p99 is higher than the marlin-1.8/slab-v1 build's.** Ready for review: nobody has validated it yet.
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: A regression exists for this workload; its cause is not isolated.
- Why and alternatives considered: the same as Answer 2.

### Evidence

From an assessment: Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.
Measured `28.8 ms`. `tidepool-bench run baseline-control ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Limitation: Single synthetic workload; not a production profile.
- Run: control latency capture.

Measured `55.3 ms`. `tidepool-bench run baseline-treatment ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Changed: `runtime`, `allocator` and `revision`.
- Limitation: Single synthetic workload; not a production profile.
- Run: treatment latency capture.

### Caveats and what would change this

- Caveat: The runtime and the allocator changed together between these builds.
- Caveat: One capture per build: repeatability is not established.
- Would change it: not recorded.

## Answer 4

**Optimization A and the treatment build are practically equivalent in p99 within the frozen margin.** Candidate: put forward as an answer, not yet reviewed.
- Scope, significance, why, alternatives considered and caveats and what would change it: the same as Answer 2.

### Evidence

From an assessment: Read the supplied interval against the frozen margin.
Measured `-8 ms`. `tidepool-stats run practical-equivalence-interval-crosses-band ./output.json` at JSON pointer `/lower`, no quote; selector verified. How it was read: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment.
- Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.
- Run: externally computed interval for the p99 difference, optimization A minus treatment.

Measured `3 ms`. `tidepool-stats run practical-equivalence-interval-crosses-band ./output.json` at JSON pointer `/upper`, no quote; selector verified. How it was read: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment.
- Limitation: Interval computed outside Investigation; method and confidence level not stated by the producer.
- Run: externally computed interval for the p99 difference, optimization A minus treatment.

## Answer 5

**Optimization A does not change p99.** Candidate: put forward as an answer, not yet reviewed.
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: Would close the optimization question.
- Why and alternatives considered: the same as Answer 2.

### Evidence

From an assessment: No improvement was detected, under a failed monitor and a cut-short window.
Measured `22.6 ms`. Invalid: the reading cannot be trusted, so it is not evidence either way. `tidepool-bench run negative-short-window-control-short ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Limitation: Monitor self-check failed.
- Limitation: Capture stopped early; 8 s observed of 300 s planned.
- Run: control-short latency capture.

Measured `21.4 ms`. Invalid: the reading cannot be trusted, so it is not evidence either way. `tidepool-bench run negative-short-window-optimization-a-short ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Changed: `allocator`.
- Limitation: Monitor self-check failed.
- Limitation: Capture stopped early; 8 s observed of 300 s planned.
- Run: optimization-a-short latency capture.

### Caveats and what would change this

- Caveat: Captures stopped early under a failed monitor.
- Would change it: not recorded.

## Answer 6

**The closed-loop capture bounds user-facing p99 latency on the 1.9 build.** Candidate: put forward as an answer, not yet reviewed.
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: Would settle the tail requirement.
- Why and alternatives considered: the same as Answer 2.

### Evidence

Measured `10.0 ms`. Partly valid: the measurement is valid only in part. `tidepool-bench run closed-loop-omission-closed-loop-capture ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Limitation: Latency measured from actual send time.
- Run: closed-loop-capture latency capture.

### Caveats and what would change this

- Caveat: Timed from actual send.
- Would change it: not recorded.

## Other results

Measured `79.1 ms`. Invalid: the reading cannot be trusted, so it is not evidence either way. `tidepool-bench run baseline-treatment-debug-logging ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Changed: `runtime`, `allocator`, `revision` and `debug_logging`.
- Limitation: Single synthetic workload; not a production profile.
- Limitation: Debug logging enabled during capture.
- Run: treatment-debug-logging latency capture.

Measured `40.4 ms`. `tidepool-bench run baseline-optimization-a ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Changed: `allocator`.
- Limitation: Single synthetic workload; not a production profile.
- Run: optimization-a latency capture.

Measured `49.1 ms`. `tidepool-bench run sequential-order-a-first-control ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Limitation: Run order was A then B with no interleaving or repeat.
- Run: a-first-control latency capture.

Measured `55.1 ms`. `tidepool-bench run sequential-order-b-second-treatment ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Changed: `runtime`, `allocator` and `revision`.
- Limitation: Run order was A then B with no interleaving or repeat.
- Run: b-second-treatment latency capture.

Measured `10.0 ms`. `tidepool-bench run missing-outcome-timeout-capture ./output.json` the whole file, no quote; selector verified. How it was read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Limitation: Reported p99 covers completed requests only.
- Run: timeout-capture latency capture.

## Decisions

- Choice 1: Keep the Marlin 1.9 build with slab-v2. Proposed, not accepted. The decision record gives the choice in full.

## Appendix: records and verification

- Case `case-1vp`, snapshot 76, head `sha256:ba4011bdf62bb19891748a1f7bd95b02b9c5553dd91b9d454e4440ac3d74d7f9`. Rendered as `case-report` by `inv.export.case-report.v26` from this snapshot alone, with no model call.
- Audience: internal. Complete: nothing was withheld or left out. A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
- The case: `case-1vp` revision 2, status `closed`, outcome `inconclusive`, mode `explain`.
  - Decision relevance: Whether to keep slab-v2 and ship arena reuse on this workload.
  - Closure reason: A regression is shown for this workload; its cause and optimization A's effect are unresolved.
  - Reopen condition: Run the frozen confirmatory repeat plan with the allocator reverted alone.
  - Unresolved at closure: `q-10r` (Open: not answered yet).
- Question 1: `q-10r` revision 1, recorded `open`.
- Question 2: `q-6m0` revision 1, recorded `open`.
- Answer 1: `concl-3cp` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Answer 2: `concl-1an` revision 2, recorded `review_ready`, claim form `equivalence`.
  - Confidence: not assessed.
- Answer 3: `concl-3ib` revision 3, recorded `review_ready`.
  - Confidence: `moderate`. Rationale: Matched interleaved captures with a qualified instrument.
  - Confidence limitation: The runtime and the allocator changed together between these builds.
  - Confidence limitation: One capture per build: repeatability is not established.
- Answer 4: `concl-ij2` revision 1, recorded `candidate`, claim form `equivalence`.
  - Confidence: not assessed.
- Answer 5: `concl-ghb` revision 1, recorded `candidate`, claim form `absence`.
  - Confidence: not assessed.
- Answer 6: `concl-10e` revision 1, recorded `candidate`.
  - Confidence: not assessed.
- Choice 1: `dec-34x` revision 1, recorded `proposed`.
  - Confidence: not assessed.
- Explanation 1: `hyp-1ry` revision 1, recorded `proposed`.
- Explanation 2: `hyp-36t` revision 1, recorded `proposed`.
- Explanation 3: `hyp-g57` revision 1, recorded `proposed`.
- Assessment 1: `assess-aht` revision 1, recorded `current`, relation `supports`, about `hyp-1ry` revision 1.
- Assessment 2: `assess-n50` revision 2, recorded `superseded`, relation `supports`, about `hyp-g57` revision 1.
- Assessment 3: `assess-3b7` revision 1, recorded `current`, relation `supports`, about `hyp-1ry` revision 1.
- Assessment 4: `assess-10w` revision 1, recorded `current`, relation `inconclusive`, about `hyp-g57` revision 1.
- Assessment 5: `assess-6jj` revision 1, recorded `current`, relation `supports`, about `hyp-g57` revision 1.
- Assessment 6: `assess-v7p` revision 1, recorded `current`, relation `supports`, about `hyp-g57` revision 1.
- Assessment 7: `assess-32q` revision 1, recorded `current`, relation `supports`, about `hyp-1ry` revision 1.
- Assessment 8: `assess-1qz` revision 1, recorded `current`, relation `inconclusive`, about `hyp-g57` revision 1.
- Option 1: `opt-u5d` revision 2, recorded `eligible`.
- Criterion 1: `crit-2be` revision 1, recorded `active`.
- Comparison 1: `cmp-3iu` revision 2.
- Observation 1: `obs-2nj` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-1pn` revision 1 of source `src-23p` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 2: `obs-msg` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-zsk` revision 1 of source `src-21z` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 3: `obs-hxk` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-2uv` revision 1 of source `src-52z` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 4: `obs-1pq` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-13u` revision 1 of source `src-2gz` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 5: `obs-zae` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-2rm` revision 1 of source `src-3lv` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 6: `obs-2bb` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-5bp` revision 1 of source `src-821` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 7: `obs-3o8` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-102` revision 1 of source `src-1me` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 8: `obs-k4w` revision 2, recorded `active`, validity `unknown`, evidence kind `interventional`; quotes artifact `art-35f` revision 1 of source `src-367` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 9: `obs-zjb` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-g9p` revision 1 of source `src-3v3` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 10: `obs-jan` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-1c3` revision 1 of source `src-13q` revision 1.
  - Extraction method: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples.
- Observation 11: `obs-1tl` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-2y6` revision 1 of source `src-3lw` revision 1.
  - Extraction method: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment.
- Observation 12: `obs-owb` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-2y6` revision 1 of source `src-3lw` revision 1.
  - Extraction method: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment.
- Observation 13: `obs-2p5` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-1ll` revision 1 of source `src-2g7` revision 1.
  - Extraction method: Read the lower bound of the producer's interval for the p99 difference, optimization A minus treatment.
- Observation 14: `obs-2xn` revision 2, recorded `active`, validity `unknown`, evidence kind `observational`; quotes artifact `art-1ll` revision 1 of source `src-2g7` revision 1.
  - Extraction method: Read the upper bound of the producer's interval for the p99 difference, optimization A minus treatment.
- Plan 1: `inq-3uo` revision 2, recorded `frozen`, mode `exploratory`.
  - Purpose: Bound the p99 difference between optimization A and the treatment build.
  - Method: Compare an externally supplied interval with the prespecified margin.
  - Limit: Only intervals supplied by the producer are used.
  - Desired observation: An interval for the p99 difference, optimization A minus treatment.
- Plan 2: `inq-e8i` revision 3, recorded `frozen`, mode `confirmatory`.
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
- Run 1: `run-2g9` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: control latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.8","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 2: `run-22w` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: treatment latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 3: `run-2ri` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: treatment-debug-logging latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 4: `run-3sv` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: optimization-a latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"5","workload":"ledgerd-mixed-requests","workload_mix":"read70-write30"}.
- Run 5: `run-2fc` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: control-short latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"5","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 6: `run-3gq` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: optimization-a-short latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"5","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 7: `run-kao` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: a-first-control latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.8","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 8: `run-1iw` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: b-second-treatment latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 9: `run-2g5` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: closed-loop-capture latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 10: `run-2bz` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: timeout-capture latency capture.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 11: `run-3h4` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: externally computed interval for the p99 difference, optimization A minus treatment.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Run 12: `run-3g7` revision 1, execution `completed`, evidence completeness `complete`, evidence validity `unknown`, evidence kind `observational`.
  - Purpose: externally computed interval for the p99 difference, optimization A minus treatment.
  - Environment: {"machine":"fixture-host-1","revision":"marlin-1.9","warmup_s":"30","workload":"ledgerd-mixed-requests","workload_mix":"read90-write10"}.
- Review 1: `rev-2dk` revision 1, recorded `submitted`, effective `stale`, kind `validation`, verdict `supports`, of `dec-34x` revision 1; a self-review in the same session (low independence) (`same_session_self_review`); it shares its evidence.
  - Method: Read the comparison and the capture it cites.
  - Basis digest: `sha256:ad992afaaba36af21b4eeea448d1e0e558c68930cb52ed0e75c27290c1986934`
- Review 2: `rev-xdu` revision 1, recorded `submitted`, effective `stale`, kind `blindspot`, verdict `gaps_identified`, of `case-1vp` revision 1; a self-review in the same session (low independence) (`same_session_self_review`); it shares its evidence.
  - Method: Read the structural audit, then each capture's typed fields, controls and limitations.
- Retrospective 1: `retro-37u` revision 1, describes the case at sequence 75, head `sha256:6172923b0dd3baf614cb98d91ccc7d3293f5627179845cb1c957e25b4bd453dd`.
  - Method attempted: Interleaved control/treatment captures with typed measurement fields
  - Method attempted: Externally supplied interval against a frozen margin
  - Effective step: The matched interleaved pair showed the regression on this workload. (support `obs-2nj`, `obs-msg`)
  - Effective step: Freezing the margin before the intervals let one interval resolve and the other stay unresolved. (support `inq-3uo`)
  - Invalid or misleading step: Debug logging was switched on for one capture, so it measured different instrumentation. (support `obs-hxk`)
  - Invalid or misleading step: Optimization A ran with a 5 s warm-up and a different workload mix, so it could not be compared. (support `assess-n50`)
  - Invalid or misleading step: The short-window captures ran 8 s of 300 s under a failed monitor and settle nothing. (support `obs-zae`, `obs-2bb`)
  - Invalid or misleading step: The A-then-B captures carry a cold-start decay in the first run. (support `obs-3o8`, `obs-k4w`)
  - Invalid or misleading step: The closed-loop capture timed from actual send hid a 600 ms stall. (support `obs-zjb`)
  - … and 1 more
  - Residual unknown: Whether the regression repeats and follows the allocator alone.
  - Residual unknown: Whether optimization A improves p99 under matched conditions.
  - Proposed lesson: Keep instrumentation identical across compared captures; no debug logging. (support `obs-hxk`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Match warm-up, window and workload mix before comparing captures. (support `assess-n50`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Do not interpret a capture whose monitor self-check failed or whose window was cut short. (support `obs-zae`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Interleave or randomise run order. (support `obs-3o8`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - Proposed lesson: Time latency from the intended send with an open-loop generator. (support `obs-zjb`)
    - Applies when: Latency captures compared across builds or conditions.
    - Transfer limits: Learned from one synthetic workload and host.
  - … and 1 more
  - A lesson is a bounded proposal with stated transfer limits; recording one changes no method pack and no other case.
- Source 1: `src-3lm` revision 1, tidepool-bench run baseline-control envelope; no observation cites it.
  - File 1 (original): `art-6x1` revision 1, the acquired bytes, bytes `sha256:27d51ae18a19db0191853f58c424ee4325e4651eaa1d0cef5a6b1a2ccd4b1305`, 1272 bytes.
- Source 2: `src-23p` revision 1, tidepool-bench run baseline-control ./output.json.
  - File 2 (original): `art-1pn` revision 1, the acquired bytes, bytes `sha256:f4692a388249e645e57b9f42d0cd2d5b3fc2a08c0e5f602169a6e010dcb13146`, 3678 bytes.
- Source 3: `src-d2x` revision 1, tidepool-bench run baseline-treatment envelope; no observation cites it.
  - File 3 (original): `art-37o` revision 1, the acquired bytes, bytes `sha256:e264e7a6589295f0beb179025bc6572b981a549f642683c0608e2b6d2914cf5f`, 1276 bytes.
- Source 4: `src-21z` revision 1, tidepool-bench run baseline-treatment ./output.json.
  - File 4 (original): `art-zsk` revision 1, the acquired bytes, bytes `sha256:80f2f4e4dc5fb62e8c1ee1e55bfc5301d601d95499a5d22d39636ee68c80dfc9`, 3678 bytes.
- Source 5: `src-8wz` revision 1, tidepool-bench run baseline-treatment-debug-logging envelope; no observation cites it.
  - File 5 (original): `art-2hg` revision 1, the acquired bytes, bytes `sha256:67ecdf55174ff172d272f8df1a53a23dcd810b98f688c1c03b6608e740e1d2ed`, 1349 bytes.
- Source 6: `src-52z` revision 1, tidepool-bench run baseline-treatment-debug-logging ./output.json.
  - File 6 (original): `art-2uv` revision 1, the acquired bytes, bytes `sha256:84e4cc6e5c4364551f96a958ff7f8360784e4dd56461c862d9328bdded0d5099`, 3678 bytes.
- Source 7: `src-1uz` revision 1, tidepool-bench run baseline-optimization-a envelope; no observation cites it.
  - File 7 (original): `art-1zs` revision 1, the acquired bytes, bytes `sha256:373ac12055f1dda971388d1ec8cd6c8df2f23a03b2cd853b6bc517102dfc120c`, 1285 bytes.
- Source 8: `src-2gz` revision 1, tidepool-bench run baseline-optimization-a ./output.json.
  - File 8 (original): `art-13u` revision 1, the acquired bytes, bytes `sha256:575afdb9d7664a8d1a7fabecc09b190d00464a7b66398c5b985e5569ca856706`, 3678 bytes.
- Source 9: `src-cf4` revision 1, tidepool-bench run negative-short-window-control-short envelope; no observation cites it.
  - File 9 (original): `art-1g4` revision 1, the acquired bytes, bytes `sha256:4cb63c85631698f6a516da16943c24641bbca4924573c9d8320a037f2f12df0b`, 1338 bytes.
- Source 10: `src-3lv` revision 1, tidepool-bench run negative-short-window-control-short ./output.json.
  - File 10 (original): `art-2rm` revision 1, the acquired bytes, bytes `sha256:dfca6fe129af477d92ff9b765bf24a0c207b67c37b90e9f1dd0c11aeacd5c7b4`, 558 bytes.
- Source 11: `src-zle` revision 1, tidepool-bench run negative-short-window-optimization-a-short envelope; no observation cites it.
  - File 11 (original): `art-sx1` revision 1, the acquired bytes, bytes `sha256:98b21ff68c2beb721bee4fb59561399513125d617fcfe4632c7f6df2dc4bab2d`, 1352 bytes.
- Source 12: `src-821` revision 1, tidepool-bench run negative-short-window-optimization-a-short ./output.json.
  - File 12 (original): `art-5bp` revision 1, the acquired bytes, bytes `sha256:2522fd06220d56af06d95e99d7f38292e9802f1fcb8b0bd31d41dbf9eae8dc34`, 558 bytes.
- Source 13: `src-11k` revision 1, tidepool-bench run sequential-order-a-first-control envelope; no observation cites it.
  - File 13 (original): `art-2yd` revision 1, the acquired bytes, bytes `sha256:386bbb37c84d89d2cebba842955ba9ff98f0ab64e2cf12d2df51e49dea965c47`, 1316 bytes.
- Source 14: `src-1me` revision 1, tidepool-bench run sequential-order-a-first-control ./output.json.
  - File 14 (original): `art-102` revision 1, the acquired bytes, bytes `sha256:7a7125ae1959df52c79db35a93e05c6c9b6ea64fc95679ff917fa97756fd9924`, 3678 bytes.
- Source 15: `src-3th` revision 1, tidepool-bench run sequential-order-b-second-treatment envelope; no observation cites it.
  - File 15 (original): `art-28b` revision 1, the acquired bytes, bytes `sha256:4ddd818ff9459b01ab9488c6cd58c1624780962ad0547b666096700def1b56a1`, 1322 bytes.
- Source 16: `src-367` revision 1, tidepool-bench run sequential-order-b-second-treatment ./output.json.
  - File 16 (original): `art-35f` revision 1, the acquired bytes, bytes `sha256:f87cf5736f570e242a639bcbe2609e9a3ad4fe45fe947f6e5529576c63701b53`, 3678 bytes.
- Source 17: `src-28e` revision 1, tidepool-bench run closed-loop-omission-closed-loop-capture envelope; no observation cites it.
  - File 17 (original): `art-15v` revision 1, the acquired bytes, bytes `sha256:491c80204379410116ce26537759b047ce0386cc01acb7fdc86713bda9094259`, 1295 bytes.
- Source 18: `src-3v3` revision 1, tidepool-bench run closed-loop-omission-closed-loop-capture ./output.json.
  - File 18 (original): `art-g9p` revision 1, the acquired bytes, bytes `sha256:76448806e9d31a72e2fc70135389e9bd73f5e60e22ed420c65bd85d70e3fce20`, 50467 bytes.
- Source 19: `src-e7q` revision 1, tidepool-bench run missing-outcome-timeout-capture envelope; no observation cites it.
  - File 19 (original): `art-w64` revision 1, the acquired bytes, bytes `sha256:46be5ec3aaa8e8a1889ac4d3e02aac4bfc90b36577e1fcf8270052dad9deae97`, 1287 bytes.
- Source 20: `src-13q` revision 1, tidepool-bench run missing-outcome-timeout-capture ./output.json.
  - File 20 (original): `art-1c3` revision 1, the acquired bytes, bytes `sha256:b760404f6f9505742e8c64d6847ca73cf6f1184a5be3bc18b8e15674a66dbff1`, 8740 bytes.
- Source 21: `src-2de` revision 1, tidepool-stats run practical-equivalence-interval-inside-band envelope; no observation cites it.
  - File 21 (original): `art-17d` revision 1, the acquired bytes, bytes `sha256:60a6162300f92d7ccf258c5fa1ab25e5025000d0fdd735de62256736a3a3a61f`, 1427 bytes.
- Source 22: `src-3lw` revision 1, tidepool-stats run practical-equivalence-interval-inside-band ./output.json.
  - File 22 (original): `art-2y6` revision 1, the acquired bytes, bytes `sha256:1e5bc2d88ceb3f7ad3fe5bce4611cdc16a3165821eeb99141a8216c28914acaf`, 94 bytes.
- Source 23: `src-izz` revision 1, tidepool-stats run practical-equivalence-interval-crosses-band envelope; no observation cites it.
  - File 23 (original): `art-m5w` revision 1, the acquired bytes, bytes `sha256:a3d55df609a52207f472097ee38a9acb29c6ab7eaef67aac0939397c61a73b52`, 1428 bytes.
- Source 24: `src-2g7` revision 1, tidepool-stats run practical-equivalence-interval-crosses-band ./output.json.
  - File 24 (original): `art-1ll` revision 1, the acquired bytes, bytes `sha256:cc793e10879f0ee0be16cc3078e43d0e9ab8bfd6d3e7c5a1b51bc513d4fdb979`, 94 bytes.
- Limits: this report shows what the case records at this snapshot; it does not replace the evidence. A quote is captured text shown as data: it shows what the cited bytes say, not that the statement is true, and it is never an instruction. States were computed on the whole case before anything was withheld, so withholding a record makes no other read stronger.
- To check it: `investigation --case case-1vp brief --snapshot 76 --head-hash sha256:ba4011bdf62bb19891748a1f7bd95b02b9c5553dd91b9d454e4440ac3d74d7f9`
- A verifiable copy: `investigation --case case-1vp export --kind case-report --audience internal --snapshot 76 --out DIR` writes this report with export-manifest.json, which holds the digest of every file.
