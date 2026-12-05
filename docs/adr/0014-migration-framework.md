# ADR 0014 – Workspace format and migrations

Accepted with W11.15 (bn-10xc); 2026-11-24. Refines plan §3.6 and §10.7, and builds on ADR 0002, ADR 0010, ADR 0011 and ADR 0013. [Format](../../crates/investigation-store/src/workspace/format.rs) · [Migrations](../../crates/investigation-store/src/migration.rs) · [Store gate](../../crates/investigation-store/src/format_gate.rs) · [Orchestrator](../../crates/investigation-render/src/migrate.rs) · [Historical fixtures](../../fixtures/historical/README.md)

> **Command path (bn-3dri, 2026-11-28).** `migrate` is now `investigation workspace migrate`, and `check` is `investigation workspace check`. The decision below is unchanged.

**Problem.** Plan §10.7 asks for migrations that are versioned, reversible through a backup and tested against historical fixtures. It also asks that a newer required version stops writes and that an ordinary read never migrates. Before this change, the on-disk versions were scattered and none of them could stop a write. The marker had a single version, `inv.workspace.v1`. An unknown version refused every command, reads included. Each derived store had its own version: index 5, render manifest v0, renderer v25, `inv.blob-verdict.v1` and the kept-head format. Those stores are rebuilt when their version changes. Nothing recorded which layout a workspace was at, and a newer program had no way to tell an older one to leave its workspace alone.

**No migration was needed when this was decided** (format 2 is the first; see the addendum at the end). Every format written so far is read as it is. Legacy `inv.event.v0-alpha` events are upcast on read. Older indexes, render records, verdicts and kept heads are rebuilt. So this program ships an empty migration registry, and its workspace format is 1. The framework is exercised end to end by a test migration in `crates/investigation-cli/tests/migration.rs`.

## Decision 1: the format lives in the marker, as three numbers

`state/workspace.json` gains an optional `format` section, additive like `demo` and `fork`. A marker without the section is at format 1. `init` never writes the section, so a new workspace keeps the marker bytes that earlier builds wrote. Only a migration adds the section or changes it.

| Field | Meaning | A program that understands only formats up to N |
| --- | --- | --- |
| `version` | The format the workspace is at, which is the last migration applied | Above N: reads and writes it if both requirements allow |
| `read_requires` | The oldest format a program must understand to read the workspace | Above N: refuses every command, reads included (`WORKSPACE_FORMAT_NEWER`) |
| `write_requires` | The oldest format a program must understand to write the workspace | Above N: reads it and refuses every write (`WORKSPACE_FORMAT_NEWER`) |
| `migrating` | `from`, `to`, `plan_id`, `backup_export_id`, present only while a migration runs | Refuses every write (`MIGRATION_INCOMPLETE`); `check` fails |

The model is the filesystem feature set: compatible, read-only compatible and incompatible. The section is read leniently, before the strict decode of the marker. So a marker that a newer program wrote is explained, not only rejected. When a program may read a marker but may not write it, it ignores the fields it does not know. A future program must therefore raise `read_requires` for anything an older reader must not ignore. Programs from before this section existed deny unknown marker fields. They refuse a migrated workspace entirely, so they fail closed.

**Where writes are refused.** A write is refused in three places. Each place refuses with the reason, the versions and what to do next, and changes nothing:

- **The CLI.** Before any workspace command runs, every command that `read_only::EFFECTS` classifies as writing is refused. The exceptions are `export`, which only reads the workspace, and `migrate`.
- **The store.** Every journal commit reads the marker from disk under the coordination lock. This covers library callers, and a store that was opened before a migration started.
- **`init`.** `init` on an existing workspace is refused before it adds import roots.

Reads go on. `check` reports `WORKSPACE_FORMAT_NEWER` or `MIGRATION_AVAILABLE` as a warning, and `MIGRATION_INCOMPLETE` as an error. `doctor` relays these findings, and its JSON shows `format`.

## Decision 2: what a migration may change, and what it never changes

A migration (`investigation_store::migration::Migration`) has a number, `version()`. It runs on format `version() - 1`. It declares the areas it changes, and the `read_requires` and `write_requires` that the workspace has after it runs. Its `apply` must be idempotent. The `Registry` numbers migrations 2, 3, and so on, with no gaps and with requirements that never decrease.

