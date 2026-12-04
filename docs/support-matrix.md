# Platform and durability support

The filesystem checks admit recognized local Linux filesystems. The evidence below qualifies specific behaviors on the tested configuration. Clean-machine archive restore is qualified on Linux only; physical power-loss qualification is still open.

`investigation workspace doctor` reports this classification for the selected workspace, or for the working directory when there is none, together with the enforced input limits, selector validation and index, staging, lock and vault health. It writes nothing. A refused filesystem is a finding with its reason and repair, not a failure. `investigation workspace doctor bundle --preview` lists what a redacted troubleshooting archive would hold; it leaves out evidence content, credentials and local paths, and this build writes no archive and uploads nothing.

| Platform and filesystem | Read policy | Write policy | Evidence and limits |
| --- | --- | --- | --- |
| Linux ext4 | Enabled | Enabled | Linux 7.2.8-arch1-2, ext4 with `rw,nosuid,nodev,relatime`. [LocalFs fault boundaries](../crates/investigation-store/src/real_crash_tests.rs) and [multi-process append, receipt, and revision conflicts](../crates/investigation-store/tests/production.rs) passed. A [clean-machine archive restore](../crates/investigation-cli/tests/clean_restore.rs) passed on ext4, in a bubblewrap root and with a cleared environment. Physical power loss is unqualified. Ext2 and ext3 share the ext-family detector magic and were outside this run. |
| Linux XFS or btrfs | Enabled | Enabled | Recognized by the runtime. Filesystem-specific crash and restore behavior is unqualified. |
| Linux tmpfs | Test use | Test use | The [LocalFs fault-boundary test](../crates/investigation-store/src/real_crash_tests.rs) and the clean-machine archive restore passed with the temporary folder on tmpfs. RAM-backed workspaces disappear on reboot. The runtime permits tmpfs, so choose persistent storage for work you need to keep. |
| Linux NFS, SMB, and other recognized network filesystems | Refused by workspace open | Refused by workspace init and open | [Workspace refusal tests](../crates/investigation-store/src/workspace.rs) exercise the policy before layout writes. Shared locking and publication semantics are unqualified. |
| Linux FUSE | Refused by workspace open | Refused by workspace init and open | [Workspace refusal tests](../crates/investigation-store/src/workspace.rs) cover FUSE and unknown filesystem classifications. LazyFS 0.3.1 passed all three mounted cache-loss boundaries in the explicit test harness. |
| Linux cloud-synchronized canonical directories | Unsupported | Unsupported | Local filesystem detection cannot identify a sync agent. Keep canonical state outside synchronized folders. |
| macOS APFS and Windows NTFS | Unqualified | Unqualified | Publication, locking, directory synchronization and archive restore have no platform-specific test evidence. CI runs only on Linux. |

## Tested configurations

Each row is a configuration on which the named checks ran, and how. A configuration that is not listed has not been tested.

| Configuration | How it was tested | When |
| --- | --- | --- |
| Linux 7.2.8-arch1-2 x86_64; checkout on ext4 (`rw,relatime`), temporary workspaces on tmpfs (`TMPDIR`) | `just check` (format, Clippy, every test, crate boundaries, dependency audit), the extra CI scripts, and [docs/quickstart.md](quickstart.md) including its install block, run by `scripts/check-readme-quickstart.py --install` | 2026-11-24, for REL.02 |
| Linux 7.2.8-arch1-2 x86_64; ext4 (`rw,relatime`) and tmpfs | The clean-machine archive restore, in both isolation modes (see below) | 2026-11-24 |
| QEMU guest, Linux 7.2.8-arch1-2, libfuse 3.18.3; LazyFS 0.3.1 over tmpfs | `bash scripts/qualify-lazyfs.sh` (see below) | 2026-11-22 |
| GitHub-hosted `ubuntu-24.04` runner | The `check` job (`just check`, the extra scripts, the quickstarts with the install block, the minimum Rust version) and the `offline` job (every test in a namespace without network) on each push. The job log records the kernel and the filesystems of the checkout and of `RUNNER_TEMP`; no result is kept in this repository. | Each push |
| macOS, Windows, other Linux filesystems | Nothing. | — |

