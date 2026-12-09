# ADR 0039 – A deciding actor accepts a proposed decision in one step: `decision accept DEC` records the review as an authority acceptance and the acceptance in one transaction

Accepted by the lead under the owner's delegation, 2026-12-08 (bn-31rg). Builds on [ADR 0033](0033-a-later-review-supersedes-the-same-reviewers-earlier-one.md) (a review belongs to one reviewer) and [ADR 0038](0038-the-obvious-order-reaches-an-accepted-decision.md) (the obvious order reaches `accepted`). [Accept gate](../../crates/investigation-core/src/decision_ops.rs) · [Shortcut](../../crates/investigation-cli/src/shortcuts.rs) · [Tests](../../crates/investigation-cli/tests/decision_accept_one_step.rs)

**Problem.** In the flint dogfood a lead agent made five decisions in one evening and recorded none. Its workers had proposed them, and `decisions stay proposed until reviewed` made it ask who reviews the decider. It never acted on the awaiting-review items. Replaying the lead's path on the installed binary took five tries:

1. `review submit DEC --verdict approve` is refused; the word is `supports`.
2. `--isolation none` is refused with a list of four words and no meaning for any of them.
3. A `--method TEXT` is required, and the lead has no method: it is the decider.
4. The review warns that `work_kind`, `prior_involvement` and `read_other_reviews` are undeclared.
5. `decision accept DEC --review REV` is a second command.

A real agent lead does not accept its workers' proposals on a blinded re-check of the evidence. It accepts them because it is the one who decides. The tool made it pretend to be a reviewer first, or leave the decision proposed.

**Decision.**

1. *Independence comes from the actor.* A decision is not accepted by the actor that proposed it. That is the rule the review path already enforces by its reviewer record, and the one-step form states it directly. The accepting actor is the deciding authority. Nothing in the form claims it re-ran the work.

2. *`decision accept DEC` with no `--review`* writes two records in one transaction, in this order, and commits both or neither:
   - a supporting `review.submit` of the decision by the accepting actor, with `context_isolation: fresh_context_unblinded`, the method `Accepted by ACTOR as the deciding authority` (or `--method TEXT`), the context it cannot vouch for declared `unknown` (`work_kind`, `prior_involvement`, `read_other_reviews`), `activity` and `dependence_basis` that say independence rests on the actor being different from the proposer, and one caveat, `Authority acceptance: the accepting actor decided; this is not a blinded validation.` The caveat is the marker readers use; it stays whatever the method says.
   - the `decision.accept` that cites that review by its same-transaction `client_ref`.

   One transaction is possible without a core change: `decision.accept`'s `review_ref` is a `Reference`, which already accepts a `client_ref`, and the scratch state of the transaction holds the review when the accept gate reads it. Every accept gate (current review, cells, acknowledgments, pack policy, guardrails) runs on the review as written, so a refusal rolls the review back. A test shows a refused accept leaves no review.

3. *The proposer is refused.* If the accepting actor is an author of the decision (`pack_policy::content_authors`: the creator and whoever revised its content), the command writes nothing and says: `DEC was proposed by AGENT, which is the actor of this command. A decision is not accepted by its proposer: another actor, the deciding authority, runs decision accept DEC (no --review is needed), with --actor ACTOR.` The refusal also names `--review REV` for an acceptance on a review someone already recorded.

4. *`--review REV` keeps its behaviour.* It accepts on that review as before, whoever recorded it. `--method` belongs only to the one-step form: with `--review` it is refused, so one command never states a method it did not record.

5. *Batch lines work the same way.* A line `decision accept @d1` (or an ID) is built by the same code. The review is the first operation of that line's transaction, with the alias `authority-review-DEC`. A line that revises a decision an earlier line creates still needs that line committed first, as before, so the batch runs it as a later ordered transaction (ADR 0032). A refused line commits nothing.

6. *Report and brief show it for what it is.* An authority acceptance reads `Accepted by ACTOR as the deciding authority, not a blinded validation: the accepting actor did not re-check the evidence independently.` in the decision-record export and the analysis report's decisions list, `an acceptance by ACTOR as the deciding authority, not a blinded validation` in the decision note and the report draft's review words, and `(authority acceptance, not a blinded validation)` after the review in `show`, `brief` and `review_independence`. The JSON gains an optional `authority_acceptance: true` on a review line and a review entry of `review_independence`, present only when true. It never reads `Reviewed once: in a separate session that saw the answer`. The review still counts as a supporting review of the decision's current basis, so a change to the basis stales it like any other.

7. *Repairs for the words an agent tries first.* `review submit --verdict approve` (also `approved`, `accept`, `accepted`, `agree`, `lgtm`, `yes`, `pass`) says `a review that accepts the subject says --verdict supports` and lists the three verdicts, each with a line of meaning. `--isolation none`, or any word that is not a choice, lists all four isolations, each with its meaning.

**What this does not do.** It does not make the decision blind or independent in the research sense, and it does not say so. A reviewer who wants a blinded validation still runs `review submit` with their own isolation and `decision accept --review REV`. It does not let a proposer accept its own decision; that stays the refusal in the review path as well, by recording, not by this command. An actor string is a claim, not authentication ([ADR 0007](0007-v1-schema-freeze.md)): the rule keeps honest agents honest and records who decided.

**Schema.** No record shape, event or enum changes, and no new operation. The `decision accept` shortcut's `--review` flag is no longer required and a `--method` flag is added (CLI only). `review_independence` gains one optional boolean in two places, skipped when false. `scripts/check-v1-schemas.py` reports the frozen v1 schemas compatible.

**Tests.** The worker proposes and the lead accepts in one command, and the decision is `accepted` with one supporting review by the lead (method, isolation, caveat, unknown context, no undeclared-context warning); `--method` overrides the default and the marker stays; the proposer is refused, names itself, and writes nothing; a refused accept (an unmeasured hard criterion) leaves no review; the batch form accepts, and a batch line by the proposer writes nothing; `--review REV` still accepts and states no authority acceptance; `--method` with `--review` is refused; the verdict and isolation repairs; the decision-record export and the brief name an authority acceptance.
