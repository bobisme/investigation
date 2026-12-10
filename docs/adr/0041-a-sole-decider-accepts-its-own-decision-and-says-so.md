# ADR 0041 – A sole decider accepts its own decision with `--self`, and the record says no second actor looked

Accepted by the lead on the owner's instruction, 2026-12-09 (bn-2u79). Amends [ADR 0039](0039-a-deciding-actor-accepts-in-one-step.md) (the proposer is refused) and builds on [ADR 0040](0040-a-bare-actor-and-its-agent-form-are-one-identity.md) (one actor identity). [Shortcut](../../crates/investigation-cli/src/shortcuts.rs) · [Tests](../../crates/investigation-cli/tests/decision_accept_one_step.rs)

**Problem.** ADR 0039 refuses `decision accept` by the decision's proposer. That rule assumes two parties: one proposes, the other decides. In the flint dogfood the lead agent *is* the decider. In one evening it made five decisions alone and recorded none. When it did record one, the decision stayed `proposed`, and `review queue` listed it under "waiting on another actor". Nobody above the lead accepts its decisions except the owner. The owner said: "I don't want to end up in the position where I have to review and accept stuff that's totally within the wheelhouse of agents."

The rule leaves an agent that decides alone two bad choices. It can leave the decision proposed forever, so the decision is never citable as accepted and `next` keeps nagging. Or it can switch actors to get past the rule, which makes the record lie about who agreed.

**Decision.**

1. *`decision accept DEC --self REASON` lets the proposer accept its own decision.* It is the one-step form of ADR 0039 with two differences. The accepting actor is allowed to be an author of the decision, by the ADR 0040 identity. And `REASON` is required: one sentence on why no second actor is needed, for example `within the lead's delegated authority for perf work`. It writes, in one transaction, a supporting `review.submit` and the `decision.accept` that cites it.

2. *The review says what happened.* Its `context_isolation` is `same_session_self_review`. Its method is `Accepted by its proposer ACTOR, with no second actor: REASON`. Its context is declared (`prior_involvement` names the proposer's own authorship; the rest are `unknown` where not known). It carries one marker caveat, `Self-acceptance: the proposer accepted its own decision; no second actor looked at it.` Readers recognise it by the caveat, whatever the method text says.

3. *Readers see it for what it is.* `show`, `brief`, `review_independence`, the decision note, the report draft's review words, the decision-record export and the analysis report's decisions list all say `accepted by its proposer, no second actor`. They never present it as a review or an authority acceptance by someone else. The JSON gains an optional `self_acceptance: true` beside ADR 0039's `authority_acceptance`, present only when true. The existing `reviewer_recorded_subject` low-independence reason stays on the review, because it is true.

4. *Stricter rules still win.* If a pack policy or guardrail requires a distinct actor or a human confirmation for the decision, `--self` is refused. The refusal names that rule and says who can accept. `--self` relaxes only the default proposer refusal of ADR 0039. It never relaxes a rule a workspace or pack chose.

5. *Without `--self`, the refusal teaches it.* The proposer refusal from ADR 0039 adds one sentence: `If you decide alone, accept it as its proposer with decision accept DEC --self REASON; the record says no second actor looked.` `review queue` lists the actor's own items under "waiting on another actor" as before, but each item's command is the `--self` form with `REASON` as a placeholder, because that is the command this actor can run.

6. *A second actor's acceptance later is still possible.* A self-accepted decision is accepted. A different actor may still record a supporting or objecting review of it later, with the same effect such a review has on any accepted decision today. Nothing about `--self` blocks a later independent look; it only stops requiring one.

7. *Batch lines work the same way.* `decision accept @d1 --self 'REASON'` in a batch takes the same path.

**What this does not do.** It does not change conclusions' review rules: a conclusion's author can already validate it on a same-session self-review, which readers flag as low-independence and `case close` names (ADR 0035); `--self` is the decision counterpart of that route. (Corrected 2026-12-10: the first text said an author could not validate its own conclusion.) It does not change `--review REV` or ADR 0039's authority form. It does not make self-acceptance look independent: every reader shows it as the proposer's own act. An actor string is a claim, not authentication ([ADR 0007](0007-v1-schema-freeze.md)). The flag makes an honest sole decider's record true. It does not make a dishonest one's record false.

**Why not drop the proposer rule.** Dropping it would erase the difference between "one agent decided" and "two parties agreed", the thing reports most need to say. With a required reason and a visible label, the difference stays in the record, and nobody has to act as a rubber stamp.

**Schema.** No record shape, event or enum change, and no new operation. The `decision accept` shortcut gains a CLI flag, `--self <REASON>`, which cannot be combined with `--review` or `--method`. `review_independence` gains one optional boolean, skipped when false. `scripts/check-v1-schemas.py` must report the frozen v1 schemas compatible.

**Tests.**
- The proposer accepts with `--self`. The decision is `accepted`, and its one review has isolation `same_session_self_review`, the marker caveat and the reason in the method.
- Without `--self` the proposer is still refused, and the refusal names `--self`.
- `--self` without a reason is refused.
- `--self` with `--review` or `--method` is refused.
- A pack or guardrail that requires a distinct actor refuses `--self` and names the rule.
- `show`, `brief` and the decision-record export say `accepted by its proposer, no second actor`.
- `review queue` gives the `--self` command for the actor's own items.
- The batch form works.
- A later review by another actor is recorded against the self-accepted decision, with the same effect as on any accepted decision.
