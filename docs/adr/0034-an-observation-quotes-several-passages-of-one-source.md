# ADR 0034 – An observation quotes several passages of one source

Accepted with bn-uoo5, 2026-12-02, by the lead's delegate. Amends §5.4 of the plan ("a positional selector **and** a `text_quote`") and extends [ADR 0027](0027-fewer-required-fields.md) and the citations of bn-1sob. [Basis](../../crates/investigation-core/src/evidence.rs) · [Acceptance](../../crates/investigation-core/src/observation_ops.rs) · [Store proof](../../crates/investigation-store/src/evidence_read.rs) · [Citations](../../crates/investigation-render/src/citation.rs) · [Shortcut](../../crates/investigation-cli/src/shortcuts.rs) · [Tests](../../crates/investigation-cli/tests/more_quotes.rs)

**Problem.** One reading often rests on lines that are not next to each other: a checkout on line 1 and the release on line 4 of the same log, or a before and an after value in one file. An observation's basis held one selector and one quote. An agent had two choices. It could record two observations, which splits one reading and makes a conclusion cite both for one claim. Or it could quote lines 1–4 as one range, which cites lines that say nothing about the claim. `--lines 1,4` was refused, and the repair said to record one observation per line. The owner wants a report's Evidence block to cite each range by file and lines, with its own quote.

**Decision.**

1. *An additive list on the source basis.* `ObservationBasisRequest::Source` and the stored `ObservationBasis::Source` gain `more_quotes: [{selector, text_quote}]`: further passages of the same `artifact_ref`, in the order given. Each entry has its own positional selector and an exact quote (required for an entry). The list is serialized only when it is not empty, so every existing payload, stored body and receipt is byte-identical. The batch receipt's `observation_checks` gains `more_quotes: [{selector_validation, quote_state}]` on the same terms.

2. *Why additive.* A list that replaced `selector` and `text_quote` would change the published v1 request and every stored body. v1 allows additive optional properties that keep every valid request valid ([Compatibility](../schema-v1.md#compatibility)). The first passage stays where it was, so a reader that knows only `selector` and `text_quote` still reads the first passage correctly. The schemas are regenerated, and `check-v1-schemas.py --against` main passes.

3. *One accessor.* `ObservationBasis::quotes()` yields every `(selector, text_quote)` in order, the first passage first (`ObservationBasisRequest::quotes()` likewise for a request). Every reader uses it: the promotion gates of review, decision and explain, selector attestation, the receipt, the store's proof, the blindspot and gap rules, the citation projection, vault notes and tables, the report blocks, the handoff's long citations, `show`, `explain`, the brief, search summaries and the web viewer. No reader handles the first selector alone. A test cites two ranges and checks every read surface and gate for the second one.

4. *Verification.* Each entry is verified like the first: the store reads the same digest-checked bytes, resolves the entry's selector and checks its quote within it, and the proof carries one state pair per entry. Before any byte is read, the shape is checked: entries need a text value, a `text_lines` or `byte_range` selector of the first selector's type, the first selector's `artifact_digest` and a nonblank quote. Overlapping passages are refused with `OBSERVATION_QUOTES_OVERLAP` at `/basis/more_quotes/N` and a repair (merge them, or split them so no line is in both). Any refused entry refuses the whole operation, and nothing is written. A refusal names the entry by its index.

5. *The ADR 0027 default needs every passage.* `validity_default: quoted` applies only when every passage's quote is verified. Direct support likewise needs every selector verified against the retained bytes and every quote verified.

6. *One citation per passage.* The citation projection of bn-1sob returns, for each observation, one citation per passage, in order (`BTreeMap<Id, Vec<Citation>>`). Citations are never merged. `show` keeps `citation` (the first) and adds `more_citations`; `explain` keeps `cite` and `cite_read` and adds `more_cites` and `more_passages`; a brief item keeps `citation` and adds `more_citations`, and the brief's `citations` section has one cite line per passage. A report's Evidence block prints each passage's cite by file and lines, then its own quote: "… `pool.log` line 1, quote verified:" and then "And `pool.log` line 4, quote verified:". A vault note shows each further passage under "Further quoted passage N".

7. *The shortcuts.* `observation add --lines` repeats, one range per flag, in order. `--quote` repeats too: one `--quote` must lie within exactly one range, or one is given per `--lines` in the same order. A range that does not read, or that overlaps another, is refused at `--lines` before anything is written. `observation correct` takes `--lines` the same way. Without `--lines`, a correction keeps every current passage; a new `--source` or `--quote` on an observation with several passages is refused with a repair that asks for `--lines`, so no passage is dropped silently. The same lines work in a batch.

8. *Versions.* The renderer versions change because the formats can now show several passages: `inv.vault-renderer.v34`, `case-report.v19`, `analysis-report.v12`, `decision-record.v14` and `handoff.v10`. No existing fixture changes otherwise. `GAP_RULE_VERSION` stays `slice-gaps.v4`. The one gap rule that reads the basis (a selector or quote `not_found`) also reads `more_quotes` now, but no stored entry can be `not_found`: an entry's quote not found is refused at write, and an entry's `text_lines` or `byte_range` selector is either found or refused. The gaps of every acceptable record are the same as before.

**Consequences.**

- Forward compatibility: a binary built before this change refuses a request or a journal that carries `more_quotes` (its types deny unknown fields). As [ADR 0007](0007-v1-schema-freeze.md) says, the v1 rule covers the request contract, not reading newer workspaces with older binaries.
- A report on an observation with two ranges cites `pool.log` line 1 and `pool.log` line 4, each with its quote (`crates/investigation-cli/tests/more_quotes.rs`).
- `--lines 4,7` is still refused, and its repair now says to repeat the flag.
- `selector.attest` accepts the selector request of any passage. The displayed selector state is the first passage's unless a further passage is weaker.

**Alternatives.**

- *Replace the selector with a list.* Rejected: a breaking v1 change for every reader and every stored body.
- *A compound selector kind (a list of ranges in one selector).* Rejected: one quote cannot be verified across separate ranges, and a citation per range needs a quote per range.
- *Two observations.* Still possible, and right when the passages are two readings. It splits one reading across records that a conclusion must cite together.
