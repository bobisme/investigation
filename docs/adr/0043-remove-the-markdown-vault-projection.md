# ADR 0043 – Remove the Markdown vault projection

Accepted with bn-2ter; 2026-12-21. Supersedes [ADR 0009](0009-incremental-vault-render.md), [ADR 0012](0012-batched-vault-durability.md), [ADR 0019](0019-canvas-files-known-by-content.md) and the vault item of [ADR 0004](0004-product-boundaries.md). Completes the replacement [ADR 0025](0025-investigation-web.md) began.

**Context.** Plan §12 made a generated Markdown vault, readable in a desktop viewer, the way people read a case: notes, Bases and Canvas files rendered from a verified snapshot, with drift detection, reconciliation, conflict copies, an existing-vault mode, a review-vault export and a viewer-settings command. ADR 0025 made `investigation web` the way people read a case, and `export --kind web` gives the same records as static pages. The vault was kept beside them, so every record view had two renderers. It also brought a publisher with its own durability rules (ADR 0009, 0012, 0019), a viewer release to qualify, and a load test measured in hours.

**Decision.** The projection is removed:

- the `vault` command group (`render`, `status`, `conflicts`, `reconcile`, `copy-map`, `remove`, `unrelease`, `clean-conflicts`, `snapshot-note`, `note-snapshots`, `obsidian-setup`), `export --kind review-vault`, `workspace config set|unset` (which set only vault settings), `workspace doctor --viewer-release` and the vault section of `workspace doctor`;
- the publisher, manifest, drift and reconcile code, the canvas and Bases writers, the vault render step of `workspace migrate` and of `archive restore|fork`;
- the golden vaults, the viewer plugin and settings folders (`plugin/`, `obsidian/`), the viewer UI and vault load scripts, `docs/obsidian-sync.md` and `docs/vault-load.md`.

`investigation web` and `export --kind web` are the human surface. Reports and the handoff are unchanged.

What stays in `investigation-render`, and why:

- the record-note planner (`note`, `plan`, `records`, `layout`, `templates`, `snapshot`, `policy`, `evidence`). `export --kind web` builds each record's section from the note this planner gives for it, through `export/review_vault.rs`, which no longer is an export kind of its own. `RENDERER_VERSION` still names the planner's output (`inv.vault-renderer.v40`), and a change to that output changes the web pages. The old names are kept to keep this change small; renaming them is cosmetic.
- `human_files.rs`, reduced to reading the human folders of a left-over `vault/` for a workspace archive.

**Compatibility rules.**

1. *Old workspaces open, replay and verify.* No journal byte, event shape or operation changes. `annotation.add` still accepts `human_file` (the bytes of a person's note, from the removed `vault snapshot-note`), so recorded snapshots replay; reports and the web export still list them for the audiences that may see them. The receipt's `projection.vault` stays in the v1 schema and is always `disabled`.
2. *An existing `vault/` is never deleted or required.* A workspace opens, checks and repairs its layout with or without one. No command writes, renders into or removes it. `workspace exposure --text-file` still searches it and the `local/conflicts/` area and `local/render-manifest.json` it left, under their old area names. A new workspace gets no `vault/`.
3. *A legacy `[vault_policy]` table is accepted verbatim.* It is never validated or interpreted and is kept when `init --import-root` rewrites the file. `workspace config list|get` neither list nor get its keys. An `existing_vault` it names is reported under `outside` by `workspace exposure` and never opened. `demo` drops the table from a fixture, so a demo workspace does not inherit it.
4. *Init flags fail loudly or not at all.* `init --no-vault` is accepted, hidden and does nothing, because what it asked for is now the default. `--existing-vault` and `--managed-prefix` are hidden and refused with `INVALID_INPUT`, naming the flag and the replacement, so they are never ignored silently.
5. *Archives.* `ARCHIVE_FORMAT` stays `inv.workspace-archive.v1`. An archive copies the human folders (`Notes/`, `Boards/`, `Inbox/`) of a left-over `vault/`, as before; its index sets `vault_enabled` when the workspace had one. Generated notes are never copied. A restore or fork of any archive, old or new, puts its human notes back under `vault/` and renders nothing.
6. *Migration* never changes a left-over `vault/`; the dry run says so.

**Consequences.** One renderer serves every record view. Plan §12, the W08 vault acceptance rows ([V1]-[V11], [V14], [V15]) and the W15 viewer companion lapse with the feature. The plan's tutorial (§17.5) keeps its `vault render` line as an erratum. The bench no longer measures renders. A person who relied on the vault's Bases or Canvas views reads the same records in the web viewer; a person's own notes stay where they were.