- **May change** only the areas it declares:
  - `cache/`
  - `local/`
  - the generated vault notes and their render record, by rendering them
  - non-journal layout under `state/`

  Only the orchestrator writes the marker's `format` section.
- **Never changes:**
  - a case `genesis.json` or event file
  - a retained blob
  - a record, transaction or command ID, and so a receipt
  - `investigation.toml`
  - the human folders `Notes`, `Boards` and `Inbox`
  - `exports/` or an import root
  - the workspace ID

  The journal is canonical and append-only. If committed bytes ever had to change, that change would not be a migration. It would be a new journal format, written to a new workspace with an ID mapping, with the original archive kept (plan §10.7).

Before a migration publishes, the orchestrator checks that every case head and the owner configuration equal the backup's bytes, and that `check` passes. If any check fails, the migration does not publish. A hash chain that verifies to the same head has the same bytes, and `check` hashes every blob.

## Decision 3: dry run, verified backup, marker, apply, check, publish

`investigation migrate` is a dry run. It runs `check`, then lists the pending migrations in order, with what each one changes and what none changes. It prints a plan ID, which is a digest of these values:

- the workspace
- the from and to formats
- each migration
- the recovery head over every case head

The dry run writes nothing. `migrate --apply --plan ID` runs only the plan with that ID. If anything differs, it refuses before it writes. The steps are:

1. **Backup.** The command writes a W11.08 workspace archive of the planned heads. It is written by default to `exports/migration-<from>-to-<to>-<recovery head>`, or to `--backup DIR`, which must be new or empty. The command then verifies the archive as `archive verify` does, with a private restore and `check`. A backup that does not verify, or that holds other heads, stops the run before any change.
2. **Mark.** The command takes the coordination lock. If every case head still equals the backup's, it replaces the marker's format with one that holds `migrating`. The new marker is written to `state/tmp`, synced, and renamed over the old one, and then `state/` is synced.
3. **Apply** each migration in order.
4. **Rebuild** the index from the journal.
5. **Check**, as in Decision 2.
6. **Publish.** Under the lock, the command writes the new format without `migrating`. The CLI then renders the vault, as a restore does.

**Interruption.** A kill before step 2 leaves the workspace unchanged, and `check` accepts it. A kill from step 2 through step 6 leaves `migrating` in the marker. `check` then refuses the workspace and gives the `migrate` command, writes are refused, and reads go on. In both cases the same `migrate --apply --plan ID` finishes the migration:

- The plan ID does not depend on the marker.
- The backup is found again by its export ID, next to the default name, and verified again.
- The migrations run again.

A backup directory that an interrupted run left without a manifest is never removed. The next free name, `-2` and so on, is used instead. Test `a_migration_stopped_at_any_step_is_accepted_or_refused_by_check_and_a_retry_finishes` stops the run at every step.

**Reverse.** `archive restore BACKUP PATH` (W11.18) restores the workspace as it was before step 2. Every canonical file is the same, byte for byte, the marker included. Use the restored workspace in place of the migrated one, never beside it, because they share a workspace ID. The backup is never removed automatically.

## Decision 4: reads never migrate, and historical workspaces are kept forever

> **Amended by [ADR 0026](0026-short-record-ids.md) (2026-11-27).** The record ID format changed before any release, and the owner retired every workspace below with it: the three alpha pilot workspaces, the frozen v1 workspace, `fixtures/historical/` as a whole and `check-v1-legacy.py`. None of them is readable now, and no migration covers them. Until the first release, the migration tests run on synthetic workspaces that the test build writes in the current format (`crates/investigation-cli/tests/migration.rs`). The rule below applies again from the first release: its workspaces are kept forever.

`fixtures/historical/` held one workspace for each format written so far:

- Three `handoff/casework` directories of the alpha A-gate pilot. They had index version 1, and one had no case. `check-v1-legacy.py` checked them against the pilot archive.
- A frozen v1 workspace. It had blobs, a vault rendered by renderer v25 with its render record, human notes, blob verdicts and an index at version 5.

