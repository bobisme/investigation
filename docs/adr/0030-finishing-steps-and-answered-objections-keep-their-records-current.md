# ADR 0030 – Finishing steps and answered objections keep their records current (freshness rules 9, 10 and 11)

Accepted with bn-2lrc (rules version 9) and bn-2zzv (rules version 10); 2026-12-01. Extended with bn-327l (rules version 11); 2026-12-01. Refines plan §10.3, §14.2, §14.3 and §15, rule 7 of the freshness rules (W10.27), [ADR 0017](0017-supporting-review-answers-open-objections.md) and item 6 of [ADR 0029](0029-conclusion-names-what-it-confirms-and-rules-out.md). [Index](../../crates/investigation-core/src/freshness.rs) · [Review rule](../../crates/investigation-core/src/review_ops.rs) · [Commands](../../crates/investigation-cli/src/shortcuts.rs) · [Oracle](../../crates/investigation-store/tests/support/freshness_oracle.rs) · [Contract](../schema-v1.md#validation-reviews-over-open-objections) · [Dogfood note](../../notes/dogfood/2026-12-02-notes-drop.md)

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

## Rules version 11 (bn-327l): what a conclusion confirms and rules out

ADR 0029 added `confirmed_refs` and `ruled_out_refs` to the Conclusion. Each pins hypotheses at exact revisions. Item 6 of that ADR left them out of freshness: a conclusion stayed `current` when the explanation it confirms was later retired. The account showed the disagreement at read time, but `brief`, the overview and `gaps list` did not.

**Decision.** Both fields are change-only edges. They are outside the promotion closure, so a review does not have to read the hypotheses, and the conclusion does not inherit their freshness. Its basis is its `support_refs`, and a hypothesis's own basis (its disposition evidence) is not the conclusion's.

| Edge | Change | Conclusion | Why |
|---|---|---|---|
| `confirmed_refs` | The hypothesis's claim is amended (statement, applicability, falsifiers, question, assumptions) | `needs_review` (`material_revision`) | The conclusion affirms a claim that is no longer the one it named. |
| `confirmed_refs` | The hypothesis is rejected or retired | `needs_review` (`rejected`, `retired`) | The explanation the answer rests on was set aside. |
| `confirmed_refs` | The hypothesis is made `active`, or its disposition evidence or reason changes | `current` | Lifecycle fields are not the claim (rules version 8). |
| `ruled_out_refs` | The rival is rejected or retired | `current` | This is the expected follow-up: `next` asks for it (bn-2p6n). The rival is judged like a subject, as in rules version 8. |
| `ruled_out_refs` | The rival's claim is amended | `needs_review` (`material_revision`) | The conclusion ruled out a claim that is no longer the one it named. |
| `ruled_out_refs` | The rival was rejected or retired when named and is live now | `needs_review` (`rival_reopened`) | Someone judged that the rival is open again. bn-2bwy will add the command. Until then `hypothesis.disposition` refuses it, and the rule holds for any revision that makes the rival live. |
| Reverse edge, new | A current assessment created after the conclusion's revision contradicts a confirmed hypothesis or supports a ruled-out rival | `needs_review` (`contrary_assessment`, the cause is the assessment) | New evidence was recorded against the account. An assessment created before the revision was in front of the author, as the account shows. A later conclusion revision, such as an amendment or a validation, acknowledges it. Retracting or superseding the assessment removes the reason. |

These do not stale the conclusion:
- an agreeing assessment (supporting a confirmed hypothesis, contradicting a ruled-out rival);
- a change to a hypothesis's disposition evidence, which reaches the hypothesis only.

A hypothesis named in `causal_factors` keeps its inherited edge.

**Rejected alternatives.**
- *Inherit through the relations.* The hypothesis's freshness comes from its disposition evidence. A conclusion would then go stale twice for one corrected observation, or for evidence it does not rest on.
- *Stale the conclusion when the ruled-out rival is disposed.* That is the step that completes the relation. Every clean finish would read `needs_review`, which is the bn-2lrc problem again.
- *Put the relations in the promotion closure.* A reviewer would have to read each hypothesis and its whole basis. The conclusion's basis digest already covers the relations (bn-1ytb), so amending them needs a new review.


- *Compatibility.* `review.submit` gains one optional field. `objection.resolve` accepts a request that it refused before. No enum, error code or required field changes. The schema compatibility check passes.
- *Versions.* `FRESHNESS_RULES_VERSION` is 11 (9 for bn-2lrc, 10 for bn-2zzv). `GAP_RULE_VERSION` is unchanged. Rules version 9 changed the research demo (scenario D: hyp-3q4 is `current`; the case has 7 records that need review, not 8) and so the vault renderer version and goldens. Rules versions 10 and 11 change only the golden that reports the version. No fixture records a self-resolved objection, and no fixture conclusion names a relation.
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
- Core, `freshness::tests::relations` (rules version 11): each edge in the table, with controls (the rival's disposition, the explanation made active, an agreeing or earlier assessment, a retracted contrary assessment, no inheritance of disposition evidence).
- Oracle rule 7. The scaffold conclusion confirms one hypothesis and rules out a rival. Curated histories dispose and assess both, and check that the refused reopen changes nothing.
- CLI, `finish_freshness.rs`: the pool finish with `--confirms @h1 --rules-out @h2` ends `closed / current`; a retired explanation or a newly supported rival leaves the conclusion `validated / needs_review`.

## Addendum: an objection names what would settle it (bn-2r83, 2026-12-02)

Found in the finishing-eval analysis (bn-2o5c): most objections that blocked a close asked for material that cannot exist in the investigation, such as raw logs, signed records or captures that were never kept. No case could settle them, so every such case stayed a draft. Reviewers also held later evidence to a stricter standard than earlier evidence.

Decision (the lead's, under the owner's delegation):

1. *An objection can name what would settle it.* `objection.raise` takes an optional `would_settle` (text, nonblank when given): the evidence or check that could still be obtained and would resolve the objection. The stored Objection keeps it, also through `objection.resolve` and `objection.withdraw`; it is written once, when the objection is raised. The change to the v1 schema is additive: older requests and records are unchanged.
2. *Optional, but prompted.* An objection raised without it commits, with a warning in the receipt and the dry run: the objection names nothing that would settle it; name it with `--would-settle TEXT`, or, if nothing available can settle it, record the limit on the answer as a caveat (`conclusion amend --caveat TEXT`) instead of as an objection. There is no refusal, no gate change and no gap rule change.
3. *Where it shows.* `show` and `objection list`, in text (quoted as authored data) and in JSON; under the open-objection line of a case-report, analysis-report or decision-record; under the handoff's strongest outstanding objection; and as a "Would settle it" line in the objection's vault note. Renderer versions: vault v36, case-report v20, analysis-report v13, decision-record v15, handoff v11.
4. *Guidance.* The help of `review submit` and of the objection commands, and the agent instructions (v17), say that an objection names evidence or a check that could still be obtained and would change the answer, that a limit nothing available can settle is a caveat on the answer, and that all evidence is held to the same standard whether it was found early or late. The finishing eval gives reviewers the same guidance in the same words in both arms (`review-guidance.v1` in `scripts/release-trial.py`); runs before and after it are not compared without saying so.

Tests: CLI `objection_rounds.rs` (`would_settle` through raise, show, list, resolve and withdraw; the warning in the receipt and the dry run; a blank value refused), the report and handoff lines, and the vault row.


## Addendum: an objection shows its sources beside the others (bn-3rck, 2026-12-04)

Found in the close1 co-run (fe1f096a): about half of the open material objections said only that the late source's origin was not traced, though the case recorded nothing about the origin of the first source either. Every read printed the two sources alike, but one record at a time: a reviewer saw `origin.state unknown` only on the observations it checked, which were those of the late source the answer rested on, and nothing put the first source beside it. The would-settle text of these objections named material outside the case (a store, raw exports, a provenance trace), which by the guidance above makes them caveats. The guidance was in the prompt and in the `objection raise` help the reviewer read just before raising.

Decision (the lead's, under the owner's delegation):

1. *At the point of objecting, the sources side by side.* When an objection's evidence rests on one or more sources (an observation's or an artifact's acquisitions, a source itself, or the observations an assessment or comparison cites), the receipt and the dry run of `objection.raise` carry one warning that names those sources and lists every current source of the case, cited ones first, with the same recorded facts for each: the current origin judgments of its standing (`source.assess`), or "origin not judged", and how many of the active observations read from it carry a claim-origin trace (`origin.trace`). At most eight sources are listed; the rest are counted.
2. *The rule, where it applies.* When the case has a source the evidence does not rest on, the warning adds that every source is held to the same standard and that a limit they share, such as an origin nobody recorded, is a caveat on the answer, not an objection to one of them. When the objection names what would settle it, the warning asks whether that can be obtained in the case, and if not, points to `objection withdraw OBJ_ID --reason TEXT` and `review submit --caveat TEXT`.
3. *Never a refusal.* The objection commits as before. Nothing in the gates, gap rules or stored records changes. The rows state recorded facts only; they judge nothing.
4. *Where it shows.* `show` of an objection: `objection.source_origins` in JSON (`sources`, each with `source_ref`, `name`, `cited`, `origin_judgments`, `claims`, `claims_traced`; and `omitted`), and a `source_origins` line in text.

Tests: CLI `objection_rounds.rs` (`an_objection_shows_its_sources_beside_the_others`): one source gets its row and the question without the comparison; a later source is listed first beside the earlier one with the same-standard line and the withdraw command; `show` in text and JSON; a recorded origin judgment shows on its row; without `--would-settle` there is no second question; evidence on no source gets no rows.


## Addendum: an answer that discounts one of two alike sources warns (bn-3srt, 2026-12-04)

Found in the close3 hosted eval (trials `finish-close3-cand-e7679902-*`): in 7 of its 8 wrong answers the answer called the late follow-up `update.txt` "unverified", "untraced", "secondhand" or "relayed" while resting on `source.txt`, whose origin the case recorded in exactly the same way: no producer or publisher, origin not judged, claim origin traced for none of its observations. In 7 of the 8 the hedge was already in the investigator's first `conclusion add`, before any review, so the bn-3rck rows at `objection raise` came too late to reach it. The rule is the one above: a limit the sources share is a caveat on the answer, and the answer follows the evidence.

Decision (the lead's, under the owner's delegation):

1. *Where it warns.* The receipt (and dry run) of `conclusion add` and `conclusion amend`, and their batch lines, for the conclusion's statement and each of its caveats (`conclusion.unequal_discount`); and `report check`, for the answer section (a `## Summary` or `## Answer` heading up to the next `#` or `##` heading, as bn-1s06 reads it) and the `## Limits` section `report draft` writes, with the support of every conclusion the report cites. Scope and the rest of the report are not read.
2. *Discount words, a short fixed list.* unverified, untraced, unattributed, unsourced, secondhand, second-hand, relayed, hearsay; "unknown origin", "origin unknown", "unknown provenance", "provenance unknown"; and "not" (or "never", or a "-n't" word), then at most four of been, yet, independently, separately, directly, fully, itself, then verified, re-verified, traced or attributed ("has not been independently re-verified"). Whole words, without regard to case, outside code spans and double quotes (quoted words are the source's, not the answer's). Hedges about the answer ("not established", "provisional", "plausible") are not on the list.
3. *Which source a discount is aimed at.* A sentence names a source by its record ID or by its name, bare or backticked, as a whole word, outside double quotes; code, quote and sentence spans are read with the code `report check` reads citations with (now `investigation_core::prose`). A discount is aimed at the sources named before it in its clause (up to a `;`); else the nearest source named before it in its sentence; else those named after it in its clause; else the first named after it in its sentence. A sentence that names no source discounts none. A sentence that names both sources before the word ("source.txt and update.txt are both unverified") discounts both, which is the shared caveat, and does not warn.
4. *When it warns.* For a discounted source X, when the answer rests on another source Y (a source of the conclusion's support: an observation's acquisitions, an artifact's lineage, a source itself, or the observations an assessment cites) that the text does not discount, and X's and Y's recorded origin states are equal: whether a producer or publisher is recorded, the current origin judgments of the source's standing (`source.assess`), and whether the claim origin is traced for none, some or all of the observations read from it. A source whose recorded origin is weaker than Y's (Y judged, X not; Y traced, X not) gets no warning, and nor does one whose origin is stronger: the tool compares what is recorded and never which source is right. One warning per discounted source, naming every such Y.
5. *The words.* "the statement calls SRC [authored_data]: "update.txt" "unverified", but the answer also rests on SRC [authored_data]: "source.txt", which has the same recorded origin: no producer or publisher recorded, origin not judged, claim origin traced for none of its observations. Hold both to one standard: a limit both share is stated once, as a caveat (investigation conclusion amend CONCL --add-caveat TEXT --reason TEXT), and the answer follows the evidence. If the sources do differ, record how (a source.assess origin judgment, or origin.trace on its observations)." In `report check` it opens "the Summary calls …" (or "the Answer"), sits at the line of the discount, and points the caveat "under Limits, and on the conclusion with conclusion amend --add-caveat". A source or a relied-on source withheld from the report's audience is left out.
6. *Caveats too.* A caveat that discounts only one of two sources with the same recorded origin state is the same unequal standard ("update.txt provenance and author unverified" while `source.txt`, equally unknown, gets none). Each caveat, and under `## Limits` each paragraph or list item, is read on its own, with the same word list, targeting and equal-state rule. A caveat that also names the other source states the limit they share and does not warn; nor does a source that another caveat discounts too. The words differ, because the limit is already a caveat: "the caveat "…" calls SRC [authored_data]: "update.txt" "unverified" and names only it, but the answer also rests on SRC [authored_data]: "source.txt", which has the same recorded origin: …. Hold both to one standard: name both in one caveat, as a limit they share, or record how they differ (a source.assess origin judgment, or origin.trace on its observations)." In `report check` it opens "the Limits item calls …", at the discount's line.
7. *Never a refusal.* Nothing is refused, stored or gated; `report check` still passes with warnings.

Measured on the close3 texts: the statement and answer-section rule reaches the hedges that name the source in the answer (1202 r0004's final statement, 1203 r0007's amended statement and Summary, 1204 r0010's Answer). Most other runs named the source only in a caveat ("update.txt provenance and author unverified", "the unverified update.txt lab addendum (src-nkp)", "update.txt (src-2u4, unattributed, unverified)"), so the lead decided caveats are read too (item 6); that reaches 4 more of the 8. A generic hedge naming no source (1204 r0008) is bn-1s06's warning.

Tests: core `unequal_discount` (the word list; which source a discount is aimed at, across a clause, both named, none named, a longer file name); CLI `unequal_discount.rs` (`an_answer_that_discounts_one_of_two_alike_sources_warns`): `conclusion add` warns with the full text; `conclusion amend` warns for a backticked ID; no discount word, or a limit stated for both, does not warn; `report check` warns at the Summary line and not for a firm Summary; a caveat that discounts only `update.txt` warns with the caveat words, and one that names both sources does not; a `## Limits` item that names only `update.txt` warns at its line, and one that names both does not; once `source.txt`'s origin is judged, neither the amend nor the report check warns.

## Addendum: only the raiser withdraws an objection (bn-7nnv, 2026-12-04)

Found in the close2 co-run (985cce35): of 10 objection withdrawals, 8 were by `agent:investigator`, the answer's author, of objections `agent:reviewer` had raised, often in batch files. The reasons were sensible (a shared limit, recorded as a caveat), but the author dropped the reviewer's objection alone: nothing reviewed the withdrawal, and nothing in the report named it. Since bn-3t9d, `next` gives the author honest routes instead: amend the answer for the objection, then a review by another reviewer or a disclosed self-review that answers it with `--answers OBJ`; the report then names the earlier reviews. The other 2 withdrawals were by the reviewer, of its own objections, citing the same-standard rule above; that is intended.

Decision (the lead's, under the owner's delegation):

1. *Withdrawing is the raiser's act.* `objection.withdraw` commits only when the command's actor is the objection's raiser: the `created_by` of the Objection record, the actor of its `objection.raise`, which no later revision changes. Any other actor is refused with `GATE_FAILED` at `/objection_ref`, before anything is written. A human operator who runs the command under another actor is that actor; there is no exception.
2. *The refusal names the honest route.* The message names the raiser, the objection and the actor that ran the command, and says what to do instead: amend the answer for it (for a Conclusion, `conclusion amend CON --add-caveat TEXT --reason TEXT`, when the objection names a limit the answer should carry; for another subject, change that record), then record a review that answers it (`review submit SUBJ --verdict supports --method TEXT --isolation ISOLATION --answers OBJ`); `next` lists the review routes open to the actor.
3. *One path.* `batch` lines and JSON transactions run the same operation, so the refusal applies there too; a refused batch line commits nothing of its batch.
4. *Unchanged.* `objection.resolve` keeps its rule (evidence, or the review that answered it) and may still be run by any actor (superseded by the bn-2e02 addendum below). The bn-3rck warning, which points an unobtainable would-settle at `objection withdraw`, is printed only to the raiser in the receipt of its own `objection.raise`; it now says "withdraw your objection". The help of the objection commands and the `objection.withdraw` catalog entry say who may withdraw.

Tests: CLI `objection_rounds.rs` (`only_the_raiser_withdraws_an_objection`): the author's withdrawal of the reviewer's objection is refused, as a noun command and as a batch line, with the route in the message and the objection still open; the raiser's own withdrawal commits, and the refused batch writes nothing of its batch. Tests that withdrew another actor's objection now withdraw as its raiser (`an_objection_names_what_would_settle_it`; in `objections.rs` the attributed withdrawal by `agent:raiser` is of an objection `agent:raiser` raised).


## Addendum: resolving someone else's objection takes another reviewer (bn-2e02, 2026-12-04)

After bn-7nnv closed `objection withdraw`, `objection resolve` was the same hole: any actor could resolve with `--evidence` (any current evidence, even what the answer already cites) or with `--review` (checked only for the same subject, not verdict or reviewer). In the 2026-12-04 dev co-run, `agent:investigator`, the answer's author, resolved 10 objections `agent:reviewer` had raised. Most came right after a real amendment, but no reviewer checked the fix, and the report listed the resolution without who made it.

Decision (the lead's, under the owner's delegation):

1. *The raiser may resolve as before*, with evidence, a review, or both.
2. *Another actor resolves only on a review by someone else that supports the answer and answered the objection.* The cited `review_ref` must be current, have verdict `supports`, cite the objection in its `objection_refs`, and have been recorded by an actor other than the one running `objection.resolve`. `evidence_refs` may be cited beside it but never stand alone. The rule compares the reviewer with the acting actor, not with the answer's author: if the author resolves, the reviewer must be someone else; if a third actor resolves on the author's own supporting review, that review is the author's disclosed self-review (bn-3t9d), the same as if it had been submitted with `--answers`. "Answered the objection" rather than "any supporting review" because a supporting review must cite every open objection on its subject (ADR 0017), so a supporting review that does not cite this one predates it and checked nothing about it.
3. *The refusal names the honest route.* `GATE_FAILED` at `/review_ref` when a cited review falls short, saying what it lacks (`REV does not support.`, `REV does not answer OBJ.`, `REV was recorded by ACTOR too.`), otherwise at `/objection_ref`; nothing is written. The message names the raiser, the objection and the acting actor, the rule, and the route bn-7nnv gives: amend the answer for it, then `review submit SUBJ --verdict supports … --answers OBJ`, as `next` lists.
4. *One path.* Batch lines and JSON transactions run the same operation; a refused batch line commits nothing of its batch.
5. *Unchanged.* A supporting review with `--answers` resolves the objections it answers in `review.submit`, whoever records it, including the author's disclosed self-review (bn-3t9d). Through the CLI, `--answers` on a supporting review always resolves, so another actor's `objection resolve --review` matters only for a review recorded as a JSON transaction without `objection_resolution`.

Tests: CLI `objection_rounds.rs` (`only_the_raiser_resolves_an_objection_without_another_reviewer`): the author's resolution of the reviewer's objection is refused on evidence the answer cites and on an objecting review that answered it, as a noun command and as a batch line, with the route in the message, the objection still open and nothing of the batch written; the raiser resolves another objection on evidence; after an amendment, the author's self-review with `--answers` resolves the first. `a_resolution_by_another_hand_still_stales_the_review` and `an_objection_names_what_would_settle_it` now resolve as the raiser. In `objections.rs`, `agent:resolver` still resolves an objection it did not raise, on a supporting review by `agent:investigator` that answered it: the allowed path.


## Addendum: the same standard before the review is recorded (bn-185e, 2026-12-04)

Found in the close3 co-run: 8 of 18 CLI runs hedged a correct answer because the agents discounted the late source (update.txt) as unverified, though the case recorded the first source's origin the same way (no judgment, no claim-origin trace). Six runs had an objection resting on the late source's origin, and the revisers answered each one by weakening the answer. The bn-3rck warning above says that such a shared limit is a caveat. But reviewers ran `objection raise ... && review submit ... && touch reviewed.ready` as one shell line, so the warning printed after the review was recorded. Chained raises were never withdrawn. The standalone raises were the ones withdrawn.

Decision (the lead's, under the owner's delegation):

1. *The sources before the review.* `brief` of an open case lists, once, the sources that the review bases of its answers still to be reviewed rest on (a candidate or review-ready Conclusion, a proposed Decision, a submitted or review-ready Report). The basis is `required_read_set` and the subject itself. The sources are listed beside the case's other current sources, with the bn-3rck rows. In JSON, this is `source_origins` (the `SourceOrigins` shape of `show` of an objection), `source_origins_for` (the answers' IDs) and `same_standard`, the rule's sentence. In text, it is a `source_origins  for IDS  ROWS` line after the outcomes and a `same_standard` line. The rule is given when more than one source is listed or counted, also when the answers cite them all: an objection to one source for a limit it shares with another holds the sources to unequal standards, whichever sources the answer cites. The brief lists at most four rows, cited sources first, and counts the rest, because the rows sit in the bounded envelope. The rows are given once, not per outcome: the first version, which gave them per outcome, pushed outcomes and every evidence item out of the walkthrough briefs. An answer whose content the audience may not read adds nothing, and a closed case gets no rows.
2. *The same in the review dry run.* `review submit --dry-run` (and a batch `--dry-run` with a review line) warns with the subject's rows and the rule. It also says what an objecting review will ask. A committed review's receipt does not repeat them.
3. *An objecting review answers for each new objection.* `review submit --verdict objects` must say, for each *new objection*, whether the evidence that would settle it can be obtained in this case. A new objection is an open objection that the same actor raised on the subject after their last review of it, or that an earlier line of the same batch raises. Objections the review cites with `--answers` are not new. The flag is `--obtainable OBJ_ID=yes|no`, once per new objection. `OBJ_ID` may be `@LABEL` for a batch item. A bare `yes` or `no` is allowed when there is exactly one new objection. A missing answer refuses the review with `INVALID_INPUT` at `--obtainable`, and nothing is written. The one-line fix names the objection and both forms: `--obtainable OBJ=yes` keeps it as an objection, and `--obtainable OBJ=no` records it as a caveat of this review instead. An answer for an objection that is not new is refused (superseded by the bn-2zn3 addendum below: one on the subject is ignored with a note), as is `--obtainable` with another verdict.
4. *`no` is the existing caveat, in the same transaction.* The objection's statement, with what would settle it, is appended to the review's `caveats` ("STATEMENT (what would settle it cannot be obtained in this case: WOULD_SETTLE)"). For a committed objection, the same transaction runs `objection.withdraw` just before `review.submit`, by its raiser (the bn-7nnv rule holds, since the reviewer raised it), with a fixed reason. For an objection that an earlier line of the same batch raises, the batch leaves that raise out, so the objection is never recorded, and the receipt names the line ("Line N: not raised; line M records it as a caveat of its review."). `objection.withdraw` takes a committed revision, so it cannot name a batch item, and an objection that is never raised is closer to the rule anyway. `objection raise` lines may now take a label for this. An `--atomic` batch whose review line is refused writes nothing, the raise included. A partial batch writes the raise and lists the review line. That line can be resent with `--obtainable @LABEL=...`, since a written item keeps its label. When every new objection became a caveat, the receipt says that a review with no remaining objection can support the answer with those caveats.
5. *CLI only; the record shapes are unchanged.* `review.submit` and `objection.withdraw` are unchanged for JSON transactions and MCP. The question is asked where agents type the review. The sealed and spent trial material, which uses JSON transactions, is unaffected. No gate, gap rule or stored field changes.

Tests: CLI `same_standard_before_review.rs`. `brief` lists both sources of a two-source answer, for that answer, with the rule, in text and in JSON at compact and standard level. The review dry run carries the rows, the rule and the question, and a committed review does not. An objecting review without `--obtainable` is refused with both forms and writes nothing. `no` withdraws the objection and adds the caveat in one write. An objection raised before the reviewer's last review is not new, and a bare `yes` keeps the only new one open. No new objection needs no flag. Another actor's objection is not the reviewer's to answer. `--obtainable` with `inconclusive` is refused. In a batch, `--atomic` writes nothing when the review line lacks the answer; with `@x1=no` the raise is left out and the review carries the caveat; a partial batch writes the raise, and the resent review line withdraws it through its label. Existing tests whose objecting reviews follow the reviewer's own new objections now pass `--obtainable`.

## Addendum: --obtainable for an earlier objection is a note (bn-2zn3, 2026-12-05)

Found in the close4 eval: about 6 second-round reviewers passed `--obtainable` for objections raised in their own earlier review and were refused, for example "--obtainable obj-X=…: obj-X is not an open objection you raised … since your last review". Each retried without the entry and succeeded, at a cost of one call each. The refusal protected nothing: the reviewer already said in the earlier round whether that objection could be settled.

Decision (the lead's, under the owner's delegation):

1. *Ignored, with a note.* An `--obtainable OBJ_ID=yes|no` entry that names a recorded objection on the review's subject, in the case, that is not new in this review is ignored. The review is recorded as if the entry were absent, and the receipt carries one note: "--obtainable OBJ_ID=yes is ignored: OBJ_ID is not new in this review; you raised it in an earlier review, and it stands as an open objection on SUBJECT. --obtainable answers only for objections new in this review." Another actor's objection says "ACTOR raised it before this review"; an objection that is no longer open says its status ("and it is withdrawn") instead of "stands".
2. *`no` names the withdrawal.* `no` does not withdraw an earlier objection or add a caveat: that round has passed, and a withdrawal needs a reason. For an open objection the reviewer raised, the note ends with the command, as the CLI would run it: "If what would settle it cannot be obtained, withdraw it with a reason: investigation --workspace WS --case CASE objection withdraw OBJ_ID --reason 'What would settle it cannot be obtained in this case.'" For another actor's objection it says only its raiser can withdraw it and names `--caveat TEXT`.
3. *Still refused.* An `OBJ_ID` that is not an objection on the subject is refused at `--obtainable` with `INVALID_INPUT` ("OBJ_ID is not an objection on SUBJECT; --obtainable answers only for objections on it that are new in this review (…)"). A new objection still needs its answer. A bare `yes` or `no` with no new objection is still refused. `--obtainable` with another verdict is still refused.
4. *CLI only.* No record shape, operation or gate changes.

Tests: CLI `same_standard_before_review.rs` (`obtainable_for_an_earlier_objection_is_a_note_not_a_refusal`): in a second round, a review naming only the earlier objection is refused for the unanswered new one; an objection on another record is refused and nothing is written; the earlier objection named with `no` and the new one with `yes` records the review, with the note and the withdraw command, both objections open and no caveat added; the command from the note withdraws it. In `an_objecting_review_says_whether_each_new_objection_can_be_settled`, naming the withdrawn first objection beside a bare `yes` now records the review with a note that it is withdrawn.

## Addendum: an objection can say the answer claims too little (bn-2pad, 2026-12-05)

Found in close5: reviewers objected only to over-claiming, and objections withdrawn as not obtainable (bn-185e) ended up as hedges in the statement. Decided by the worker under the lead's delegation; the details are in the [ADR 0035 addendum](0035-the-agent-writes-the-final-report-and-the-tool-checks-it.md) of the same date.

1. *Both directions.* The review and objection help, `brief`'s `review_grounds`, the review dry run and the independent route's purpose say that a review checks the answer against its cited evidence both ways: it claims more than that evidence supports, or less (a hedge with nothing recorded against the answer). An objection records an under-claim like any other; no objection field changes.
2. *A not-obtainable caveat is a limit.* The `--obtainable OBJ=no` receipt adds that the caveat is a limit of the answer, which `report draft` lists under Limits, and that the statement need not weaken for it unless evidence contradicts the answer. The rule of item 4 of the bn-185e addendum is unchanged.

## Addendum: a record against the answer that newer evidence answered (bn-ohe6, 2026-12-05)

Found in close5 and close6: three Final answers hedged on a current assessment that the first source's counter-case contradicts the leading explanation, recorded before the follow-up source explained the counter-case away (close5 1204 r0011, close6 1203 r0005; close5 1203 r0005 named the same record with `--contradiction`). Later assessments of the same hypothesis supported it on the follow-up's evidence, but nothing revised the first one, so the bn-2pad hedge warning correctly stayed quiet and the hedge stood. Decided by the worker under the lead's delegation; the hedge and the draft are in the [ADR 0035 addendum](0035-the-agent-writes-the-final-report-and-the-tool-checks-it.md) of the same date.

1. *The signal is structure.* An Assessment is answered when it is current, it contradicts what a live Conclusion affirms (as `answer_hedge::footing` reads it) or supports a rival the Conclusion keeps open, and another current Assessment of the same Hypothesis has the opposite relation (`supports` against `contradicts`) and weighs newer evidence: an Observation whose source (`origin_ops::acquisitions` of its basis Artifact) was first recorded after every source of the first Assessment's evidence, or, in a later record, the first Assessment's own evidence. The Conclusion's `contradiction_refs` must name neither the Assessment nor its evidence: an answer that names it holds it against itself. No text is read. Narrower signals miss the cases: a later observation on the same source or citing the old one exists in none of them (the explaining line of update.txt shares no record with the S5 observation), and close5 1204 r0011 recorded the old and the new assessments in one batch, so record order alone misses it; source order catches all three. A same-source rule (a later assessment of other lines of the same file) would flag ordinary mixed evidence and is not used.
2. *A finishing step that asks, never dismisses.* `assessment.answered_later` (`slice-gaps.v8`, step 1 `reasoning_missing`, one gap per Assessment) says "Assessment A contradicts H, which conclusion C affirms; B later weighs newer evidence the other way, and nothing revised A. Is it still current?" with two commands: `assessment supersede A --relation RELATION --evidence OBS… --reason TEXT --why TEXT` if it no longer stands, and `conclusion amend C --contradiction ID… --reason TEXT` (repeating what the answer names now) if it does. It is advice: no answer waits for it, and it stays after the answer is validated, since a supersede leaves the answer's words as they are. Until one of those is recorded the Assessment still counts against the answer. `next`, `gaps list`, `gaps explain` and the draft banner read the same step, so they agree; the banner words it on its own line ("… counts against the answer although a later assessment weighs newer evidence the other way: is it still current?").
3. *Support for a ruled-out rival is not a step.* An assessment supporting a rival the answer rules out, while a current assessment contradicts that rival, no longer counts against the answer (ADR 0035 addendum, item 1), so asking about it in `next` would be housekeeping in most runs (close4 11, close5 8, close6 7 such records; most debugging families read the first source's trace as support for the rival that the follow-up rules out). `report draft` still lists it with the supersede command.
4. *Measured* on the inv-arm final states of close4, close5 and close6 (18 runs each, copies): the step fires on 7 assessments in 7 runs (close4 1202 r0001, 1203 r0005, 1203 r0010; close5 1204 r0011; close6 1202 r0005, 1203 r0005, 1204 r0011). Five are the S5 counter-case of debugging-07, one a load-generator confound that a matched rerun answered (measurement), and one is not stale (close4 1203 r0010: an option's cost on one criterion and its fit on another, recorded from two sources, both still standing; the keep route ends it). close5 1203 r0005 is not reported: its answer names the S5 observation with `--contradiction`.

Tests: CLI `answered_later.rs`: an old contradiction answered by a later source is one step and one gap (supersede and keep commands; `report draft` line); superseding it ends the step and the hedge then warns as unhedged; naming it with `--contradiction` ends the step and keeps the hedge quiet; contrary evidence from the same source is not answered, but its own evidence weighed again later is; support for a rival ruled out on contrary evidence is not a step and does not hold the hedge, and without the contradicting assessment it still does.

Fixtures: no scenario, walkthrough or report golden reports the step or the answered hedge text. The rule version is in the check-set digest of the scenarios' recorded audits, so the four scenario workspaces were rebuilt (`scripts/vault-goldens.py --rebuild-workspaces`) and their goldens, the viewer canvases, the brief JSON golden and the walkthroughs' snapshot hashes follow (IDs and hashes only).
