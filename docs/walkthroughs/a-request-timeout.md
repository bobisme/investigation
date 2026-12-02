# Walkthrough A: an intermittent request timeout

Scenario A of plan §17.1 is an explanatory case: a request sometimes hangs
after a deployment. Was a database connection held across an asynchronous
wait, or was the scheduler responsible? This walkthrough reads the worked case
that `demo` builds and explains each step of the method: why it is taken, what
to look at, and what would change the conclusion. See the
[index](README.md) for how the commands are run and checked.

The same binary and operation catalog handle all four walkthroughs; only
optional method cards change. The general cards named here are built in. The
optional [`debugging`](../../methods/debugging.toml) pack specializes them for
this kind of case.

## Build the case

```sh
investigation demo ./demo-case --scenario debug
```

```text
demo  debug  <WORKSPACE>
fixture  fixtures/vault-goldens/scenario-a  replayed 29 transactions  seed 0x5eed0a17
case  case-ykn
open step  The validated root cause awaits its attributed retrospective and case closure.
...
```

The demo replays 28 committed transactions with their real IDs. The same
command always gives the same IDs, so you can paste the IDs below.

## Read the handoff first

A fresh agent starts from the bounded handoff, not from raw captures.

```sh
investigation --workspace ./demo-case brief --level compact
```

```text
case-ykn  active / current  snapshot 29  level compact
title [authored_data]: "Why does the synthetic lookup stall?"
mode explain
caveat [authored_data]: "The scheduler may contribute; the incompatible-build trial cannot isolate its effect."
contradiction  known  hyp-3mg@1
...
outcomes  shown 2
concl-yge  validated / current  trust untrusted_external  confidence not_assessed  revision 3  title [authored_data]: "Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts."
...
concl-23r  candidate / current  trust untrusted_external  confidence not_assessed  revision 1  title [authored_data]: "Holding the database connection across the asynchronous wait explains the overshoot in these recorded attempts."
...
```

Look at three things. Two conclusions have the same statement, but one is
`validated` and one is only a `candidate`: the statement is not what makes a
conclusion count; its evidence is. Every conclusion carries its caveat. The
rival explanation is listed as a known contradiction, not deleted.

## Steps 1 and 2: a question and rival hypotheses

The case records its question before any answer, and two explanations that
predict different things.

```sh
investigation --workspace ./demo-case show hyp-3w3 --depth full
```

```text
hyp-3w3  proposed / current  trust unknown  revision 1  depth full
...
body.possible_falsifiers.0 [authored_data]: "The failure persists with the supposed factor isolated."
body.question_ref  q-142@1
body.statement [authored_data]: "A checked-out connection is held during the asynchronous wait."
...
```

The rival, `hyp-3mg`, says that scheduler delay alone explains the
overshoot. Each hypothesis states what would falsify it. Without a live rival,
any trace that shows a long wait looks like support. The `alternatives` card
says when to add one.

## Step 3: freeze the plan before the results

```sh
investigation --workspace ./demo-case show inq-3tt --depth full
```

```text
inq-3tt  frozen / current  trust unknown  revision 2  depth full
...
body.controls.0 [authored_data]: "Same workload, route, and dataset."
body.desired_observations.0 [authored_data]: "Connection hold time and compatibility of captured attempts."
body.inquiry.mode  exploratory
body.lifecycle  frozen
...
```

The inquiry was frozen (revision 2, `plan_digest` recorded) before the
confirming captures were recorded. A plan that is written after the results
can be fitted to them. The card for this step says the same:

```sh
investigation --workspace ./demo-case method show discriminate
```

```text
discriminate  Choose a discriminating test
...
When: The next planned observation would come out the same whichever rival is true.
...
Mistake: Gathering more evidence that every rival already predicts.
...
```

## Step 4: a control, a change, a reversal, and an unusable trace

The case holds five Runs. Three were made on the same build: the slow
baseline (`run-qbp`), the toggle that releases the connection before
the wait (`run-2gy`), and the reversal of that toggle
(`run-wbk`). One trace has a clock that cannot be aligned:

```sh
investigation --workspace ./demo-case show run-fyj --depth full
```

```text
run-fyj  recorded / current  revision 1  depth full
...
body.environment [authored_data]: "Unaligned wall clock"
...
body.evidence_validity  invalid
...
```

The Run is kept and marked `invalid`. It is not negative evidence for either
hypothesis: a trace whose events cannot be ordered says nothing about which
came first.

## The adversarial variant: a refutation from a different build

The fifth Run is the trap. It seems to refute the scheduler explanation, but
it was captured on another build:

```sh
investigation --workspace ./demo-case show run-7wx --depth full
```

```text
run-7wx  recorded / current  revision 1  depth full
...
body.environment [authored_data]: "build-7c2b and bypassed callback queue"
...
body.variables_changed.0  bypass_scheduler
...
```

The candidate conclusion uses that Run as its treatment. The structural audit
reports it:

```sh
investigation --workspace ./demo-case gaps audit
```

```text
...
blindspot:comparability.environment_differs:concl-23r
   comparability.environment_differs (v1)  material
   Evidence used together was recorded under a different build or environment.
   subjects: concl-23r@1
...
```

The audit is a list of structural gaps, not a certificate: its last line says
that an empty result would not prove completeness. To move the candidate to
review, a request must pass the review gate. It does not:

```sh
# Refused with exit status 5: GATE_FAILED, and nothing is committed.
investigation --workspace ./demo-case record --input - <<'EOF'
{"schema_version": "inv.command.v1", "command_id": "walkthrough-a-review",
 "case_id": "case-ykn",
 "actor": "agent:walkthrough", "preconditions": [],
 "operations": [{"op": "conclusion.request_review", "payload": {
   "conclusion_ref": {"id": "concl-23r", "revision": 1}}}]}
EOF
```

