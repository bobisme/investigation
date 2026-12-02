# Queue architecture choice

Objective: Choose a queue for the synthetic application. Why it matters: Select a maintainable queue with recoverable acknowledged jobs.

**Draft: no accepted choice.** 6 steps stand between this and a final decision:
1. Both proposals need review: the recovery limit changed from at most 300 seconds to at most 60 seconds after they were made.
2. A hard criterion is unknown for every option: No acknowledged job is lost. An unknown result is not a pass.
3. Neither proposal is accepted.
4. 2 questions are still open.
5. No retrospective is recorded.
6. The case is not closed.

Next step: compare the options again against the 60-second recovery limit. `investigation --case case-2ro next` prints the command.

## Choice 1

**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted. Needs review: the recovery limit changed after it was proposed. Not reviewed.
- Answers: Which queue design should the application use?
- Trade-off: The benchmark suggests higher enqueue latency; costs are estimates.
- Consequence: Retain the existing database queue pending the hard-condition check.
- Expected outcome: A maintainable queue for the stated workload. Check when: After an independent failure test.

### Why

The proposal records no reason beyond its trade-off. It names both hard criteria as conditions to verify:
- Recovery time after acknowledged enqueue: Reassess 110 seconds against the stricter 60-second limit.
- No acknowledged job is lost: Independently verify no acknowledged job is lost.

### Evidence

110 seconds. `recovery-tests.json` at `/results/database_queue/recovery_p95/value`, selector verified, no quote. How read: Read recovery_p95.value from retained synthetic trial JSON.
- Limitation: This value is a p95; the observation schema does not separately attest that statistic.
- Quality: 30 synthetic trials.

### Options considered

All three options are eligible: nothing recorded rules any of them out.

| Option | Recovery time after acknowledged enqueue (hard, at most 60 seconds) | No acknowledged job is lost (hard) | Enqueue latency (small synthetic benchmark) (soft, weight 2) | Operational cost estimate (soft) | Team implementation effort (soft, weight 3) |
|---|---|---|---|---|---|
| **Retain database-backed queue (do-nothing baseline)**, chosen | meets: 110 seconds against the old limit of 300; needs review | unknown | partly meets: 42 ms | unknown | unknown |
| Adopt managed queue | unknown; needs review | unknown | partly meets: 35 ms | unknown | unknown |
| Run dedicated broker | unknown; needs review | unknown | partly meets: 31 ms | unknown | unknown |

- Recovery, Adopt managed queue: managed queue lacks the required recovery measurement.
- Recovery, Run dedicated broker: dedicated broker lacks the required recovery measurement.
- Job loss, Retain database-backed queue (do-nothing baseline): Independent verification of loss is missing.
- Job loss, Adopt managed queue and Run dedicated broker: The full failure model is not independently established.
- Latency: p99 of 12 samples, read from `benchmark-samples.json`. Twelve samples do not establish production p99.

### Caveats and what would change this

- Would change it: A peak-traffic cost measurement favors the managed queue.
- It assumes: Traffic stays below 2500000 jobs per day. Unassessed. If not: The estimated cost ordering may change above this level.
- Reopen when: Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day.
- A challenge to the earlier decision found gaps: The alternatives were never tested under the failure model the recovery trial used. The traffic assumption behind the cost ordering is untested. The stated effort weight has no range, so it stays out of any score.

## Choice 2

**Retain database-backed queue (do-nothing baseline).** Proposed, not accepted. Needs review: the same cause. Reviewed once (supports), in a separate session.
- The same as Choice 1, except: it names no conditions to verify, and it cites the old recovery comparison of the chosen option, which Choice 1 does not: 110 seconds is below the 300-second threshold.
- Reviewer's caveats: No independent proof of zero job loss. Cost and peak traffic remain uncertain.

## Earlier decisions

- Retain database-backed queue (do-nothing baseline): accepted on two conditions, then replaced by Choice 1. Reason: Recovery requirement changed; preserve the original decision.

## Open questions

- Which queue design should the application use? No choice is accepted.
- How fast do the alternatives recover under the trial's failure model? High importance. Raised by the challenge.

## Appendix: records and verification

