# Walkthrough C: an architecture choice

Scenario C of plan §17.3 is an evaluative case: choose between (A) a
database-backed queue, (B) a managed queue and (C) a dedicated broker for one
known application. No option is best everywhere, so the case records options,
criteria and every option-by-criterion cell, and its decision is conditional.
This walkthrough reads the worked case that `demo` builds. See the
[index](README.md) for how the commands are run and checked.

The same binary and operation catalog handle all four walkthroughs; only
optional method cards change. The general `criteria`, `compare`,
`sensitivity` and `premortem` cards apply here. The optional
[`decision-analysis`](../../methods/decision-analysis.toml) pack adds a policy
that `decision.accept` needs a reopen trigger.

## Build the case

```sh
investigation demo ./demo-case --scenario choice
```

```text
demo  choice  <WORKSPACE>
fixture  fixtures/vault-goldens/scenario-c  replayed 45 transactions  seed 0x5eed0c17
case  case-2ro
open step  The superseding decision after the changed hard threshold awaits the retrospective and case closure; unknown comparison cells stay unknown.
...
```

## Read the handoff first

```sh
investigation --workspace ./demo-case brief --level compact
```

```text
case-2ro  active / needs_review  snapshot 45  level compact
title [authored_data]: "Queue architecture choice"
...
mode evaluate
...
outcomes  shown 3
dec-1rp  proposed / needs_review  trust untrusted_external  revision 1  title [authored_data]: "Retain database-backed queue (do-nothing baseline)"
...
dec-3t5  superseded / needs_review  trust untrusted_external  revision 3  title [authored_data]: "Retain database-backed queue (do-nothing baseline)"
...
```

The case is in `evaluate` mode. The first decision was accepted, and later
superseded. Neither it nor its replacement reads as "accepted and current":
both show `needs_review`. The rest of this walkthrough shows why.

## Steps 1 and 2: options, a baseline, and criteria

The three options include "retain the database-backed queue" as the explicit
do-nothing baseline. Two criteria are hard requirements and three are softer
preferences: operational cost, enqueue latency and team effort. A hard
criterion is a pass-or-fail gate, not a weight:

```sh
investigation --workspace ./demo-case show crit-1gb --depth full
```

```text
crit-1gb  active / current  trust unknown  revision 2  depth full
title [authored_data]: "Recovery time after acknowledged enqueue"
...
body.change_reason [authored_data]: "Stricter synthetic recovery requirement"
body.kind  hard
...
body.material_change  true
...
body.threshold.operator  at_most
body.threshold.value.decimal  60
body.threshold.value.unit  seconds
...
```

This is revision 2. Revision 1 allowed 300 seconds; after the first decision
was accepted, the threshold changed to 60 seconds. That change is the
adversarial variant of this scenario.

## Step 3: every cell, and unknown stays unknown

The decision record export puts the choice first, then a table of each
option against each criterion under "Options considered". It computes no
score and no ranking:

```sh
investigation --workspace ./demo-case export --kind decision-record --audience internal
```

```text
exported  decision-record  complete  exports/decision-record-case-2ro-45-21b5007c1639
...
```

```sh
cat ./demo-case/exports/decision-record-case-2ro-45-21b5007c1639/decision-record.md
```

```text
# Queue architecture choice
...
### Options considered

All three options are eligible: nothing recorded rules any of them out.

| Option | Recovery time after acknowledged enqueue (hard, at most 60 seconds) | No acknowledged job is lost (hard) | Operational cost estimate (soft) | Enqueue latency (small synthetic benchmark) (soft, weight 2) | Team implementation effort (soft, weight 3) |
|---|---|---|---|---|---|
| **Retain database-backed queue (do-nothing baseline)**, chosen | meets: 110 seconds; needs review | unknown | unknown | partly meets: 42 milliseconds; its evidence is not verified | unknown |
| Adopt managed queue | unknown; needs review | unknown | unknown | partly meets: 35 milliseconds; its evidence is not verified | unknown |
| Run dedicated broker | unknown; needs review | unknown | unknown | partly meets: 31 milliseconds; its evidence is not verified | unknown |

- Recovery time after acknowledged enqueue, Adopt managed queue: managed queue lacks the required recovery measurement.
...
```

Most cells are `unknown`, and the reasons are listed under the table. A cell
nobody measured is not a pass, and the table does not fill it in. The
baseline's recovery cell says `meets` at 110 seconds. That was true against
300 seconds and is false against 60. The table marks the cell as needing
review instead of keeping the old answer.

## Step 4: what could reverse the choice

The original decision records the assumption it rests on and the condition
that would reverse it:

```sh
investigation --workspace ./demo-case show dec-3t5 --depth full
```

```text
dec-3t5  superseded / needs_review  trust untrusted_external  revision 3  depth full
...
freshness_reason  cause crit-1gb@2  freshness needs_review  path 1  trigger.kind material_revision
...
body.hard_conditions.0.reason [authored_data]: "Independently verify the reported p95 and failure model"
...
body.reopen_trigger [authored_data]: "Retest recovery if the threshold changes or traffic exceeds 2500000 jobs/day"
...
body.reversal_conditions.0.condition [authored_data]: "A peak-traffic cost measurement favors the managed queue"
...
body.superseded_by  dec-1rp@1
body.tradeoffs.0 [authored_data]: "The benchmark suggests higher enqueue latency; costs are estimates"
...
```

The decision was conditional from the start: it names hard conditions still
to verify, a reopen trigger, and a reversal condition on traffic cost. Its
own reopen trigger fired when the threshold changed. The freshness reason
names the cause: revision 2 of the recovery criterion.

## The adversarial variant: the hard threshold changed after the decision

The replacement decision cannot be accepted with the review that supported
the original:

