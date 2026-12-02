# ADR 0029 – A conclusion names what it confirms, what it rules out and what would change it

Accepted with bn-1amh, 2026-12-01. Refines plan §15.3 ("alternatives addressed … what would invalidate it") and the conclusion shape of ADR 0027. Supplies the lines that ADR 0028 marks †. [Fields](../../crates/investigation-core/src/review.rs) · [Gate](../../crates/investigation-core/src/review_ops.rs) · [Derivation](../../crates/investigation-view/src/account.rs) · [CLI](../../crates/investigation-cli/src/shortcuts.rs)

**Problem.** Plan §15.3 says a Conclusion contains the alternatives it addressed and what would invalidate it. The store had three places that looked like they held this, and none was reachable or right:

- `causal_factors[].hypothesis_ref` names an explanation, but only through the JSON-valued `--causal-factors` flag, which no agent used in about 10,800 dev runs.
- `contradiction_refs` is printed by `case-report` under "Alternatives addressed".
- `confidence.what_would_change_it` holds one sentence inside a confidence judgement.

On the pool case of bn-3n92 the report said "Alternatives addressed: none listed" and "What would invalidate it: not recorded", although rival `h2` was rejected with evidence and `h1` had a falsifier. A real case with four rejected rivals said the same (dogfood, item 5). The reason of the assessment that links the evidence to the claim could not be reached from the conclusion at all.

**Decision.**

1. *Three optional fields, not the existing ones.* `conclusion.create`, the `replacement` of `conclusion.amend` and the stored Conclusion gain:

   | Field | Holds | CLI flag (repeatable) |
   |---|---|---|
   | `confirmed_refs` | Hypotheses this conclusion affirms, as exact revisions | `--confirms HYP` |
   | `ruled_out_refs` | Rival hypotheses this conclusion rejects, as exact revisions | `--rules-out HYP` |
   | `would_change` | Observations that would change the answer, as text | `--would-change TEXT` |

   Each is absent when empty, so no stored body, digest or golden of an existing record changes. A reference must name a Hypothesis of the same case (an exact revision, a `client_ref` of an earlier operation, or a batch `@label` from this or an earlier batch). A hypothesis appears once per list and not in both lists (`INVALID_INPUT`). Any lifecycle is accepted: the relation is the author's claim, and the views say when it disagrees with the hypothesis's own state. A `would_change` entry follows the caveat rule: not empty, not whitespace alone.

   Why not the existing fields:
   - *`causal_factors` carries causal obligations.* A conclusion that names a factor must pass `causal_gate` at validation: a `causal_test` with a verified baseline, an interventional treatment and a reversal on three matching runs. It also raises the gap rule `conclusion.causal_claim_without_rival_account` and the blindspot checks `causal.observational_only_support` and `causal.failure_only_selection`. The pool answer was confirmed by reading a log. Written as a causal factor it could never be validated. A causal conclusion keeps `causal_factors`; the views treat its factors as confirmed explanations too (item 3).
   - *`contradiction_refs` means something else* (item 2).
   - *`confidence` is a judgement nobody made.* `Confidence` requires a `level` and a `rationale` and holds one `what_would_change_it`. Writing a block only to hold that sentence would record `not_assessed` as if someone assessed it (`ConfidenceView.recorded` turns true) and could hold one sentence, not several. A recorded `confidence.what_would_change_it` is still read (item 3).

2. *`contradiction_refs` means "recorded against this claim", not "rivals addressed".* The data model says so in four places: `pin_conclusion` accepts evidence kinds and hypotheses in it; `causal_gate` reads a hypothesis there as a live rival the claim leaves standing ("Expose the live rival explanations"); `confidence` reads it as a consistency concern; the web viewer labels it "What is against it". An observation is not an alternative, and a rival named there is acknowledged, not ruled out. So `case-report` and `analysis-report` had the label wrong. They now print, per conclusion:
   - "Alternatives addressed": the rivals the conclusion rules out, each with its state, the reason it was set aside and what counts against it; then the rivals `contradiction_refs` names, "named against it, not ruled out"; then each live rival on the same question that the conclusion does not address.
   - "Recorded against it": the other records of `contradiction_refs`.
   - "Strongest contradiction", when no objection is open, names the first record of `contradiction_refs` without calling it "the recorded alternative".

   The renderers become `inv.export.case-report.v9` and `inv.export.analysis-report.v4`. The earlier numbers were taken first: case-report v7 by bn-1sob (citations name the file and lines), case-report v8 and analysis-report v3 by bn-h778 (statements are never cut). bn-2n8v restructures the report on the same derivation and takes the next free number.