A `SHA256SUMS` test keeps every file of these workspaces unchanged. For each workspace, the tests check that it:

- opens and passes `check`
- returns every original receipt, and the original transaction when a request is sent again
- rebuilds its index
- renders, with the human folders byte-identical

The tests also check that `brief`, `show`, `next`, `check`, `migrate` and `doctor` change no file, and that the migration runs on these workspaces.

One distinction matters for "`brief` changes no file". Each entry in `cache/blob-verdicts` records the identity (device, inode, times) of the blob file it hashed. A copied workspace has new identities, so the first read of a copy hashes the blobs again and records verdicts. This is not a migration, and the test allows it once, only in that directory. After that, every read writes nothing. To make that hold, a verdict that is already recorded is no longer written again (`record_verdict`). Before this change, `check` rewrote every verdict on every run.

## Rejected alternatives

- **A separate `state/format.json`.** Every program released so far ignores an unknown file, so it would write a workspace in a newer format. The marker is the one file that every program reads, and that older programs refuse when it has unknown fields.
- **One version number.** One number cannot say "read, but do not write", so it gives either no forward compatibility or unsafe writes.
- **Migrate on open, or on the first write.** Plan §10.7 forbids silent migration. Also, a read would then need a backup, a lock and a rebuild.
- **A copy format just for migration backups.** The workspace archive already has verification, pinning, restore and fork (ADR 0013). A second format would need its own verification and its own reverse.
- **Reverse in place by rewriting the marker back.** This holds only for the marker. A migration may change other areas, and only the verified archive is known to be the state before the migration.
- **A plan ID that includes the marker.** A retry after step 2 would then need a different plan, which the person never reviewed.

## Consequences

- The marker is no longer written once. `migrate` replaces its `format` section by an atomic rename under the coordination lock. The workspace ID, the `demo` and `fork` sections, and every other field stay the same. A fork of a migrated workspace keeps the format.
- Every commit now reads the marker once under the lock, which is one small file.
- `check` JSON always carries `format`. Format 1 appears as `{"version": 1, "read_requires": 1, "write_requires": 1}`.
- `migrate` is a new command (`ReadUnlessFlag(apply)`). With the built-in registry it reports `current`.
- The first real migration adds itself to `Registry::builtin()` and raises `FORMAT_VERSION`. It needs a new directory in `fixtures/historical/` (recreated then; see the ADR 0026 amendment above) with a workspace from the last release. It must also make `init` write the new format. The full checklist is in the [migration module doc](../../crates/investigation-store/src/migration.rs). A unit test already keeps `FORMAT_VERSION` equal to the builtin registry's latest format.

## Addendum: format 2, report records (bn-2gmb, 2026-12-03)

The first real migration is `0002-report-records` (`ReportRecords` in the [migration module](../../crates/investigation-store/src/migration.rs)), for the written report record of [ADR 0035](0035-the-agent-writes-the-final-report-and-the-tool-checks-it.md) item 6 (`rpt-`). A program before format 2 cannot parse a report record's ID, so reading a workspace that holds one would fail as an integrity error rather than explain itself, and writing it would add records beside ones it cannot read. Format 2 therefore requires format 2 to read and to write (`read_requires` 2, `write_requires` 2): an older program refuses the workspace with `WORKSPACE_FORMAT_NEWER`.

