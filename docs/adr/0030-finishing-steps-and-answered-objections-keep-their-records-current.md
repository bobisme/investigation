# ADR 0030 – Finishing steps and answered objections keep their records current (freshness rules 9 and 10)

Accepted with bn-2lrc (rules version 9) and bn-2zzv (rules version 10); 2026-12-01. Refines plan §10.3, §14.2, §14.3 and §15, rule 7 of the freshness rules (W10.27) and [ADR 0017](0017-supporting-review-answers-open-objections.md). [Index](../../crates/investigation-core/src/freshness.rs) · [Review rule](../../crates/investigation-core/src/review_ops.rs) · [Commands](../../crates/investigation-cli/src/shortcuts.rs) · [Oracle](../../crates/investigation-store/tests/support/freshness_oracle.rs) · [Contract](../schema-v1.md#validation-reviews-over-open-objections) · [Dogfood note](../../notes/dogfood/2026-12-02-notes-drop.md)

**Problem.** Two dogfood runs show that `needs_review` appeared where nothing needed review:

1. *A clean finish read stale (bn-2lrc, dogfood item 10).* On the pool case of bn-3n92 the brief read `closed / needs_review` right after a clean close. It listed the hypothesis the conclusion rests on and the retrospective just recorded. The notes-drop case closed with four stale records: two validation reviews of earlier conclusion revisions, a resolved objection whose subject was later amended, and the retrospective.
2. *An objection round cost two reviews (bn-2zzv, dogfood item 7).* A reviewer raised material objection `obj-2q1`. The investigator amended the conclusion. The reviewer then submitted supporting review `rev-35l` with `--answers obj-2q1`. These problems followed:
   - The objection stayed `open`, although the `--verdict` help says "A supporting review answers every open objection on the subject".
   - `objection` had only `raise`, so the reviewer wrote an `objection.resolve` transaction by hand.
   - That resolution made `rev-35l` `needs_review` (trigger `membership_changed`, rule `open_objections`), so `conclusion validate --review rev-35l` refused it. A third review was needed only to validate.
   - `next` suggested `assessment.supersede`, which had no noun command (item 8).

A user who sees `needs_review` after every finish learns to ignore it. Then a real `needs_review` is ignored too.

**What the plan says.** §10.3: a review basis includes set membership, so a change in that set after the review means that the review judged a different set. §14.3: an `objection.resolve` "cites the exact disputed record revision, evidence, resolution rationale and any required fresh review", and a material objection cannot be suppressed. §15: a change marks what depends on it. None of these sections says that completing the work that a record describes is a change to that record.

## Rules version 9 (bn-2lrc): finishing steps

| Edge | Before | Now | Why |
|---|---|---|---|
| `question_ref` of a Hypothesis, Inquiry, Option, Criterion or Decision; `parent` of a sub-question | Every substantive field of the Question, including the answer evidence that `question.resolve` writes. Rule 7 exempted only readers that the answer rests on. | The framing only: wording, context, scope, importance and parent. | These records address the question. They do not read its answer. Rule 7 said on purpose that "a hypothesis under an answered question becomes needs_review", because an accepted answer is new context for every live alternative. This ADR reverses that clause. A live alternative left after the answer is a finishing gap for `next` (bn-2p6n, `conclusion.rivals_unaddressed`), not staleness. In the pool case, the clause made the hypothesis that the conclusion rests on stale, and the rival that was already rejected. |
| A Retrospective's `read_set` (Inherit) | Inherited every reason of every cited record. | Acknowledges every cause accepted at or before the Retrospective. | A retrospective is an account of the case as it stood when it was recorded. It cites retracted observations, rejected hypotheses and stale reviews on purpose. |
| A settled (resolved or withdrawn) Objection's `subject_ref` | A later subject revision made the objection `needs_review`. | The subject is not checked. `resolution_evidence_refs` are still tracked (rules version 6). | Amending the subject is often how an objection is answered. The objection is settled and judges nothing new. |
| A validation Review whose subject now names another review in `review_ref` | Counted in the case overview, `needs_review` because the subject was amended. | Its own freshness is still shown. It is not in the overview, like a superseded record. | It is history of an earlier review round. The subject was validated or accepted on the other review. |

These still make the record `needs_review`:

- a changed question framing, for every record that addresses the question;
- a review that reads the question with its answer, under the rule-7 resolution rule;
- any change accepted after the retrospective;
- a missing, circular or unreadable basis, which is never acknowledged;
- a change to an open objection's subject;
- a changed resolution evidence of a settled objection;
- for the current review of a subject, everything that staled it before.

An observation corrected after validation still leaves the conclusion `validated / needs_review` and the closed case `closed / needs_review`.

## Rules version 10 (bn-2zzv): an answered objection

**Decision.**

1. *A supporting review can resolve what it answers, in the same operation.* `review.submit` (kind `validation`) takes an optional `objection_resolution`, a rationale. With verdict `supports`, each objection in `objection_refs` gets a new revision in the same operation, with these fields:
   - `status: resolved`;
   - `resolution_reason`: the rationale;
   - `resolution_review_ref`: the new review;
   - `resolution_evidence_refs`: the review's `materials_examined`.

   The objection's `subject_ref` already records the disputed revision. So the resolution cites the revision, the evidence, the rationale and the review, as §14.3 lists. These are refused with `INVALID_INPUT` at `/objection_resolution`:
   - another verdict with `objection_resolution`, because an objecting or inconclusive review does not answer the objection;
   - `objection_resolution` with an empty `objection_refs`.

   A cited objection that is no longer open refuses the transaction with `GATE_FAILED`. Without the field, `review.submit` does what it did before (ADR 0007).
2. *`review submit --answers OBJ` uses the field.* With `--verdict supports`, the CLI sets `objection_resolution` from `--resolution TEXT`. The default is "Answered by a supporting review: METHOD". The `--verdict`, `--answers` and `--resolution` help say so. With another verdict, `--answers` only cites the objection, as before. A reviewer who supports the claim but holds the objection open submits `inconclusive`, or later resolves the objection with their own rationale.
3. *`objection.resolve` accepts a review instead of evidence.* A resolution that names `review_ref` needs no `evidence_refs`. Without a review, it still needs evidence. Requests that were refused before become valid. No valid request changes meaning.
4. *Noun commands.*
   - `objection resolve OBJ_ID --reason TEXT [--review REV_ID] [--evidence ID]...`
   - `objection withdraw OBJ_ID --reason TEXT`
   - `objection list`: one line for each objection, with its status and severity.
   - `assessment supersede ASSESS_ID`: takes the flags of `assessment add` and `--why TEXT`, and weighs the superseded assessment's subject. It maps to `assessment.supersede`, which `next` suggests.
5. *The membership edge.* A validation review's `open_objections` check leaves out each objection that meets both conditions:
   - the review cites it in `objection_refs`;
   - its current revision is `resolved` with `resolution_review_ref` naming the review.

   This change to the set is one the review made. The rule holds whether the resolution was written in the same operation or later by `objection resolve --review`. The promotion gate (`validation_review_current`) applies the same rule, so the index and the gate agree.

These still make the review `needs_review` or `disputed`:

- an objection the review saw open that is resolved on another review or on evidence alone;
- an objection the review saw open that is withdrawn;
- an objection raised after the review, which disputes it (`objection_raised_after_review`).

When an objection is raised after the review and another has closed since the review, the reasons now name both the dispute and the changed set. Before rules version 10, the dispute hid the changed set. The independent oracle reported that the changed set was missing.

`resolution_review_ref` is not a freshness edge of the objection. The review cites the objection, so an edge back would be circular. The review's own freshness shows when it is no longer current.

**Rejected alternatives.**

- *Resolve on every supporting review that cites an objection, with no field.* This changes what an accepted v1 request does (ADR 0007). ADR 0017 decision 4 lets a reviewer support a claim while the objection stays visible.
- *Change only the help.* The help would be correct, but each round would still need a hand-written transaction and a second review.
- *Compose `review.submit` and `objection.resolve` in the CLI as two operations.* One operation keeps the noun command, a batch line and `record` equivalent. `--print-envelope` then shows the whole write as one operation.
- *Drop `open_objections` from the check after any resolution.* A resolution by another reviewer is a change that the review did not see. Under §10.3 it must still ask for review.
- *Keep rule 7's hypothesis clause and fix only the retrospective.* The hypothesis that the conclusion rests on would still read stale after every answered question. The live-alternative concern belongs to a gap that names the rival.

## Consequences

- *Compatibility.* `review.submit` gains one optional field. `objection.resolve` accepts a request that it refused before. No enum, error code or required field changes. The schema compatibility check passes.
- *Versions.* `FRESHNESS_RULES_VERSION` is 10 (9 for bn-2lrc). `GAP_RULE_VERSION` is unchanged. Rules version 9 changed the research demo (scenario D: hyp-3q4 is `current`; the case has 7 records that need review, not 8) and so the vault renderer version and goldens. Rules version 10 changes only the golden that reports the version, because no fixture records a self-resolved objection.
- *Cost of a round.* An objection round is one objecting review (or `objection raise`), the amendment, and one supporting review with `--answers`. `conclusion validate` then accepts that review.

**Tests.**

- Core, `freshness::tests::finishing`: each rule-9 edge with a genuine-change control.
- Core, `freshness::tests::answered`:
  - a self-resolved objection keeps the review current to the index and to the gate;
  - a later `objection.resolve --review` that names the answering review does the same;
  - controls: a resolution on another review, a withdrawal, and a later objection (alone and with a changed set);
  - the refusals for another verdict and for an empty `objection_refs`.
- Oracle: rule 5 (rules version 9) and rule 6 (rules version 10). The generator now submits reviews that resolve, and a curated history covers an answered round.
- CLI, `finish_freshness.rs`: the pool case through to `closed / current`, and the correction case.
- CLI, `objection_rounds.rs`:
  - the dogfood round, with noun commands only, ends in a conclusion validated on the one supporting review written after the objection;
  - controls for a later objection and for a resolution by another hand;
  - `objection resolve`, `withdraw`, `list` and `assessment supersede`, with their refusals.
- Help goldens for the new commands.
