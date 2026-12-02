# Ledgerd p99 after the Marlin 1.9 upgrade

**Draft.** The case is open; what follows may change.

- Objective: Decide whether the allocator change regressed p99 and whether optimization A improves it.

## Finding 1

**The slab-v2 allocator change causes the p99 regression.** Candidate: put forward as an answer, not yet reviewed.
- Answers: After the Marlin runtime upgrade from 1.8 to 1.9, did the change to the Ledgerd allocator cause a p99 latency…
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: Would justify reverting the allocator.

### Why

- Confirmed explanation: The slab-v2 allocator change raises Ledgerd p99 on this workload. Role: trigger.
- Reasoning: Interleaved captures with matched conditions show the 1.9 build's p99 above the 1.8 build's.
- Reasoning: Run B's p99 is above run A's.

### Measurements

| Run | Changed | Value | Validity | Window |
|---|---|---|---|---|
| control latency capture | nothing (baseline) | `28.8 ms` | valid | 300 samples in 120 s |
| treatment latency capture | `runtime`, `allocator`, `revision` | `55.3 ms` | valid | 300 samples in 120 s |

- How read: Producer-reported nearest-rank p99 of the retained capture, checked against the retained samples. `tidepool-bench run baseline-control ./output.json` and `tidepool-bench run baseline-treatment ./output.json`, the whole file; selectors verified.
- Limitation: Single synthetic workload; not a production profile.

### Alternatives considered

A Marlin 1.9 change other than the allocator raises p99 on this workload. **Not addressed:** it explains the same question, and the answer does not weigh it. No assessment counts against it.

Optimization A (arena reuse) lowers p99 by a decision-relevant amount on the 1.9 build. **Not addressed:** it explains the same question, and the answer does not weigh it. No assessment counts against it.

### Reproduce

- Environment: fixture-host-1, ledgerd-mixed-requests, read90-write10, 30 s warm-up; `marlin-1.8` for the control, `marlin-1.9` for the treatment.
- Commands: `tidepool-bench run baseline-control`, `tidepool-bench run baseline-treatment`.
- Plan: Three interleaved repeat pairs, then the allocator alone reverted on marlin-1.9. Controls: Same workload and read90-write10 mix; 30 s warm-up and 120 s window; open-loop load timed from intended send; debug logging off and monitor self-check passing; at least 299 samples per capture; interleaved order.

### Uncertainty and what would change this

- Caveat: The runtime and the allocator changed together between these builds.
- Caveat: One capture per build: repeatability is not established.
- Would change it: The p99 gap does not appear in comparable interleaved captures.

## Finding 2

[Same shape. Its measurements are the two bounds of the producer's interval, `-2 ms` and `3 ms`.]

…

## Finding 5

**Optimization A does not change p99.** Candidate: put forward as an answer, not yet reviewed.
- Scope: ledgerd-mixed-requests, read90-write10, open-loop steady load on fixture-host-1, one interleaved capture per build. Significance: Would close the optimization question.
- Why and alternatives considered: the same as Finding 2.

### Measurements

| Run | Changed | Value | Validity | Window |
|---|---|---|---|---|
| control-short latency capture | nothing (baseline) | `22.6 ms` | **invalid** | 40 samples in 8 s |
| optimization-a-short latency capture | `allocator` | `21.4 ms` | **invalid** | 40 samples in 8 s |

**Neither measurement is evidence for or against this finding.** Both are invalid: the monitor self-check failed and the captures stopped early (8 s observed of 300 s planned). The finding rests on nothing valid.

### Uncertainty and what would change this

- Caveat: Captures stopped early under a failed monitor.
- Would change it: not recorded.

## Runs that are not evidence

Invalid, failed, crashed and incomplete runs. None of them supports or counts against any finding.

- treatment-debug-logging latency capture: `79.1 ms`, invalid. Debug logging was enabled during the capture. Changed: `runtime`, `allocator`, `revision` and `debug_logging`.
- control-short and optimization-a-short latency captures: invalid. The monitor self-check failed; 8 s observed of 300 s planned. Cited by Finding 5.

## Other measurements

Valid measurements that no finding uses.

- optimization-a latency capture: `40.4 ms`. Changed: `allocator`.
- a-first-control and b-second-treatment latency captures: `49.1 ms` and `55.1 ms`. Run order was A then B, with no interleaving or repeat.
- timeout-capture latency capture: `10.0 ms`. The reported p99 covers completed requests only.

## Decisions

- Choice 1: Keep the Marlin 1.9 build with slab-v2. Proposed, not accepted. The decision record gives the choice in full.

## Open questions

- After the Marlin runtime upgrade from 1.8 to 1.9, did the change to the Ledgerd allocator cause a p99 latency… Open: not answered yet.
- Which monitor health and window conditions must hold before a capture is interpreted? Open: not answered yet.

## Appendix: records and verification

[As in the case report: snapshot and head, renderer `inv.export.analysis-report.v6`, audience, the labelled records with IDs, plans and runs with every typed measurement field, sources and digests, limits, and the `brief --snapshot --head-hash` command.]

---

Sample notes (not part of the report):

- Built with `investigation demo DIR --scenario performance` (fixture `scenario-b`). This is the `analysis-report` kind in the ADR 0028 shape (bn-3m2y). It reuses the case report's answer blocks: "Finding" for "Answer", "Measurements" for "Evidence", "Uncertainty and what would change this" for "Caveats and what would change this", and a "Reproduce" part.
- Measurements are one table row per run, baseline first. Columns: what the run changed, the value, the effective validity, and the window. The method and the sources are said once under the table, when all rows share them.
- A finding whose measurements are all invalid, failed or incomplete says so in bold under its table: a partial or failed run cannot be mistaken for proof (plan 1.2).
- "Runs that are not evidence" lists every invalid, failed, crashed or incomplete run, cited or not. "Other measurements" lists the valid ones no finding uses.
- Reproduce gives the run environments, the producer commands and the frozen plan's method and controls, once per finding. A part equal to an earlier finding's says "the same as Finding N".
- The draft line is the hook for bn-hs4l's banner, as in the case report.
