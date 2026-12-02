# Architecture decisions

| ID | Decision |
| --- | --- |
| [0001](0001-canonical-journal.md) | Canonical event encoding, hashes, and durable publication |
| [0002](0002-chain-scope.md) | Per-case chains and workspace command identity |
| [0003](0003-a-gate.md) | Paired pilot and iteration threshold |
| [0004](0004-product-boundaries.md) | Executable name, material closure, and supported durability claims |
| [0005](0005-milestone-a-qualification.md) | Alpha evidence, import, recovery, and qualification boundaries |
| [0006](0006-a-gate-catalog-disposition.md) | Pilot outcome and record-type disposition |
| [0007](0007-v1-schema-freeze.md) | Frozen public v1 contracts and compatibility (alpha replay withdrawn by ADR 0026) |
| [0008](0008-method-pack-security.md) | Method pack security and policy inputs at promotion gates |
| [0009](0009-incremental-vault-render.md) | Incremental vault render and the basis an unchanged note keeps |
| [0010](0010-verified-head-checkpoints.md) | Verified-head checkpoints for journal verification |
| [0011](0011-case-scoped-verification.md) | Case-scoped verification: a command verifies the cases it reads; reads share the coordination lock and writers are preferred (bn-2vek) |
| [0012](0012-batched-vault-durability.md) | Vault publication in durability batches, and unchanged files known by their status |
| [0013](0013-archive-restore-and-fork.md) | Archive restore and fork: verified staging, marker-last publication, and fork identity |
| [0014](0014-migration-framework.md) | Workspace format in the marker, ordered migrations with a verified backup, and historical fixtures (pre-release fixtures retired by ADR 0026) |
| [0015](0015-index-durability.md) | Index durability: the fully synced rollback journal stays, a rebuild syncs once and never inherits an old journal |
| [0016](0016-byte-canonical-journal-files.md) | Journal files are the exact bytes this program writes, and `repair journal` restores witnessed bytes |
| [0017](0017-supporting-review-answers-open-objections.md) | A supporting validation review must cite each open objection on its subject, or the objection is resolved or withdrawn first (bn-4job) |
| [0018](0018-review-refusals-name-the-read.md) | A `review.submit` refusal names the read that returns the review basis and withholds its values; promotion gates keep the §10.3 required set (bn-g2l6) |
| [0019](0019-canvas-files-known-by-content.md) | A generated `.canvas` file is written in the viewer's layout and known by its parsed content, so a viewer's re-save is not drift (bn-24y4) |
| [0020](0020-proposals-are-superseded-and-choices-made-eligible-first.md) | A proposed Decision is replaced by `decision.supersede` (a `defer` replacement withdraws the choice); a choice is made eligible before it is compared, and the accept refusal gives that order (bn-30vf) |
| [0021](0021-dispositions-keep-judgments-current.md) | A hypothesis disposition keeps the judgments about it current (freshness rules 8), an answered close resolves or lists each open question, and a question resolution may share the closing batch (bn-2xmp) |
| [0022](0022-refusals-name-what-the-field-needs.md) | Refusals name the expected values or nested type, the dependent field and the accepted kinds, and one attempt reports every refusal in the optional `error.additional_errors` (bn-29t7) |
| [0023](0023-validity-context-applies-to-measurements.md) | Validity context applies to measurements; a recorded `validity` is the recorder's statement, and the evidence gate names `partial` (bn-32z3) |
| [0024](0024-receipts-name-their-actor.md) | Every write's receipt names its actor and its source in the optional `attribution`, and warns when `AGENT` overrode the actor `init --actor` recorded (bn-2wct) |
| [0025](0025-investigation-web.md) | `investigation web` is a live, read-only, local case viewer that replaces the vault as the way people read a case; derivations live in one Rust view model, its JSON is private, and the 34 data gaps are sorted (bn-13ul) |
| [0026](0026-short-record-ids.md) | Record IDs are short `<prefix>-<base36>` terseid hashes, unique in the workspace and with no creation time; order comes from the journal, and ADR 0007's alpha replay no longer holds (bn-3sez) |
| [0027](0027-fewer-required-fields.md) | An observation quoted by `--lines` or a verified `--quote` is valid by default and records `validity_default: quoted`; a conclusion's `--significance` is optional; a missing falsifier stays allowed (bn-h5r7) |
| [0028](0028-final-report-answer-first.md) | The final report puts the answer first, quotes each piece of evidence under the claim it supports, names each rival with what ruled it out, and moves IDs and digests to an appendix; hand-written samples for owner sign-off (bn-32ad) |
| [0029](0029-conclusion-names-what-it-confirms-and-rules-out.md) | A conclusion names what it confirms (`--confirms`), rules out (`--rules-out`) and what would change it (`--would-change`); `investigation_view::account` derives the alternatives addressed, their reasons and the concerns at read time; `contradiction_refs` means recorded against the claim (bn-1amh) |
| [0030](0030-finishing-steps-and-answered-objections-keep-their-records-current.md) | Freshness rules 9, 10 and 11: finishing steps (an answered question, the retrospective, a settled objection, an earlier review round) do not stale what they finish; a supporting review resolves the objections it `--answers` and stays current for validation; `objection resolve`, `withdraw`, `list` and `assessment supersede`; a conclusion needs review when the hypothesis it confirms changes or ends, or its ruled-out rival changes, reopens or gains support, but not when the rival is disposed (bn-2lrc, bn-2zzv, bn-327l) |
| [0031](0031-next-leads-a-case-from-conclusion-to-close.md) | `next` leads a case from its conclusion to its close: nine finishing steps in the order of the work, each a gap with a runnable command when it can be taken now, ranked after every other gap; `next` JSON `finishing` and the batch receipt's `next_finishing_step`; `slice-gaps.v3` and `slice-next.v3` (bn-2p6n, bn-1kgm) |
| [0032](0032-one-batch-finishes-a-case.md) | A batch line that revises or reviews what an earlier line writes splits the batch into ordered transactions, each whole or not at all (`COMMAND_ID.part-N`); a refused part stops the batch (exit 8) and a resend replays the committed parts; `--atomic` refuses a split; a dry run checks part 1; `case close` lists every step left with its commands and a finishing batch; a refused waiver names what made the case material (bn-1ane) |
| [0033](0033-a-later-review-supersedes-the-same-reviewers-earlier-one.md) | A later review of the same subject by the same reviewer supersedes the earlier one, named with `--supersedes` or implied by answering an objection raised in it; read at read time, never written; a superseded review raises no stale-read gap and reads "superseded by"; a review or objection that read collected evidence ends a collection stall (`stall.v2`); `--examined` takes hypotheses and options; `next` and `gaps list` print noun commands; `show --all`; `slice-gaps.v4` (bn-1m4q) |
| [0034](0034-an-observation-quotes-several-passages-of-one-source.md) | An observation quotes several passages of one source: an additive `more_quotes` list on the source basis, each entry verified like the first and read through `ObservationBasis::quotes()`; overlaps refused; the quoted default needs every passage; one citation per passage on every read surface; `--lines` and `--quote` repeat (bn-uoo5) |