## Versions

| Item | Value | Source |
| --- | --- | --- |
| Package version | `0.1.0` | `version` in the workspace `Cargo.toml`. `investigation --version` prints it. |
| Source revision | Not recorded in the executable | Record `git rev-parse HEAD` of the checkout beside the executable you ship. The milestone proofs record the executable's SHA-256. |
| Rust toolchain | `1.100.0` | `rust-toolchain.toml`, with Clippy and rustfmt. |
| Minimum Rust version | `1.100` | `rust-version` in `Cargo.toml`. CI checks the workspace with this toolchain. |
| Just | `1.57.0` | The version CI installs. |
| cargo-deny | `0.20.2` | The version CI installs. |
| SQLite | `libsqlite3-sys` `0.40.0`, bundled | `Cargo.lock`. SQLite holds only the disposable index. |
| Python | Python 3, standard library only | The repository scripts. No version is pinned: the local runs above used 3.14.5, and CI uses the runner's `python3`. |

Contract versions that this build reads and writes:

| Contract | Version |
| --- | --- |
| Command envelope | `inv.command.v1` |
| Responses and structured errors | `inv.response.v1` |
| Operation catalog | `inv.catalog.v1` |
| Local import manifest | `inv.ingest.v1` |
| Producer-run envelope | `inv.producer-run.v1` |
| Capture protocol | `inv.capture.v1` |
| Export manifest | `inv.export-manifest.v1` |
| Producer bundle | `inv.producer-bundle.v1` |
| Agent instructions and skill (`investigation docs agents`, `docs skill`) | `inv.agent-instructions.v20` |
| Producer onboarding (`investigation docs producer`) | `inv.producer-onboarding.v3` |
| Migration guidance (`investigation docs migration`) | `inv.migration-guidance.v1` |
| Exposure guidance (`investigation docs exposure`) | `inv.exposure-guidance.v5` |

The published wire schemas in [`schemas/v1`](../schemas/v1/) are the ones `investigation schema NAME` prints: `record`, `receipt`, `error`, `ingest`, `ingest-receipt`, `evidence-selector`, `producer-run`, `producer-run-receipt`, `audit`, `method-pack`, `export-manifest`, `dry-run`, `producer-bundle`, `capture`, `capture.begin`, `capture.begin.receipt`, `capture.append`, `capture.append.receipt`, `capture.attach`, `capture.attach.receipt`, `capture.finalize`, `capture.finalize.receipt`, `capture.recover` and `capture.recover.receipt`. Each active operation's payload schema is in [`schemas/v1/operations`](../schemas/v1/operations/). CI compares the published files with the executable (`scripts/check-v1-schemas.py`), and a test compares this section with the build.

## Raw-file limits

Every bound on bytes the build parses from outside is listed in one table, [`investigation_store::limits`](../crates/investigation-store/src/limits.rs). Each entry refers to the constant its parser enforces, and the table serializes for diagnostic reports. A test fails if this section and the table differ.