- *Nothing on disk changes.* The migration touches `cache/` only through the orchestrator's index rebuild; `apply` writes nothing. The marker's `format` section is the change.
- *New workspaces start at format 2.* `init` writes `{"version": 2, "read_requires": 2, "write_requires": 2}` (`WorkspaceFormat::INITIAL`).
- *A format-1 workspace stays usable.* It is not `required_before_writes`: every write works as before, and `check` reports `MIGRATION_AVAILABLE`. Only a transaction that writes a report record is refused there (`MIGRATION_REQUIRED`, `GATE_FAILED`, with the `workspace migrate` command), so no report record can reach a workspace an older program may still write.
- *Checklist step 1 did not apply.* No release has been made, so no last-release workspace exists to keep in `fixtures/historical/`. The migration tests run on synthetic workspaces at format 2, one stripped to format 1 for the real migration, and the framework's test migration is now format 3.
- bn-317n (an older binary's amend silently drops fields it does not know) is the general problem this format avoids for report records; the addendum below addresses it for later programs.

## Addendum: a record with fields this program does not know (bn-317n, 2026-12-04)

**Problem.** A newer program may add an optional field to a record body without a format change: `kept_open` on a conclusion (bn-39v3) and `more_quotes` in an observation's basis (ADR 0034) were added this way. A frozen binary built at `82538bdf^`, before both, was run on a workspace that a current binary wrote (its marker stripped to format 1, as a workspace made before format 2 would be):

- `workspace check`, `show` and `brief` all pass. `show` of the observation prints only its first passage, and `show` of the conclusion prints the kept-open rival as "Not addressed".
- `conclusion amend` succeeds and writes revision 2 without `kept_open`: the amend is rebuilt from the fields the old program knows, so the rival silently returns to unaddressed.
- `observation correct` is refused, but only because the old observation types deny unknown fields, and the refusal reads as damage ("A stored Observation or Artifact record is invalid."), not as "use a newer program".
- `conclusion add --support` of that observation succeeds.

So the gap is general: whether an older program drops, keeps or refuses a field it does not know depended on how each operation happened to decode the body.

**Decision: fail closed.** This program refuses to write a new revision of a record whose current body holds a field it does not know (`GATE_FAILED`, message `RECORD_FIELDS_UNKNOWN: ...`, `error.expected.reason` `RECORD_FIELDS_UNKNOWN`, `error.actual` naming the record and the fields). Nothing is written, and the message says to change the record with the newer program. Reads are unchanged. The check sits in the one place every new revision passes through (`OperationContext::update`), so it covers an amend, a correction, a disposition and every other lifecycle change alike. "Knows" means the vocabulary in [`known_fields`](../../crates/investigation-core/src/known_fields.rs): every top-level body field of each kind, and the fields of an observation's `basis`. For the kinds with a reviewed basis it is that basis's substantive and lifecycle fields (`basis_fields`), which `basis_digest` already required to be complete. Debug builds check that every body this program creates or revises uses only that vocabulary, so the test suite keeps it complete; a new body field is added there in the same change.

**Why not carry unknown fields forward.** Carrying a field forward keeps its bytes but not its truth. A field changes what the record claims: `kept_open` decides whether a rival is addressed, and `more_quotes` is part of what an observation quotes. A program that does not know the field cannot check it against the rest of the new revision (an amend that rules out the rival kept open, a correction whose new selector no longer fits the other passages), cannot weigh it in its gates, and would record its own actor as the author of a revision whose content it never understood. It also cannot tell which unknown fields the person meant to drop. A refusal keeps the record exactly as its author wrote it, and costs only an upgrade.

**What this does and does not cover.**

- It protects records written by programs newer than this one. It cannot change what programs already released do with fields from this one or later ones; for them, a field that must not be dropped still needs a format change (below).
- Nested fields are checked only where listed (an observation's `basis`). A new optional field belongs at the top level of a body, in an object listed in `known_fields`, or in one that this program decodes with unknown fields denied.
- Creating a record that cites one with unknown fields is not refused: the citation pins a revision, which stays as written. A review of such a record is already refused, because `basis_digest` refuses an unclassified field.

**Format bumps stay the tool for older programs.** For a field that must not reach a program before this one, raise `write_requires` with a migration, as format 2 did for report records. `kept_open` and `more_quotes` predate this decision, and a program before them can still drop `kept_open` on a format-1 workspace. Format 2 (`write_requires` 2) already keeps every program before it from writing a workspace created or migrated since, and every program that lacks either field is before format 2; no further migration is made for them.

**Tests.** CLI [`unknown_fields.rs`](../../crates/investigation-cli/tests/unknown_fields.rs): a conclusion whose creating event is re-encoded with a field this program does not know still checks and shows; `conclusion amend` on it is refused with `RECORD_FIELDS_UNKNOWN`, names the field, and leaves every event file byte-identical. The test fails before this change, where the amend wrote a revision without the field. Core `known_fields` unit tests cover the lookups and the nested `basis` check.