3. *Derived at read time, once.* `investigation_view::account` derives a [`ConclusionAccount`](../../crates/investigation-view/src/account.rs) from a conclusion and the current records of its case. Nothing new is written. `show`, `explain`, the brief, the receipt, the reports and the web viewer all call it.
   - *Confirmed explanations:* `confirmed_refs`, then the hypotheses of `causal_factors` not already named. For each: its statement, its lifecycle, its falsifiers, and the reasons of the current assessments that support it (relation `supports`, any revision of the hypothesis, status `current`), each with its evidence. These reasons are the conclusion's "because".
   - *Ruled-out rivals:* `ruled_out_refs`. For each: its lifecycle; when the hypothesis was rejected or retired, its disposition reason and evidence (`rationale`, `evidence_refs`); and the current assessments that contradict it, each with its reason and evidence.
   - *Rivals named against it:* hypotheses in `contradiction_refs` that are not ruled out.
   - *Not addressed:* live (`proposed` or `active`) hypotheses whose `question_ref` is the question of a confirmed explanation, and that the conclusion neither confirms, rules out nor names against it. With no confirmed explanation the question is unknown and this list is empty.
   - *What would change it:* `would_change`, then `confidence.what_would_change_it`, then each falsifier of a confirmed explanation, naming the hypothesis it comes from. Duplicate sentences are shown once.
   - *Concerns*, said in plain words beside the relations: a confirmed explanation that is now ruled out or set aside; a ruled-out rival that nothing on record counts against (item 5).
   - Each record is read at its current revision. The relations name exact revisions, so a reader can tell that a hypothesis changed since.
   - *Audience.* The caller says which records the reader may see. A hypothesis, assessment or piece of evidence the reader may not see is not named or counted, and the account sets `withheld`; a caller then shows the fixed caveat of `inv.export-policy.v2`. A withheld rival's title never appears.

4. *A default that saves a step without inventing a claim.* When a written conclusion confirms an explanation and the case holds other live explanations of the same question that it does not address, the receipt warns, for `conclusion add`, `conclusion amend` and their batch lines:

   > 1 other explanation of the same question is not addressed: hyp-3az "A leak elsewhere exhausted the pool". If the evidence rules it out, add --rules-out hyp-3az; if it stays open, leave it and say so in a caveat.

   Nothing is added silently: whether the evidence rules a rival out is the author's judgement. When the case has no hypothesis, nothing is asked: plan §1.2 lets an answer stand without one.

5. *Ruling out is advice-checked, not gated.* Ruling out a rival that has no current contradicting assessment and no disposition evidence is accepted with a receipt warning: "Nothing on record counts against hyp-…, which the answer rules out: add an assessment that contradicts it (…), or dispose it with --evidence." `show` repeats it as a concern. Plan §6.4 separates hard gates from advice, and promotion already has its own gates. A ruled-out rival that is still `proposed` or `active` is shown with its own state ("still open as a hypothesis"); disposing it stays a separate step that `next` will name (bn-2p6n).

6. *Freshness is unchanged.* The new references are not dependency edges: they are not in the promotion closure, the review read set or the freshness index, so a review, a validation and `needs_review` behave as before. Whether a changed or ended hypothesis should mark a conclusion that names it `needs_review` belongs to the freshness rules (bn-2lrc) and is left to a follow-up. Until then the account says it at read time. `explain` walks the relations as context links, so the walk reaches the hypotheses and their assessments. Rules version 11 ([ADR 0030](0030-finishing-steps-and-answered-objections-keep-their-records-current.md), bn-327l) has since made both relations change-only freshness edges.

7. *The causal gate counts a ruled-out rival as addressed.* `conclusion.request_review` and validation of a causal conclusion require each live rival of its factors to be exposed in `contradiction_refs` or compared by a supporting assessment. A rival in `ruled_out_refs` is now also exposed: ruling it out is a stronger account than naming it against the claim. Nothing else about the gate changes.

**Compatibility (ADR 0007).** The `conclusion.create` and `conclusion.amend` payload schemas gain three optional properties; every request valid before stays valid and means the same. The publication check passes against the base. `show` and `explain` JSON gain an optional `account` object for conclusions that name a relation; `brief` outcomes carry it too. These reads are not frozen contracts. [Schema delta](../schema-v1.md#what-a-conclusion-confirms-and-rules-out)

**Rejected alternatives.**
- *`--confirms` writes `causal_factors` with role `contributor`.* It would make every confirmed answer a causal claim and refuse its validation without an intervention (item 1).
- *`--rules-out` writes `contradiction_refs`.* The field would then mix evidence against the claim, rivals left standing and rivals ruled out, and a reader could not tell them apart.
- *A nested `answers {confirms, rules_out}` object.* Generic readers find references by the `_ref`/`_refs` suffix (inherited trust, vault links). Top-level `*_refs` fields are found without new code.
- *Add unaddressed rivals to `ruled_out_refs` automatically.* It would record a judgement nobody made.
- *Refuse a rule-out without a contradicting assessment.* A rival can be set aside for a reason no assessment states, such as scope; a refusal would cost a turn and teach agents to write token assessments.
- *Make the relations dependency edges now.* It changes when a conclusion needs review, in the rules another bone is changing (bn-2lrc).

**Tests.** `investigation-view` `account` unit tests (two supporting assessments, a rival with a contradicting assessment, a rival disposed without one, a withheld rival for a lower audience); core `review_ops` tests (refs pinned, both-lists and wrong-kind refusals, the causal gate counting a ruled-out rival); CLI [`conclusion_relations.rs`](../../crates/investigation-cli/tests/conclusion_relations.rs) (flags on `add` and `amend`, labels from an earlier batch, receipt warnings, `show`, `explain`, the brief and the case report on the pool case, a withheld rival, the conclusion help golden, and a property test that `amend` keeps every field it is not given); the report goldens. The executable example is the pool case in [schema-v1.md](../schema-v1.md#what-a-conclusion-confirms-and-rules-out); `conclusion_relations.rs` runs it, logs each command with its exit code and output (`-- --nocapture`), and fails when the documented output differs.