| Limit | Value | Unit | Applies to | Refusal |
| --- | --- | --- | --- | --- |
| `request.bytes` | 512 KiB | bytes | A JSON request: command, ingest manifest, capture call or selector file. | `INVALID_INPUT` |
| `request.depth` | 32 | levels | Nesting of a JSON request. | `INVALID_INPUT` |
| `command.operations` | 128 | items | Operations in one command batch. | `INVALID_INPUT` |
| `ingest.items` | 32 | items | Paths in one ingest manifest. | `INVALID_INPUT` |
| `ingest.file_bytes` | 64 GiB | bytes | One copied import: a local file, standard input or a producer-run artifact. Checked before reading and again while copying, through one fixed buffer at any size. | `INVALID_INPUT` |
| `ingest.reference_bytes` | 1 TiB | bytes | One local file hashed in reference mode without copying. | `INVALID_INPUT` |
| `ingest.derivation_inputs` | 64 | items | Input artifacts named by one derived artifact. | `INVALID_INPUT` |
| `ingest.derivation_selectors` | 64 | items | Selectors recorded for one derived artifact. | `INVALID_INPUT` |
| `ingest.derivation_redactions` | 256 | items | Redaction decisions recorded for one derived artifact. | `INVALID_INPUT` |
| `ingest.metadata_bytes` | 64 KiB | bytes | Serialized opaque source metadata. | `INVALID_INPUT` |
| `ingest.metadata_depth` | 16 | levels | Nesting of one opaque metadata value. | `INVALID_INPUT` |
| `ingest.metadata_key_chars` | 128 | characters | One opaque metadata key. | `INVALID_INPUT` |
| `ingest.probe_bytes` | 1 MiB | bytes | Retained content probed for a producer envelope version. Larger content is retained without a probe; nested values are skipped without being built. | — |
| `text.buffer_bytes` | 64 KiB | bytes | Memory for the UTF-8 check of a text derivative, whatever the artifact's size. Invalid UTF-8 is reported and yields no derivative. | — |
| `producer_run.envelope_bytes` | 512 KiB | bytes | One producer-run envelope. | `INVALID_INPUT` |
| `producer_run.artifacts` | 32 | items | Artifacts in one producer-run envelope. | `INVALID_INPUT` |
| `producer_run.assertions` | 256 | items | Assertions in one producer-run envelope. | `INVALID_INPUT` |
| `producer_run.value_bytes` | 16 KiB | bytes | One serialized assertion value. | `INVALID_INPUT` |
| `capture.event_bytes` | 64 KiB | bytes | One capture event, for handles declared by this build. | `INVALID_INPUT` |
| `capture.attachment_bytes` | 64 MiB | bytes | One capture attachment, for handles declared by this build. | `INVALID_INPUT` |
| `capture.items` | 100000 | items | Items accepted by one capture handle declared by this build. | `INVALID_INPUT` |
| `receipt.bytes` | 256 KiB | bytes | A retained receipt with a declared format, read for its structure check. A larger receipt stays retained and is recorded not_checked. | — |
| `receipt.json_depth` | 32 | levels | Nesting of a DSSE envelope and of its decoded in-toto Statement. A deeper receipt is recorded structure_invalid. | — |
| `receipt.subjects` | 256 | items | Subjects in one in-toto Statement. A Statement with more is recorded structure_invalid. | — |
| `receipt.der_length_octets` | 4 | items | Length octets of one DER length in an RFC 3161 token. Indefinite lengths are never accepted; a longer field is recorded structure_invalid. | — |
| `selector.artifact_bytes` | 64 MiB | bytes | A retained artifact a native selector reads into memory. A larger artifact stays retained and verifiable; cite part of it through a derived artifact. | `INVALID_INPUT` |
| `selector.json_bytes` | 16 MiB | bytes | An artifact parsed by the strict json_pointer reader. | `INVALID_INPUT` |
| `selector.json_depth` | 64 | levels | Nesting of an artifact parsed by the json_pointer reader. | `INVALID_INPUT` |
| `selector.table_columns` | 4096 | items | Fields in one row of a CSV or TSV table read by table_cell. | `INVALID_INPUT` |
| `selector.excerpt_bytes` | 32 KiB | bytes | One excerpt returned by an evidence read. | `INVALID_INPUT` |
| `search.candidates` | 5000 | items | Index rows read for one search before the canonical checks. | — |
| `cache.entry_bytes` | 4 KiB | bytes | One disposable entry under cache/, such as a recorded blob verdict. A larger entry is ignored and the blob is hashed again. | — |
| `method_pack.bytes` | 256 KiB | bytes | One method pack file. | `INVALID_INPUT` |
| `method_pack.depth` | 16 | levels | Nesting of a method pack. | `INVALID_INPUT` |
| `integration.file_bytes` | 1 MiB | bytes | An agent instructions file that integration apply or remove reads and rewrites. | `INVALID_INPUT` |
| `exposure.text_bytes` | 4 KiB | bytes | The exposed text that exposure searches the workspace for, read from a file or standard input. | `INVALID_INPUT` |
| `journal.event_bytes` | 2 MiB | bytes | One canonical journal event read from disk. | `INTEGRITY_FAILURE` |
| `journal.event_depth` | 64 | levels | Nesting of one canonical journal event. | `INTEGRITY_FAILURE` |
| `archive.human_note_bytes` | 16 MiB | bytes | One human note a workspace archive copies from the vault's human folders. A larger note is left out and listed as skipped. | — |
| `archive.human_notes` | 10000 | items | Human notes one workspace archive copies; the rest are left out and listed as skipped. | — |
| `vault.note_snapshot_bytes` | 16 MiB | bytes | One person-owned vault file (Notes/, Boards/, Inbox/) that vault snapshot-note retains for a record that relies on it. | `INVALID_INPUT` |
| `vault.moved_note_bytes` | 16 MiB | bytes | One file a render reads, inside the projection root only, while it looks for a generated note that was moved. A larger file is never taken for one. | — |
| `vault.moved_search_files` | 2000 | items | Files one render reads, inside the projection root only, while it looks for moved generated notes. Past the bound an unfound note stays reported as missing. | — |
| `vault.moved_search_bytes` | 256 MiB | bytes | Bytes one render reads, inside the projection root only, while it looks for moved generated notes. Past the bound an unfound note stays reported as missing. | — |
| `exposure.copy_hash_files` | 2000 | items | Files one retention preview or reclaim hashes below exports/ to find copies of the released bytes; only files of a released size are hashed. Past the bound a candidate is listed as not compared. | — |
| `exposure.copy_hash_bytes` | 256 MiB | bytes | Bytes one retention preview or reclaim hashes below exports/ to find copies of the released bytes. Past the bound a candidate is listed as not compared. | — |
| `archive.index_bytes` | 64 MiB | bytes | export-manifest.json or archive.json read by archive verify. | `INTEGRITY_FAILURE` |

