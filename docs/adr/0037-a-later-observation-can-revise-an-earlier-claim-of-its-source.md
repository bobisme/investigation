# ADR 0037 – A later observation can revise an earlier claim of its source

Proposed with bn-dae3, 2026-12-06, by the lead under the owner's delegation; accepted and implemented the same day (items 1–3 and 5 with bn-dae3, finishing rules `slice-gaps.v9`; item 4 with bn-15gx, agent instructions v23). Adds one optional field to an Observation (ADR 0007: additive) and one finishing step. Refines the claim-origin model of the schema ("Claim origin and dependence") and the finishing steps of [ADR 0030](0030-finishing-steps-and-answered-objections-keep-their-records-current.md) and [ADR 0031](0031-next-leads-a-case-from-conclusion-to-close.md).

**Problem.** A source can take back its own claim. Logs are corrected by later runs, ledgers by later entries, threads by later posts. The case records each passage as an Observation, and each quote is accurate: the source did say both things. Nothing in the case says that the second passage revises the first, so a conclusion can rest on the first and never meet the second.

The fs-quality dogfood case (bn-1a7s: frankensearch's relevance ledger, a 533-record thread, seven recording sessions) shows it twice. The independent review found both, and only by grepping the retained source files:

1. *A headline figure the ledger later withdrew (objection `obj-1mg`).* An observation quoted the ledger's "+12/+13 percent over BM25" for the recommended stack. A later entry says that baseline used a naive tokenizer and gives about +6.8 and +5.0 percent against a faithful one. Both passages were recorded, by different sessions. The conclusion cited the first.
2. *A status the ledger later corrected (objection `obj-2o3`).* An early entry described the hubness correction as not yet wired into the Rust engine. A later audit entry says it is wired into Phase-1. The conclusion's kept-open reason repeated the early status.

The existing tools do not fit:

- `observation correct` replaces the reading. The early quote is not misread; the source said it.
- `observation retract` removes the record from evidentiary use. The early claim is still evidence of what the source reported, and a successor should see that it was revised and by what.
- `origin.trace` records where a claim comes from (`original`, `restates`, `unknown`), not whether a later word of the same source revises it.
- An Assessment relates evidence to a hypothesis, not one observation to another.

**Decision.**

1. **A revision link on the later observation.** `observation add` and `observation correct` take `--revises OBS_ID` (repeatable) with a required `--revision-note TEXT`: what the later passage changes (withdraws, corrects, rescopes). The link is stored on the later Observation as `revises: [{observation_ref, note}]`, with the cited revision pinned like any reference. The later observation must cite a source; the revised one must be in the same case. Batch lines accept `@labels`. The earlier observation is not changed and gets no new revision.
2. **Reads show it from both sides.** `show` of the earlier observation lists `revised_by` (the later observation, its note and its quote's source location); `show` of the later lists `revises`. `explain` and the thread walk (`--under`) treat the link as a citation in both directions. `brief` and the delta list a revised observation with its reviser. `observation list` marks revised rows.
3. **Evidence use warns, and finishing asks.** A write that cites a revised observation as evidence (assessment, conclusion support, objection) warns (`observation.revised_by_later`), naming the reviser. A live Conclusion whose support cites a revised observation without also citing its reviser is a finishing step (`conclusion.rests_on_revised_claim`, in the reasoning-missing group): cite the reviser, or record why the earlier claim still holds (a caveat). It does not block validation by itself; the reviewer judges.
4. **Who records it.** Whoever records the later passage, normally the session that reads it. A recording session that sees "this corrects entry X" in its source should link the observation of X when one exists; `search --under` and `observation list --newest` find it. The agent instructions gain one sentence when this ships.
5. **Not a judgment of truth.** The link says the source revised its claim, not that the revision is right. Both observations stay valid evidence of what the source said; weighing them is the assessments' and the reviewer's job.

**Alternatives rejected.**

- *A note on the earlier observation.* Notes are free text; nothing reads them for finishing, and the earlier record would need a new revision for a fact that arrived later.
- *Retract and re-add.* Loses the history of what was claimed first, and retraction already means "this reading should not be evidence".
- *A new origin kind (`revised`).* Origin answers "where does this claim come from", which is unchanged; overloading it would mix dependence and revision in one judgment.
- *Detect it automatically.* Sources say "this corrects X" in too many ways; a heuristic would miss most and invent some.

**Consequences.** The two fs-quality objections become finishing steps before review instead of reviewer findings. Costs: one optional field, two read surfaces, one warning and one finishing step; recording sessions must notice and link revisions, which the instructions will say. Workspaces without the field read as before.

**Acceptance.** Tests over a case shaped like the fs-quality examples: a conclusion citing only the revised observation gets the finishing step; citing both, or adding a caveat that names the reviser, clears it. A dogfood check after it ships: rerun the recording of batches 3–4 and 6 of fs-quality on a copy and count whether sessions link the two known revisions.