```sh
# Refused with exit status 5: the review does not cover the current basis.
investigation --workspace ./demo-case record --input - <<'EOF'
{"schema_version": "inv.command.v1", "command_id": "walkthrough-c-accept",
 "case_id": "case-2ro",
 "actor": "agent:walkthrough", "preconditions": [],
 "operations": [{"op": "decision.accept", "payload": {
   "decision_ref": {"id": "dec-1rp", "revision": 1},
   "review_ref": {"id": "rev-mrw", "revision": 1}}}]}
EOF
```

```text
/operations/0/payload/review_ref: Obtain a current review against this claim and its scoped membership.
Retry or inspect with investigation --workspace <WORKSPACE> show dec-1rp --case case-2ro --depth full
See investigation schema review.submit
```

Nothing is committed. The repair starts with the out-of-date cells: each one
is revised against the current criterion revision, with the same evidence.
Here the baseline's 110 seconds now fails the 60-second limit:

```sh
investigation --workspace ./demo-case record --dry-run --input - <<'EOF'
{"schema_version": "inv.command.v1", "command_id": "walkthrough-c-revise",
 "case_id": "case-2ro", "actor": "agent:walkthrough",
 "preconditions": [{"id": "crit-1gb", "revision": 2}],
 "operations": [{"op": "comparison.revise", "payload": {
   "comparison_ref": {"id": "cmp-1h3", "revision": 1},
   "reason": "The recovery threshold changed from 300 to 60 seconds.",
   "replacement": {
     "option_ref": {"id": "opt-z96", "revision": 2},
     "criterion_ref": {"id": "crit-1gb", "revision": 2},
     "evidence_refs": ["obs-1od"],
     "value": {"decimal": "110", "unit": "seconds"},
     "method": "synthetic recovery trial; p95 reported by source",
     "outcome": "fails",
     "rationale": "110 seconds is above the 60-second threshold",
     "uncertainty": "Only 30 synthetic trials under the stated failure model",
     "assumption_refs": []}}}]}
EOF
```

```text
dry_run  would_result committed  nothing committed
cmp-1h3  revision 2
...
```

The source evidence is unchanged; only its reading against the new
threshold changes. With the baseline failing a hard requirement, the
proposed decision to retain it can no longer stand. The next steps are a
fresh review of whatever decision the revised matrix supports, and then
`decision.accept` with that review. Remove `--dry-run` to commit the
revision.

## Step 5: audit, challenge, retrospective

```sh
investigation --workspace ./demo-case gaps audit
```

```text
...
blindspot:criterion.hard_unmeasured:crit-1gb
   criterion.hard_unmeasured (v2)  material
   A hard requirement has no evidence-backed disposition for at least one applicable option.
   subjects: crit-1gb@2
...
blindspot:criterion.hard_unmeasured:crit-yz1
...
```

Both hard requirements lack an evidence-backed result for at least one
option: no one has measured whether an acknowledged job can be lost. That
gap could change the answer, so it belongs in a challenge Review and an open
Question, not in an invented replacement conclusion.

The process digest lists what went stale on the way: the reviews of the old
threshold and the superseded decision.

```sh
investigation --workspace ./demo-case review retrospective --draft
```

```text
case case-2ro  snapshot 45
...
Process digest: 4 item(s)
  review.stale/rev-171
...
  decision.superseded/dec-3t5
...
```

The case can close, but no option can be reported as chosen. The replacement
decision is still proposed, and no reviewed comparison covers the 60-second
threshold or the zero-loss requirement. The outcome is therefore
`inconclusive`. The choice question stays listed as unresolved, and the
reopen condition names the comparison that would settle it. The
Retrospective and the close are one transaction, as in walkthrough
[A](a-request-timeout.md). Remove `--dry-run` to close the case.

```sh
investigation --workspace ./demo-case record --dry-run --input - <<'EOF'
{"schema_version": "inv.command.v1", "command_id": "walkthrough-c-close",
 "case_id": "case-2ro", "actor": "agent:walkthrough",
 "preconditions": [{"id": "case-2ro", "revision": 1}],
 "operations": [
  {"op": "retrospective.record", "client_ref": "account", "payload": {
    "case_ref": {"id": "case-2ro", "revision": 1},
    "snapshot": {"sequence": 45, "head_hash": "sha256:b907e18a4edcacf90cb0266c6eeecee273a6f8a3fea70650da3f332366b1689c"},
    "methods_attempted": [{"name": "Option-by-criterion comparison with a do-nothing baseline and a conditional decision"}],
    "effective_steps": [{"description": "Retaining the recovery-time source let every cell be judged again against the new threshold.",
      "support_refs": ["obs-1od"]}],
    "invalid_or_misleading_steps": [{"description": "The first decision was reviewed against the 300-second threshold, so its review no longer covers the current basis.",
      "support_refs": ["dec-3t5", "rev-mrw"]}],
    "costs_or_constraints": "Synthetic data and twelve latency samples per option.",
    "residual_unknowns": ["No one has verified that an acknowledged job cannot be lost.",
                          "No reviewed comparison addresses the 60-second recovery threshold."],
    "lessons": [], "no_reusable_lesson_reason": "Synthetic evidence alone does not establish a transferable method."}},
  {"op": "case.close", "payload": {"outcome": "inconclusive",
    "reason": "The stricter recovery requirement invalidated the earlier choice; its replacement is still only proposed.",
    "unresolved_questions": [{"id": "q-36o", "revision": 1}],
    "reopen_condition": "A reviewed comparison addresses the 60-second threshold and the zero-loss requirement.",
    "retrospective_ref": {"client_ref": "account"}}}]}
EOF
```

```text
dry_run  would_result committed  nothing committed
$RETRO  revision 1
case-2ro  revision 2
...
```