Nesting levels count JSON Pointer segments below the root. An input over a bound is refused with the listed error code and nothing is committed. A dash marks a bound that refuses nothing: a bound on the work done, which no input can exceed, or a parse bound past which content stays retained and unparsed.

**Compressed files and archives.** Compressed files and archives are retained as opaque bytes and never expanded. Entry names inside an archive are never used as paths. No decompressor or archive reader is linked, so there is no expansion ratio, expanded size, entry count or entry size to bound. A compressed file is held to the ordinary import limit at its stored size. A test fails if a decompression, archive or launcher crate enters the dependency graph.

**Large inputs.** A copied import, from a local file or standard input, streams through one 64 KiB buffer while it is hashed into a private temporary under `state/tmp`; the UTF-8 check and a reference-mode hash stream the same way. Peak heap does not grow with the input: a [streaming test](../crates/investigation-store/tests/streaming_ingest.rs) measures one whole ingest of 2 MiB and of 72 MiB from a sparse file and from a generator, compares the retained bytes with the source, and with `INV_LARGE_INGEST_GIB=<n>` repeats this at `n` GiB. No lock is held while bytes are copied or hashed: a known blob that a reimport deduplicates against is verified before the commit lock is taken, and [another writer commits during each stream](../crates/investigation-store/src/ingest_streaming_tests.rs). A promotion (a review request, a supporting validation review, `conclusion.validate`, `decision.accept`) hashes the retained artifacts in its read set without the lock as well: an attempt that needs an artifact it has not hashed writes nothing, releases the lock, hashes it and validates again, and under the lock it compares only the blob's file identity (device, inode, size, modification and change times). A changed blob is hashed again, so a tampered one still fails with `INTEGRITY_FAILURE`; after three such rounds the next attempt hashes under the lock. [Another writer commits during each promotion's hash](../crates/investigation-store/src/evidence_read_lock_tests.rs). A full disk at any point of the stream commits nothing, publishes no blob and removes the partial copy; a kill mid-stream leaves only the copy, which the 24-hour sweep below reclaims. With `-v`, progress goes to stderr as byte counts every 64 MiB; stdout holds only the receipt. A native selector still reads its artifact into memory, so it is held to `selector.artifact_bytes`. Read paths (`show` at every depth, `brief`, `explain`, `search` and every other view of a record's effective state) report whether cited retained bytes are intact without hashing them on every read: each full hash of a blob (its ingest, `evidence read`, `check`, a promotion, or a read that found no verdict) records its result in `cache/blob-verdicts/` with the file identity, and a read reuses it only while the identity is unchanged, so a blob overwritten in place is hashed again by the next read. The cache is disposable: deleting it only costs a hash. A read path never opens the bytes of an Artifact whose effective classification hides its content: it uses a verdict recorded for the current file or, without one, reports the blob available when it is present with its recorded size. A same-size forgery of restricted bytes is therefore found by `check` and by promotion gates, which always hash, and reads report it from then on. [Read-path tests](../crates/investigation-store/src/read_path_hash_tests.rs) count the blob reads.

**Paths.** A local import opens beneath a configured import root with `openat2` and `RESOLVE_BENEATH`, `RESOLVE_NO_SYMLINKS` and `RESOLVE_NO_MAGICLINKS`. The import refuses `..` components, symlinks at any depth, files with more than one hard link, and anything that is not a regular file. It opens a FIFO non-blocking and refuses it. Standard input names, capture keys and artifact names are labels: staging files are named by position and digest. The capture staging directory is accepted only as `state/staging/<run-id>` for its own Run, even when it is read from the journal.

**Execution.** No code path starts a process, and none chooses a parser from a MIME type or file extension. These values are recorded as hints. A [structural test](../crates/investigation-store/tests/no_execution.rs) scans the core, store, recording, render and CLI sources for process APIs. Each reviewed exception has a recorded reason. The [hardening fixtures](../crates/investigation-store/tests/raw_file_hardening.rs) cover a nested gzip bomb, an archive with traversal, absolute and link entries, deep nesting, path traversal, huge lines and invalid UTF-8. They assert the refusal and measure peak heap use.

## Evidence and scope

- The [in-memory crash model](../crates/investigation-store/src/crash_tests.rs) exercises restart after faulted I/O and sync calls, lost acknowledgments, attachment-before-event ordering, same-key recovery, and rebuilding derived state. Its volatile and persisted state are a model.
- The [LocalFs boundary test](../crates/investigation-store/src/real_crash_tests.rs) uses the normal filesystem implementation and interrupts before event-file sync, before the events-directory sync after publication, and after attachment publication before event staging. Recovery verifies the chain, requires exactly one append, and checks the original receipt on retry. Its sync witnesses detect omitted calls. A normal local run leaves kernel and device caches in place.
- The [clean-machine restore test](../crates/investigation-cli/tests/clean_restore.rs) builds one workspace from the four scenario journals, a finalized capture, an expired reference whose bytes were reclaimed, an expired reference that was not, and a reference-only artifact. It archives that workspace and makes the source, its import root and the original archive unreadable. In a clean root that holds only a copy of the binary and a copy of the archive, it runs `archive verify`, `archive restore`, `check`, `repair index` and `vault render`. The clean root has a cleared environment with no HOME and no XDG folders, and a fresh TMPDIR. The test then compares the restored workspace with the source: journal bytes, case states and receipts, retained blob digests, effective dispositions and rendered vault bytes. An old command that is sent again returns `already_committed` with its original IDs. Both expired references refuse reads, and the reference-only artifact stays external. The archive does not copy the bytes of the expired reference that the source still stored, or the finalized capture's staging. So `check` counts those bytes as reclaimed and that staging as retired. The clean root uses bubblewrap when it can create namespaces there: a separate network namespace, read-only `/usr`, and only the binary, the archive and a work folder bound in. If bubblewrap cannot run, the test uses a cleared environment in a fresh temporary root. In that mode the network stays reachable. `INVESTIGATION_CLEAN_ROOT=bwrap` requires bubblewrap and `=env` forces the fallback. The test writes `clean root isolation: Bubblewrap` or `clean root isolation: ClearedEnvironment` to standard error even when it passes, under both `cargo test` and nextest. On 2026-11-24, both modes passed on Linux 7.2.8-arch1-2, on ext4 (`rw,relatime`) and on tmpfs. CI runs the test on `ubuntu-24.04` only, in the `check` and `offline` jobs, and leaves the mode on automatic. Ubuntu 24.04 restricts unprivileged user namespaces through AppArmor by default, and nobody has checked whether bubblewrap works on the hosted runner, so the `clean root isolation:` line in the job log is the record of which mode ran. No macOS or Windows run exists.
- The [LazyFS workflow](../.github/workflows/lazyfs.yml) pins LazyFS 0.3.1 and reports the kernel, FUSE version, and backing mount options. Run `bash scripts/qualify-lazyfs.sh /path/to/lazyfs/build/lazyfs` on Linux with accessible `/dev/fuse`. On 2026-11-22, both ignored tests passed in a QEMU guest running Linux 7.2.8-arch1-2 and libfuse 3.18.3. The backing tmpfs used `rw,relatime,inode64,huge=advise`; the `fuse.lazyfs` mount used `rw,nosuid,nodev,relatime`. The canary distinguished unsynced and synced bytes, and each publication checkpoint recovered one append and its original receipt. This establishes application behavior under acknowledged userspace cache loss on that mount. Device power loss and directory metadata persistence remain outside the evidence. [LazyFS 0.3.1](https://github.com/dsrhaslab/lazyfs/releases/tag/0.3.1)

## Recovery and trust

Append publication syncs the private file before linking it into the journal and syncs the target directory before acknowledging the write. Initial case creation publishes a prepared directory with a no-replacement rename. Atomic visibility and survival of a power loss are separate properties.

On restart, Store reads verify canonical journal events before resolving receipts. A writer that reports uncertain durability may leave a warning for `investigation workspace check`. Recover with the same actor and command ID. SQLite is a disposable index rebuilt from the verified journal, for example with `investigation workspace repair index`. A journal file must be the exact bytes this program writes for its content ([ADR 0016](adr/0016-byte-canonical-journal-files.md)). A file that another tool reformatted (whitespace, key order, escapes, a final newline) is refused at that file as `NON_CANONICAL_JOURNAL_FILE`. `investigation workspace repair journal` puts the written bytes back when the next file or the index head records their hash, and otherwise names the file and writes nothing.

Crash recovery preserves capture staging and unreferenced blobs. Only `investigation workspace repair staging` removes staging, and only for a finalized Run whose bytes the canonical store holds; a kill or power loss during it leaves the full staging or none. Under the commit lock, a writer first verifies the journal and then reclaims recognizable publication temporaries at least 24 hours old. These include the private copies of import bytes that an ingest or a finalization killed mid-stream leaves under `state/tmp`. A copy modified within 24 hours may belong to a writer still streaming and is kept. Blobs are published only under that lock, so a reclaimed copy was never published; a writer stalled past the grace period finds its copy gone and fails without committing. The sweep preserves unrecognized entries. A production recovery test covers each of these boundaries.

Restrictive permissions limit other OS users where the platform enforces them. They do not protect against arbitrary code running as the same OS user. Digests verify equality with recorded bytes and link journal entries. Independent anchoring is separate from local integrity checking.
