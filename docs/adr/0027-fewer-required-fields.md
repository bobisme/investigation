# ADR 0027 – A quoted observation is valid by default, and a conclusion's significance is optional

Accepted with bn-h5r7 (experiment 6); 2026-11-30. Refines ADR 0023 and plan §6.3. [Default](../../crates/investigation-core/src/evidence.rs) · [CLI](../../crates/investigation-cli/src/shortcuts.rs) · [Conclusion shape](../../crates/investigation-core/src/review_ops.rs)

**Problem.** The owner asked whether the CLI asks for too much before it writes anything. In the dev transcripts, a write refused for a missing judgement costs a turn, and two fields cost turns while informing little:

- *Observation validity.* An observation recorded without `--validity` was `unknown`. An `unknown` observation cannot support or contradict, so the first assessment that cited it was refused (`GATE_FAILED`). In experiment 5h (157a8b6c, 96 haiku inv runs) this refusal came 29 times, 0.30 per run. The guide then taught `--validity valid` on every line, and agents passed it without checking anything. The value said "the agent copied the example", not "the agent checked the reading".
- *Conclusion significance.* `conclusion add` required `--significance`. The brief, the gap rules and the grader's rubric do not read it, and successors answer from the brief. The handoff and the vault show it, as "not recorded" when it is absent.

**Decision.**

1. *A quoted observation is valid by default.* When `observation add` has no `--validity` and quotes its source with `--lines` or `--quote`, the request carries `validity_default: quoted`. The core sets `validity: valid` only when the quote is verified against the source bytes; otherwise the validity is `unknown` and the marker is dropped. The stored observation keeps `validity_default: quoted`, so a reader can tell a default from a judgement. The brief and `show` print `validity valid (default: quoted)` while no one has judged the observation since. A statement that quotes itself (no `--lines`, no `--quote`) gets no default.
2. *A stated validity wins.* `--validity unknown`, `invalid` or `partial` on `observation add` records that value with no marker. `observation correct --validity …` records the author's judgement and clears the marker; a correction without `--validity` keeps the marker and re-checks the quote.
3. *A conclusion's significance is optional.* `--significance` is no longer required. An absent significance is the empty string, which the core accepts; whitespace alone is still refused. `--scope` stays required: it bounds the claim.
4. *A missing falsifier stays allowed and adds no gap.* `hypothesis add` never required `--falsifier`, and no gate refuses a hypothesis without one. The refusals that name `--falsifier` in the transcripts are `--limitations` on a hypothesis, which the repair turns into `--applicability`. A new gap would add a `next` item and no refusal would go away, so this change adds none.

**Rejected alternatives.**
- *Default every observation to valid.* An unquoted statement has no source check. The default rests on the core's quote verification, which is the check the evidence gate already relies on for extracted statements (ADR 0023, item 2).
- *Record the default in `quality`.* `quality` is free text. A typed, optional field is what a reader or a gap rule can test.
- *Make `--scope` optional too.* A conclusion without a scope reads as unbounded; the scope is where a successor learns the claim's limits. The owner kept it required.

**Consequences.**
- *Meaning.* `validity: valid` no longer always means "the recorder judged it". It means the recorder judged it, or the observation quotes its source exactly and no one has said otherwise; `validity_default` tells the two apart. A measurement keeps ADR 0023's rule: `observation.validity_context_missing` still needs `measurement.assess`.
- *Compatibility (ADR 0007).* The request and the stored body gain one optional field. Every request that was valid stays valid and means the same, except that an observation quoted by `--lines` or `--quote` through the CLI without `--validity` now records `valid`, where it recorded `unknown`. A `record --input` request without `validity_default` is unchanged.
- *Teaching.* The guide, help and agent instructions (v13) drop `--validity valid` and `--significance` from their examples and say when to pass `--validity unknown`.
- *Risk.* A default-valid observation can support a wrong conclusion that an `unknown` one could not. Experiment 6 counts the observations that defaulted to valid and checks the false promotions among them.

**Tests.** `noun_commands.rs`: `quoted_observations_default_to_valid`; the CLI goldens and walkthroughs that print a quoted observation's validity.
