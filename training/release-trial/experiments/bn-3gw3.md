# Can readers distinguish the highlighted finding, its evidence and unresolved limits in the case viewer?

**Final.** Case `case-hza`, closed 2026-12-15. Answer `concl-6mt`, validated by a self-review in the same session (`rev-s19`). The full case accompanies the local evidence archive.

## Summary

Readers traced the highlighted result to its measurements and distinguished a resolved objection from a remaining limit (`obs-3h0`, `obs-24m`, `obs-qys`). This rehearsal cannot establish human reading speed or pass the release gate.

**Next step** — Use an unfamiliar case and an independent reader for [the human check](../../human-gate/protocol.md) (bn-2tih). Keep the existing recording workflow.

## Findings

### 1. The highlighted result applies to one workload

`results.txt` lines 1–2 (`obs-3h0`):
```text
On the original Overview, the case-3fq reader got the histogram result but missed the lead's review state and shared-host limit.
On the revised Overview, a fresh reader saw both on the first screen and reached the six-round evidence in four actions including Back and the source conclusion.
```

In Flint case case-3fq, the question covers ten workloads. Flint won all six rounds of the histogram test, both cold and warm. Cold arithmetic and dispatch still lagged behind a competitor. The shared host limits the comparison to paired ratios.

The original guide had a small Candidate label. The reader missed it and had to follow the source to distinguish the highlighted result from a different validated result below. The revised Overview puts the limit and the review state next to the result. The reader saw Candidate, Current and Not yet validated together. The case was active, with 14 conclusions and 10 open questions. The guide's conclusion had no linked question.

The reader expanded **Evidence cited by this conclusion**. They opened the peer wins observation (obs-2ut, the first ten lines of peer-wins-histogram.txt). They chose **Back**, then opened **Source conclusion** (concl-1ha). Those four actions reached the supporting rounds and the proposed quiet-host check. Confidence was not assessed. The list includes seven direct citations. It starts collapsed.

### 2. A closed case can still have a decision that needs review

`results.txt` lines 3–4 (`obs-24m`):
```text
On case-1kb, the first reader saw the 1.63x gain and distinguished a current conclusion from a decision that needs review.
A fresh reader inspected the driver medians and returned to the expanded evidence in four actions. Neither the measurement nor the closure establishes parity with Chez.
```

In case-1kb, preparing text fields on demand made the 4,096-rule scan faster than preparing them all in advance. The reader expanded the guide’s five citations and chose **Inspect exact text**. They opened the observation (obs-1jjp, lines 1–7), then chose **Back**. The list and excerpt stayed open. The reader checked the median time over seven rounds in the driver harness. This was a separate test from the full benchmark. The raw lines are wide. **Wrap lines** keeps them readable on a phone.

The run used a loaded machine. The conclusion (concl-3r3) was validated and current, with no confidence assessment. The decision was previously accepted and now needs review after its basis changed. The case was closed as answered. The original reader found a later review (rev-dxa) reporting the merge. The second reader could not tell from the measured result alone whether the change landed. The review does not clear the shared-machine limit.

### 3. The audit settles the test-ride count only

`results.txt` lines 5–6 (`obs-qys`):
```text
The original two-caveat example showed a resolved badge without the reason or evidence for excluding test rides.
On the revised record, a fresh reader found the audit on line 2 and correctly left Pier B coverage open. The Overview still needed names for the objections.
```

In a constructed case (case-pla), the original objection screen omitted the reason and audit. On the revised page the reader followed the observation to the resolved objection (obj-26d). They opened the audit (obs-1t8) and returned with **Back**. They followed **About** to the conclusion (concl-3d5). They found the open objection (obj-1f1) within eight attempts including one missed click.

The audit excluded 12 test rides and left 80 ordinary rides at Pier A that morning. Pier B was offline. Its objection still calls for an independent count. Each objection links to its subject. Neither link assigns a status to a free-text caveat.

The reader still had to open the conclusion to see which objection was pending. After that reading, the lead checked the final Overview at 960 × 760. It showed the scope and both named objections with separate states. The resolved link opened the reason and the line 2 audit. A stale suggested step still refers to the dispute in general terms.

## What else we considered

The readings support `hyp-ni5`, that links and labels beside the finding help readers follow it (`obs-3h0`).

We ruled out `hyp-2hk`, that a resolved badge alone shows how an objection was settled. The original screen left out the reason and evidence (`obs-qys`).

## Limits

Five agent readings covered two known Flint cases and one constructed case. Different readers saw each version. We asked them to read the first visible screen before exploring, with up to eight actions. We did not time human readers. The Flint pages opened in Overview and did not have submitted reports. This exercise cannot qualify the Report screen or replace independent testing.

## What would change this

Revisit the design if an unfamiliar reader follows a different conclusion or treats the Pier B objection as settled.

## Checks and sources

The lead checked the Flint guide at 390 × 844. Expanding evidence, pressing Tab and Enter and choosing Back restored focus to the same link with the list open. The page fit the width. The open-question list contained ten entries, one with a linked finding still open. The browser regression also checks that the separate disclosure on the conclusion stays closed.

The [viewer fixtures](../../../crates/investigation-view/src/summary.rs) and [navigation tests](../../../crates/investigation-cli/tests/web.rs) exercise these distinctions. See also the [nine-gap review](../../../notes/report-gap-triage.md).

| What the reader sees | What supplies it |
| --- | --- |
| Candidate, Ready for review, Validated or Superseded | The record’s `effective_status.state` |
| Current, Disputed or Needs review on a conclusion | `freshness.effective` |
| Stale synopsis | `synopsis_binding.state` |
| Previously accepted alongside Needs review or Disputed | The decision’s recorded `body.lifecycle` and effective status |
| Confidence or Not assessed | `confidence.level` on the conclusion, with missing values made explicit |
| Quote and selector checks | The observation’s `citation`, `text_quote.state` and `selector.validation`. A checked JSON value can have no quote. |
| Conflicting evidence | The conclusion’s `contradiction_refs` and recorded caveat references where available. A verified quote can contradict a candidate answer. |
| Open or resolved objection | The objection’s status and `subject_ref`. The reason and evidence come from its own resolution fields. |
| Closed and its outcome | Case lifecycle and `brief.case.closure_outcome` |
