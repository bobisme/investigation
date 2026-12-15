# Can agents deliver a report from help alone, and which parts can they reuse?

**Final.** Case `case-3i5`, closed 2026-12-15. Answer `concl-2lk`, validated by a self-review in the same session (`rev-2fd`). The full case accompanies the local archive.

## Summary

Four agents given CLI help and the same short log closed their cases and submitted checked reports when asked (`obs-35q`). Flint’s usual handoff can finish with a brief alone (`obs-zrl`). These readings do not measure routine adoption or prove a time saving.

**What to do next** — Offer an editable report when the case closes. Keep the author responsible for the finding and its scope. Use the brief when another investigator will continue the work.

## Findings

### 1. A saved brief can satisfy Flint’s handoff instructions

`field.txt` lines 1–2 (`obs-zrl`):
```text
Flint had 24 closed cases with no submitted report. The next command offered a draft on 23 and a reopen on one.
Flint's handoff instructions ask for a case ID, a saved brief and a disposition. The original batch close pointed to a brief.
```

A brief captures the case state for a successor. A submitted report is the written account a reader can open in the viewer. Flint asks the agent to run `next` before choosing a disposition. The separate report step appears after closing. In particular the original batch receipt still suggested another batch or a brief.

At the read-only check on December 15, one closed case needed reopening before any report. One active case had a report. This count cannot tell us whether someone delivered an explanation in chat or a separate file. It does not tell us why any one agent stopped.

### 2. Agents can finish when asked for a report

`field.txt` lines 3–4 (`obs-35q`):
```text
Both original readers closed the case and submitted final reports. One corrected a review caveat in a second revision.
Both subsequent readers closed the case and submitted final reports. One used the starter and corrected a missing rival reference. The other chose a standard draft.
```

Each agent identified job 41 waiting for the callback with connection 7 checked out. The reports left the reason for the delay unresolved. We checked the four report records and their matching case states. All four relied on disclosed self-review.

| Build | Agent | Shell turns | CLI calls | Nonzero exits | Elapsed seconds | Submitted revisions |
| --- | --- | ---: | ---: | ---: | ---: | ---: |
| Original | Luna | 23 | 42 | 6 | 155 | 1 |
| Original | Sol | 11 | 31 | 1 | 58 | 2 |
| Candidate | Luna | 18 | 34 | 3 | 196 | 1 |
| Candidate | Sol | 9 | 25 | 1 | 68 | 1 |

The original Luna session had four input failures and two refusals of unfinished report text. It exceeded the requested 40-call limit by two calls. Original Sol used a second submission to clear a warning about a paraphrased review caveat. Both Sol sessions initially tried reading a source without a selector.

Candidate Luna used the starter. A batch input failed, then the checker and submission both refused a missing rival reference. After correction the submission passed. We subsequently made the instruction to keep each rival’s ID beside its state explicit. Candidate Sol used the standard draft. Neither elapsed time nor call counts isolate the effect of this option.

### 3. Agents can keep exact passages in place

`field.txt` lines 5–6 (`obs-15q`):
```text
On the same 23 eligible cases, starters put 39 exact excerpts in place across 17 cases. Standard drafts kept those excerpts in author notes.
The starter placed 44 lines of limits or reversal conditions in the editable text across 20 cases. One case can contribute several lines.
```

We compared the two draft modes on the same 23 eligible cases. We counted exact text blocks outside author notes and list items under Limits and What would change this. A standard draft places these in author notes. The starter moves selected content into the editable report. For the case shown in the design review it placed two exact excerpts and five lines of limits or change conditions.

The author can cut a quotation that does not support a finding. They must still write the summary and findings, explain alternatives, check the scope and remove the author notes. The untouched starter fails the check. A submission runs that check before it records the text.

## What else we considered

The instructions and receipts support `hyp-opn`, a gap between routine handoff and the separate report path (`obs-zrl`).

We ruled out `hyp-16k`, that a first-time agent cannot submit a valid report from help alone. All four did so when asked (`obs-35q`).

## Limits

The known pool example takes four lines. Each session started with the same explicit assignment and a fresh directory. A different agent read each build. The original build ran first. The candidate used a debug build and the original used a release build. Shell turns came from reader accounts. We counted invocations and timed the first through last CLI call using a wrapper. Some agents exported the report or inspected it again. These are observations on four sessions.

## What would change this

Reconsider the starter if a matched run shows it drops a material limit or increases revisions. Check uptake in subsequent handoffs before changing any default.

## Method

The baseline was main at `4a0a9764`. The follow-up sessions used an intermediate build with the new close receipt and starter, before final wording and conservative reuse checks. The field comparison used the more conservative version. Neither run edited Flint casework. The paired hosted evaluation in bn-2oq3 uses separate models, prompts and budgets. This exercise makes no release claim.