```text
/operations/0/payload/causal_test: Record a compatible, matching build and environment for the baseline, treatment, and reversal.
Retry or inspect with investigation --workspace <WORKSPACE> show concl-23r --case case-ykn --depth full
See investigation schema conclusion.request_review
```

The refusal names the field and the repair. The test suite also checks that
the journal is byte-identical after it. The repair is the validated
conclusion: its causal test cites only same-build Runs.

```sh
investigation --workspace ./demo-case explain concl-yge
```

```text
...
  obs-srf r1 via causal_test.baseline (cites)  [active / active / current]  title [authored_data]: "obs obs-srf"
...
  obs-3f1 r1 via causal_test.treatment (cites)  [active / active / current]  title [authored_data]: "obs obs-3f1"
...
  obs-1p5 r1 via causal_test.reversal (cites)  [active / active / current]  title [authored_data]: "obs obs-1p5"
...
```

What would change the conclusion: a same-build trial that isolates the
scheduler. That is why the caveat stays on the validated conclusion, and why
the scheduler question stays open.

## Steps 5 and 6: a bounded result and the blindspot audit

The validated conclusion is bounded to "these recorded attempts" and to one
build family, workload and route. The audit above also reports two gaps on
it: `empirical.confirmatory_basis_incomplete` (no sample count or observation
window is recorded) and `conclusion.causal_claim_without_rival_account`. The
next step is a blindspot Review that gives each reported gap a disposition and
names the scheduler gap that no check names. The `blindspot` card describes
it; `investigation schema review.submit` gives its payload.

## Step 7: retrospective and closure, in one transaction

The case is material, so it cannot close without a current Retrospective.
Start from the process digest, which lists what the journal recorded:

```sh
investigation --workspace ./demo-case review retrospective --draft
```

```text
case case-ykn  snapshot 29
This digest covers recorded work only. Effort, dead ends, rejected writes and decisions that were never recorded in this case are absent, so it is not a complete account of the process.

Process digest: 1 item(s)
  run.invalid/run-fyj
    The Run's evidence is recorded as invalid.  cite run-fyj
...
```

A close without a retrospective is refused, with the command that drafts one:

```sh
# Refused with exit status 5, and nothing is committed.
investigation --workspace ./demo-case record --input - <<'EOF'
{"schema_version": "inv.command.v1", "command_id": "walkthrough-a-close",
 "case_id": "case-ykn", "actor": "agent:walkthrough",
 "preconditions": [{"id": "case-ykn", "revision": 1}],
 "operations": [{"op": "case.close", "payload": {"outcome": "answered",
   "reason": "The compatible toggle and reversal isolate the scoped mechanism.",
   "unresolved_questions": [{"id": "q-142", "revision": 1}, {"id": "q-lj2", "revision": 1}],
   "reopen_condition": "A compatible scheduler-only trial changes the result."}}]}
EOF
```

```text
/operations/0/payload/retrospective_ref: A material case needs retrospective_ref. It is material because Conclusion concl-yge reached validated (revision 3), and 1 more listed in actual. Cite a current Retrospective's ID as retrospective_ref, or the client_ref of a retrospective.record earlier in this transaction. The case has 2 material revision(s), listed in actual; the repair drafts a Retrospective.
Actual: [{"id":"concl-yge","revision":3},{"id":"run-fyj","revision":1}]
Retry or inspect with investigation --workspace <WORKSPACE> --case case-ykn review retrospective --draft
See investigation schema retrospective.record
```

The repair records the Retrospective and the close together. Each step it
describes cites the Runs that support it, including the invalid trace. With
`--dry-run` the transaction is checked like a commit and nothing is written;
remove `--dry-run` to close the case.

```sh
investigation --workspace ./demo-case record --dry-run --input - <<'EOF'
{"schema_version": "inv.command.v1", "command_id": "walkthrough-a-close",
 "case_id": "case-ykn", "actor": "agent:walkthrough",
 "preconditions": [{"id": "case-ykn", "revision": 1}],
 "operations": [
  {"op": "retrospective.record", "client_ref": "methods", "payload": {
    "case_ref": {"id": "case-ykn", "revision": 1},
    "snapshot": {"sequence": 29, "head_hash": "sha256:ce7a97bc45735bbb3e757a467ad84bc2de0ec59021aa54a582a57b1b41218813"},
    "methods_attempted": [{"name": "Compare a slow/control pair and a bounded toggle and reversal"}],
    "effective_steps": [{"description": "The same-build toggle and reversal separated the connection hold from the rival.",
      "support_refs": ["run-qbp", "run-2gy", "run-wbk"]}],
    "invalid_or_misleading_steps": [{"description": "The trace with an unmapped clock could not order events.",
      "support_refs": ["run-fyj"]}],
    "costs_or_constraints": "Offline synthetic captures only.",
    "residual_unknowns": ["The scheduler's own contribution under a compatible build."],
    "lessons": [], "no_reusable_lesson_reason": "The result is scoped to one synthetic workload."}},
  {"op": "case.close", "payload": {"outcome": "answered",
    "reason": "The compatible toggle and reversal isolate the scoped mechanism.",
    "unresolved_questions": [{"id": "q-142", "revision": 1}, {"id": "q-lj2", "revision": 1}],
    "reopen_condition": "A compatible scheduler-only trial changes the result.",
    "retrospective_ref": {"client_ref": "methods"}}}]}
EOF
```

```text
dry_run  would_result committed  nothing committed
$RETRO  revision 1
case-ykn  revision 2
...
```

The closure keeps the scheduler question open and states the trial that would
reopen the case. A successor reads `brief` and finds the bounded answer, its
caveat and the reopen trigger, with exact evidence selectors.
