# Deliberately deferred features

This register mirrors plan §22 (revision 4, 2026-11-21) and records the later revision-4 deferrals alongside it. [Deferred work packages and commands](#deferred-work-packages-and-commands) adds the deferrals of plan revision 4.1 and of the build sequence (§19.2-§19.3), each with its plan citation. REL.03 uses this register as the source for the release's public deferred-feature list ([draft release notes](../notes/release/DRAFT-release-notes.md)). Deferred means absent from the implementation contract until its stated condition is met; it is not a hidden stub or a successful no-op. Revisit a binding decision only for an observed conflict, with a recorded ADR and corresponding tests.

| Deferred feature | Why / entry condition |
|---|---|
| Mandatory domain-specific adapters | Would violate dependency inversion; consumers integrate the neutral contract separately. |
| Core action runner or model integration | Existing tools/harnesses already act and reason; this is an evidence/decision system. |
| Full design/architecture generation | Evaluating designs is in scope; creating them is done by existing agents/other software. |
| Auto-calibrated Bayesian scores / mandatory multi-agent debate | Requires actual calibration/evidence of improved decisions; agent independence is not guaranteed. |
| Executable methodology plugin system | Start with declarative cards and schema-bound properties; code execution would enlarge trust surface. |
| General-purpose property graph database | Typed objects and SQLite relations sufficient; wait for measured need. |
| Mandatory vector search | FTS + exact provenance first; embedding optional later. |
| Autonomous blindspot agents or universal semantic gap detection | Core supports deterministic structure checks and external attributed challenge reviews; no LLM or false completeness guarantees. |
| Automatic method-pack self-improvement / cross-case doctrine promotion | Retrospectives are case-scoped; a future explicit, reviewed and sensitivity-aware pack-authoring workflow may adopt proposed lessons. |
| Distributed CRDT multiwriter or cloud case sync | Need real conflict policy, identity and consistency semantics; local multi-process first. Plan §10.8: V1 rejects diverged journals and supports inspecting or importing external evidence, or forking a case (`investigation archive fork`); a distributed design needs branch identity, causal parents, semantic conflicts, read-set validation, idempotency scope and reconciliation specified separately. |
| Always-on daemon or generic local REST API | The CLI suffices initially. `investigation web` (ADR 0025) is neither: it runs in the foreground, answers only its own page with a private, unversioned JSON format, and never writes. Plan §22 also names an optional stdio MCP server, which was withdrawn (W13, below). |
| Full automatic two-way Markdown editing | Withdrawn: [ADR 0043](adr/0043-remove-the-markdown-vault-projection.md) removed the Markdown vault projection; records change only through typed operations. |
| Required viewer plugins | Withdrawn with the Markdown vault projection ([ADR 0043](adr/0043-remove-the-markdown-vault-projection.md)); `investigation web` and `export --kind web` need no viewer of their own. |
| Formal custody or authenticity attestation | Hashes are integrity checks, not legal authentication; add verified trust anchors only for actual need. |
| Event-text physical purge workflow and remote-copy revocation | Requires separate epoch/redaction/archive semantics; don't mislabel a retraction as erasure. Entry condition: a specified and tested workflow that builds a sanitized new storage epoch or archive, keeps a redaction audit and mapping without the secret, accounts for blobs shared across cases and archive pins, and states which historical replay guarantees changed. Until then `investigation workspace exposure` diagnoses where the text lives and `investigation docs exposure` documents rotation and the manual restore or fork remediation. Distributed copies cannot be recalled automatically. |
| Universal model of economic decision utility | Costs and preferences are context-specific; versioned criteria/assumptions suffice initially. |
| Typed `causal_role` tags on records | The `causal-structure` card teaches roles and the `failure_only_selection` check is adopted. Defer typed tags until trials show agents fill them meaningfully rather than mechanically. |
| Selector exporters (including Web Annotation interchange) | The mapping is documented; implement an exporter only when a consumer needs interoperable serialized selectors and its validation behavior can be specified. |
| Receipt exporters (including in-toto/DSSE) | Receipt semantics and standards are documented; implement export only for a concrete consumer and a defined trust/verification boundary. |
| Formal receipt signature verification, and the `externally_attested` chronology it would support | Receipts are structure checked only: the highest recorded level is `structure_checked`, and `signature_verified` and `externally_attested` are never recorded (see [Executor receipts and chronology](recording.md#executor-receipts-and-chronology)). Hashes are integrity checks, not authentication. Revisit only with a concrete trust-anchor and verification requirement, and a defined binding of the execution event's ordering. |
| PDF export | Optional later exporter; revisit when a demonstrated audience or workflow requires it and accessibility/layout can be qualified. |
| Semantic embeddings | Exact provenance and FTS are the baseline. Revisit only when a measured retrieval gap remains and embedding provenance, privacy and offline behavior are specified. |
| Large and archived captures | The alpha retains bounded snapshots. Revisit with the streaming and archive suites. |
| Automatic qualification of named statistics and sampled measurements | Require typed observation evidence for the chosen statistic and denominator. Comparisons can already record these as attributed claims. |
| Reclaim abandoned import preparation | Capture preparation runs outside the commit lock. Revisit with an explicit ownership and expiration protocol. |

## Deferred work packages and commands

Plan §19.3 puts Milestone C (W08, W11, W12, W14, W17) in the first release. The rows below are outside it. None of them is in this binary as a stub: a command the plan names for them is absent from `investigation --help`, and the binary refuses it as an unrecognized subcommand with `INVALID_INPUT`, `commit_status: not_committed` and the repair `investigation --help --format json`.

| Deferred feature | Plan citation | Why / entry condition | Tracker |
|---|---|---|---|
| Typed MCP frontend (W13): the `mcp` command over stdio, its read-only mode, the `core` and `expanded` tool profiles and MCP resources | Revision 4.1 note (2026-11-23); §9.7; §19.2 row W13; §19.3 Milestone C; §20.7 ("when MCP is included in the release") | Withdrawn. Owner decision, 2026-12-21: no MCP frontend will be built. The CLI, learnable from `--help` alone (W17), is the agent interface. The placeholder crate was removed (bn-2100). | bn-17k |
| Optional viewer companion plugin (W15), including the companion install and uninstall of §13.3 steps 2-4 | §19.2 row W15; §19.3 Milestone D; §13.3 | Withdrawn: [ADR 0043](adr/0043-remove-the-markdown-vault-projection.md) removed the Markdown vault projection the companion would have extended, together with `vault obsidian-setup`. | bn-tjq, bn-3cm |
| Local action claims, extension SDK conveniences, pack-authoring docs, and packaging and portability beyond the qualified platform (W16) | §19.2 row W16; §19.3 Milestone D | W16 depends on W14 and on a demonstrated need, recorded per item before it is built (bn-fpa3). Acceptance: no duplicate external effects claimed, and platform gates reported correctly. The release candidate package exists for Linux x86_64 with glibc only ([packaging](packaging.md)); other platforms are unqualified ([support matrix](support-matrix.md)). | bn-3mg |
| A complete recovery archive that includes unfinalized capture staging | §10.7 | The plan has the archive refuse or wait until those Runs are finalized or recovered as interrupted; "a later consistent staging-snapshot protocol may include them". `investigation export --kind workspace-archive` is refused while capture staging holds evidence the journal does not reference (`workspace_archive.rs::an_archive_is_only_for_the_restricted_audience_covers_every_case_and_waits_for_staging`). Entry condition: a specified and tested staging-snapshot protocol. | — |

The baseline tool must report unsupported/deferred operations honestly. It must not accept a command as successful when the requested feature is absent.
