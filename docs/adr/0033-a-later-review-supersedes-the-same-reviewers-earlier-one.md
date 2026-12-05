# ADR 0033 – A later review supersedes the same reviewer's earlier one

Accepted with bn-1m4q, 2026-12-02, by the lead's delegate. Follows the version discipline of [ADR 0023](0023-validity-context-applies-to-measurements.md) and the finishing steps of [ADR 0031](0031-next-leads-a-case-from-conclusion-to-close.md). [Supersession](../../crates/investigation-core/src/review_supersession.rs) · [Review submit](../../crates/investigation-core/src/review_ops.rs) · [Stall](../../crates/investigation-core/src/stall.rs) · [Tests](../../crates/investigation-cli/tests/review_supersession.rs)

**Problem.** In the notes-drop dogfood, a reviewer objected to the answer, gathered four pieces of evidence and then supported the amended answer. After that, `next` still led with a stale read set on the reviewer's first review. The later review had replaced it in substance, but there was no way to say so. Its second item was a stall warning about the reviewer's four evidence transactions, although the review right after them had read all four. Its third item named `schema assessment.supersede`, although `assessment supersede` is a noun command. `show CONCL` printed "Reviews: 3" without saying which reviews were current. `show --depth full` printed "omitted 8" without the command that lists them. `review submit --examined` refused the hypotheses the reviewer had read.

**Decision.**

1. *A review is superseded by a later review of the same subject by the same reviewer.* There are two ways:
   - *Explicit:* the later review names the earlier one in `supersedes` (`review submit --supersedes REV`). The submission is refused at `/supersedes/N` when the named review is of another subject, was recorded by another actor, or is already superseded. The refusal says why. Another reviewer's review always stays beside the new one.
   - *Implicit:* a later validation review cites, in `objection_refs` (`--answers`), an Objection that was raised in the earlier review (the objection's `review_ref`). Supersession then needs no flag. If several later reviews qualify, the first one recorded supersedes.

2. *Supersession is read, not written.* `investigation_core::review_supersession` derives it from the later review at read time. The earlier review is not revised. It keeps its revision, its verdict and its `status: submitted`. Records that cite it keep their citation, and the freshness index does not change (its rules version stays the same). The schema's `ReviewStatus::superseded` stays unused, because writing it would make every record that cites the earlier review see an end state.

3. *What a superseded review stops doing.* It raises no `review.stale_read_set` gap. The later review answers for the subject, and its own read set is what is checked. Supersession does not stop a superseded review from being cited by `conclusion validate`; the promotion gates judge that review as before.

4. *How reviews read.* Every view of a subject's reviews lists each review on one line, at every depth: its kind, verdict, recording actor and standing. The standing is `current`, `stale: obs-1 changed since revision 1`, or `superseded by rev-2`, with "(it answers an objection raised in this review)" for the implicit case. Standing uses the stale-read predicate of the gap rule. The JSON `review_independence.summary.reviews` gives `review_ref`, `kind`, `verdict`, `recorded_by` and `standing`, and each review entry carries `standing`. `show REV` prints `Standing:`. The final report's review lines add "Superseded by REV, a later review by the same reviewer."

5. *A review or objection that read collected evidence is a consequence of it (stall.v2).* For `case.collection_without_consequence`, the first revision of a Review or Objection is a consequence when its `read_set`, `materials_examined` or `evidence_refs` names an Observation, Run, Source or Artifact. This counts typed fields only, like every other stall consequence. The blindspot check of the same name moves to v2.

6. *`--examined` takes the rivals.* A validation review's `materials_examined` also accepts Hypotheses and Options. Reading the alternatives is part of a review. A rejected or retired hypothesis, or a ruled-out option, may be in the read set when the review examined it. Only the evidence kinds are used as the resolution evidence of the objections the review answers.

7. *Noun commands, not operation names.* Where `next` or `gaps list` suggests an operation that a noun command writes, it prints that command as a `Run:` line, with the gap's subject filled in and placeholders for the rest (`assessment supersede assess-1 --relation RELATION --evidence ID --reason TEXT`). The `Schema:` line is printed only when no command is given. The JSON keeps `schema_argv` and adds `commands`. Stall moves and stop-or-defer alternatives name the noun (`question add`, `case pause`).

8. *A bounded evidence list names the read that lists it all.* `show ID --all` lists every evidence reference of a Conclusion or Decision. Without `--all`, the first 16 are listed, and the text after `omitted N` gives the `--all` command (JSON `omitted_evidence_argv`).

9. *One version bump.* `GAP_RULE_VERSION` becomes `slice-gaps.v4` and `STALL_RULE_VERSION` becomes `stall.v2`. The check-set digest changes with them, so the scenario workspaces are rebuilt once.

**Consequences.**

- The dogfood sequence (objecting review, objection, amended answer, four evidence transactions, supporting review that answers the objection) leaves no stale-read gap and no stall in `next` (`crates/investigation-cli/tests/review_supersession.rs`).
- A reviewer who replaces their own supporting review with a new one names it with `--supersedes`. Without the flag, both stay current, and the older one can go stale.
- Vault review notes do not yet show supersession. The vault renderer is unchanged.

**Addendum (bn-32uz, 2026-12-04).** Item 7 named the gap's subject as the record to fill in. Two gaps read wrong that way. A `review.stale_read_set` gap's subject is the stale review, which `review submit` does not take, so `gaps list` printed `review submit SUBJECT_ID …`. And a gap that is also a finishing step got the bare operation, so a conclusion that needs review and still cites an older revision was offered a review that is refused until it is re-pinned, while `next` led with the re-pin (bn-1ut7). Now `gaps list` (and `gaps list --explain`) gives a finishing step's gap the step's commands, the same ones `next` gives. A stale review's gap gets `review submit SUBJ … --supersedes REV`, with SUBJ the record the review reviewed: the same reviewer's fresh review then ends the gap. Another reviewer drops `--supersedes`. The gap rules are unchanged (`slice-gaps.v6`). `crates/investigation-cli/tests/finishing_steps.rs` checks both.