- Case `case-2ro`, snapshot 45, head `sha256:628fb38d8aa0f96b5f1f38400bc7a4aa32547e13548a3bf0b918eb5897a7a8ed`. Rendered by `inv.export.decision-record.v5` from this snapshot alone, with no model call.
- Audience: internal. Nothing was withheld.
- Questions: `q-36o` r1 and `q-2q4` r1, both open.
- Choice 1 `dec-1rp` r1: proposed, needs review because `crit-1gb` changed to r2. Supersedes `dec-3t5` r2. No review.
- Choice 2 `dec-270` r1: proposed, needs review because `crit-1gb` changed to r2. Review `rev-3kw` r1 (verdict supports; fresh context; whether it saw the proposal is not recorded; counted as low independence), also needs review.
- Earlier: `dec-3t5` r3, superseded by `dec-1rp`; accepted at sequence 42 with review `rev-mrw` r1 (supports) and hard conditions on `crit-1gb` r1 and `crit-yz1` r1. Challenge `rev-171` r1: blindspot review of `dec-3t5` r2, verdict gaps identified, audited snapshot 42; 6 findings accepted; new question `q-2q4`.
- Options: `opt-z96` r2 (chosen), `opt-2gd` r2, `opt-21n` r2, all eligible: Plausible candidate for the stated application.
- Criteria: hard `crit-1gb` r2 (at most 60 seconds; r1 was at most 300 seconds; change: Stricter synthetic recovery requirement) and `crit-yz1` r1 (Zero acknowledged jobs lost under the specified failure model); soft `crit-13v` r1 (weight 2, ranged 60 to 20 ms), `crit-1rq` r1 (USD/month, no weight) and `crit-2un` r1 (weight 3, stated by synthetic planning interview). Retired: `crit-379` r2, Temporary hard requirement.
- Comparisons: recovery `cmp-1h3`, `cmp-1nn`, `cmp-3n6` (need review); job loss `cmp-3v0`, `cmp-23r`, `cmp-2p8`; latency `cmp-3l6`, `cmp-25t`, `cmp-cjw`; cost `cmp-3vy`, `cmp-ud3`, `cmp-2o8` (Traffic and cost are estimates; Production cost is not measured); effort `cmp-18x`, `cmp-m4g`, `cmp-3rm` (Team-effort figures are unverified estimates). All r1.
- Evidence: `obs-1od` r1 (JSON pointer into `art-2bd` r1, from `src-pm9` r1 `recovery-tests.json`); `obs-2b1`, `obs-337`, `obs-357` r1 (JSON pointers into `art-7eh` r1, from `src-234` r1 `benchmark-samples.json`). All valid. Assumption `asm-cia` r1, material, unassessed.
- Retrospective: none recorded.
- Limits: a decision records a choice; accepting it never makes it a validated finding. This report computes no score and no ranking; an unknown cell is not a pass. States were computed on the whole case before anything was withheld.
- To check it: `investigation --case case-2ro brief --snapshot 45 --head-hash sha256:628fb38d8aa0f96b5f1f38400bc7a4aa32547e13548a3bf0b918eb5897a7a8ed`

---

Sample notes (not part of the report):

- Built with `investigation demo DIR --scenario choice` (fixture `scenario-c`, 45 transactions). This is the `decision-record` kind in the same shape (bn-3m2y); no line needs bn-1amh.
- Two proposals are current and choose the same option. Each gets its own block, the most recent first, and fields equal to Choice 1's are said to be the same.
- The table keeps one cell per option and criterion, in a few words. Today's export prints 3 rows of 5 cells, each with its outcome, value and record ID; the reasons for unknown cells now sit under the table, one line per reason that differs.
- "Needs review" on a recovery cell is the comparison's effective state: `crit-1gb` was revised. The report does not say that 110 seconds fails the 60-second limit, because no comparison records that; it quotes the condition `dec-1rp` names.
- Banner item 2 comes from the gap rule `criterion.hard_unmeasured`, which the challenge `rev-171` accepted for both hard criteria. For recovery time, the database queue's cell (110 s) is out of date rather than unknown, so this sample lists only the job-loss criterion, and item 1 covers recovery.
