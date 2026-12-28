# CLI restructure (bn-3dri)

Note (2026-12-28, bn-1dfs): the change has landed. The trial, A-gate and first-use scripts, tests
and logs this spec names were later removed; they are in the git history at `8380cf37`.

Status: spec, for the lead's and the owner's sign-off. Builds on bn-2da7 (root help, `tldr.rs`,
`unretained.rs`) once it has merged. The command list below was taken from the bn-2da7 binary
(44 visible top-level commands plus `help`).

Owner decisions this spec follows:

1. The reasoning nouns are top-level commands under a Reasoning heading. Only common operations
   get noun commands; every other operation stays in `record`.
2. The old names break now. There are no aliases and no hidden old spellings.
3. The tree from the proposal is accepted. Names are refined only where a real problem was found;
   each refinement is marked **Refinement** below and listed again in the last section.
4. `-h` and `--help` stay pure aliases with identical output, at every level.
5. Help examples do not carry `--format json`.
6. The root help keeps the bn-5giq layout: tagline, a short why/when section, the start commands,
   the grouped commands, then the quick reference. The sentence "Skip it for one-shot lookups…"
   stays out of the root help. `docs agents` and `onboard` keep their when-to-use boundary.

## 1. The new tree

32 top-level commands (from 44), in six groups. A subcommand list in the one-line description
saves agents one help call per group.

```
Start:
  init         Create a workspace beside your files
  start        Open a case on a question, with its first file
  demo         Generate a worked tutorial workspace
  onboard      Show the model and the next valid step in this workspace
  docs         Print the offline docs: agents, skill, tldr and more

Evidence:
  source       Retain and read source files: add, ingest, read, list, withdraw
  observation  Record what a source shows, in its exact words: add, correct, retract
  note         Attach a note that is not evidence: add
  capture      Record an external program's run: begin, append, attach, finalize, recover

Reasoning:
  hypothesis   Candidate explanations: add, amend, dispose
  option       Candidate choices, their criteria and comparisons: add, amend, dispose, criterion, compare
  assessment   Weigh evidence for or against a record: add, retract
  conclusion   Bounded claims and their review: add, request-review, validate
  decision     Choices among options: propose, accept
  record       Write any operation as one JSON transaction
  schema       List the operations and print their schemas and examples

Read and hand off:
  brief        Read the case as a bounded handoff
  next         Rank up to three gaps to work on next
  show         Read one record at title, summary or full depth
  explain      Trace the evidence and assessments behind one record
  search       Find records by text
  case         Cases in this workspace: new, list, close, pause, reopen
  gaps         Every detected gap, and a structural audit: list, audit
  review       Review aids: packet, retrospective, calibration
  export       Write a report or handoff bundle of one case
  web          Open a read-only case viewer in the browser
  receipt      Look up a write by its command ID

Methods:
  method       Method cards: list, show

Workspace:
  workspace    Workspace care: check, repair, migrate, config, doctor, retention, exposure
  archive      Verify an export, or restore or fork a workspace archive
  vault        Publish and maintain the Markdown vault
  integration  Show, apply or remove agent instructions in a file you name
```

`help` stays (clap's), hidden from the groups; the root help says
"Run investigation COMMAND --help for one command." The hidden `version` command stays.

## 2. Old name to new name, every command

"Same" means the arguments and flags do not change. Global flags (`--workspace`, `--case`,
`--actor`, `--session`, `--format`, `--read-only`, `-v`, `-q`) are not repeated.

### Top level

| Old | New | Arguments and flags that move or change |
|---|---|---|
| `init` | `init` | same |
| `demo` | `demo` | same |
| `start` | `start` | same |
| `onboard` | `onboard` | same |
| `docs [PAGE]` | `docs [PAGE]` | adds the page `tldr` |
| `tldr` | `docs tldr` | the page is generated from `tldr.rs`; JSON output keeps `{tasks}` |
| `record` | `record` | same (`--input`, `--dry-run`) |
| `schema` | `schema` | same (`--list`, `--include-deferred`, `--schema-only`) |
| `ingest` | `source ingest` | `--input FILE\|-`, `--dry-run` move as they are |
| `evidence read` | `source read` | `ID`, `--whole`, `--lines START:END`, `--selector-file FILE\|-` move. **Refinement:** `ID` also takes a Source ID and resolves it to the source's one decoded text derivative, as `observation add --source` already does |
| `observe` | `observation add` | `TEXT`, `--source`, `--quote`, the generated payload flags (`--evidence-kind`, `--extraction-method`, `--limitations`, `--measurement`, `--observed-at`, `--quality`, `--run-ref`, `--validity`, `--variables-changed`), `--command-id`, `--print-envelope`, `--dry-run` move as they are |
| `note TEXT` | `note add TEXT` | `--on`, generated flags (`--advice-feedback`, `--classification`, `--human-file`), `--command-id`, `--print-envelope`, `--dry-run` move |
| `case new` | `case new` | same; description fixed (see 5) |
| `source add` | `source add` | same |
| `capture begin\|append\|attach\|finalize\|recover` | same | same |
| `next` | `next` | same |
| `show` | `show` | same |
| `brief` | `brief` | same; cheaper "not retained" scan (see 7) |
| `explain` | `explain` | same |
| `search` | `search` | same |
| `frontier` | `gaps list` | `--status`, `--kind`, `--rule`, `--reads`, `--limit`, `--cursor`, `--explain GAP_ID`, `--snapshot`, `--head-hash` move |
| `blindspots` | `gaps audit` | `--subject`, `--snapshot`, `--head-hash` move |
| `review-packet` | `review packet` | `--snapshot`, `--head-hash` move |
| `retrospective` | `review retrospective` | `--draft`, `--lessons`, `--consult`, `--purpose`, `--command-id`, `--include-restricted`, `--snapshot`, `--head-hash` move. `--consult` still writes `lesson.consult` |
| `calibration` | `review calibration` | `--all-cases` moves |
| `guide NAME` | `method show NAME` | `--pack ID` moves |
| `method list` | `method list` | same |
| `receipt KEY` | `receipt KEY` | same |
| `export` | `export` | same |
| `web` | `web` | same |
| `check` | `workspace check` | none |
| `repair index` | `workspace repair index` | none |
| `repair staging` | `workspace repair staging` | `--handle` |
| `repair journal` | `workspace repair journal` | `--dry-run`, `--archive DIR` |
| `migrate` | `workspace migrate` | `--apply`, `--plan`, `--backup` |
| `config list\|get\|path\|set\|unset` | `workspace config list\|get\|path\|set\|unset` | the positional KEY/VALUE of `get` and `set` move |
| `doctor` | `workspace doctor` | `--viewer-release` |
| `doctor bundle` | `workspace doctor bundle` | `--preview` |
| `retention preview` | `workspace retention preview` | ARTIFACT moves |
| `retention reclaim` | `workspace retention reclaim` | ARTIFACT, `--all`, `--apply` |
| `exposure` | `workspace exposure` | `--text-file`, `--include-restricted` |
| `archive verify\|restore\|fork\|pins release` | same | same |
| `vault render\|status\|conflicts\|reconcile\|copy-map\|remove\|unrelease\|clean-conflicts\|snapshot-note\|note-snapshots` | same | same |
| `obsidian setup` | `vault obsidian-setup` | `--vault PATH`, `--config-dir`, `--setting`, `--apply` move. **Refinement:** the tree said only "moves under vault"; `obsidian-setup` keeps the viewer's name, because the command writes `.obsidian/` settings in a vault you name, not the workspace's vault |
| `integration show\|apply\|remove\|inspect` | same | same |

Removed with no replacement: the top-level names `ingest`, `evidence`, `observe`, `frontier`,
`blindspots`, `guide`, `review-packet`, `retrospective`, `calibration`, `exposure`, `retention`,
`check`, `repair`, `migrate`, `config`, `doctor`, `obsidian`, `tldr`. A bare `note TEXT` now
fails, because `note` takes a subcommand. clap's "a similar subcommand exists" hint stays; there
is no table of old names.

### Global flags

| Flag | Change |
|---|---|
| `--no-color`, `--no-pager` | hidden; still accepted, still no-ops (the goldens script and some hosts pass them) |
| `--actor` | value name `TYPE:NAME`; help: "Attribute writes to TYPE:NAME, for example agent:investigator. Default: the actor init --actor recorded, or AGENT" |
| `--format` | shows `text` and `json` only: "Output format: text (default) or json, one JSON object". `pretty` stays accepted as a hidden value that prints text |
| `--json` | stays hidden |

## 3. New noun commands for common `record` operations

All are catalog shortcuts (`ShortcutDescriptor` in `crates/investigation-core/src/catalog.rs`,
built by `crates/investigation-cli/src/shortcuts.rs`), so they share the shortcut machinery:
`--command-id`, `--print-envelope`, `--dry-run`, one receipt, and the generated
`--<payload-field> VALUE` flags for every payload field that a named argument does not cover.

Common rules, so that an agent can guess one command from another:

- A record reference (`HYP_ID`, `--evidence ID`, `--support ID`…) takes a full ID or a unique
  typed prefix and resolves to the current revision, as `note add --on` does today.
- The free-text reason of an operation is always `--reason TEXT`, whatever the payload field is
  called (`rationale`, `revision_reason`, `reason`).
- A reference list flag is repeatable (`--evidence A --evidence B`); the JSON array form is not
  needed.
- `--question Q` defaults to the case's only open question (`start` creates one). With two or
  more open questions, the command fails and lists them, with the repair argv.

| Command | Operation | Arguments (required **bold**) |
|---|---|---|
| `observation add TEXT` | `observation.add` | **`--source ID`**, `--quote TEXT` (as `observe` today) |
| `observation correct OBS_ID TEXT` | `observation.correct` | **`--reason`**, `--source ID`, `--quote TEXT`; without `--source`/`--quote` the basis of the current revision is kept |
| `observation retract OBS_ID` | `observation.retract` | **`--reason`** |
| `note add TEXT` | `annotation.add` | `--on ID` (default: the case) |
| `hypothesis add STATEMENT` | `hypothesis.create` | `--question Q`, `--falsifier TEXT` (repeatable), `--rival HYP_ID` (repeatable), `--assumption ID` (repeatable), `--applicability TEXT` |
| `hypothesis amend HYP_ID` | `hypothesis.amend` | **`--reason`**, `--statement`, `--falsifier`, `--rival`, `--applicability`; unchanged fields are copied from the current revision |
| `hypothesis dispose HYP_ID` | `hypothesis.disposition` | **`--lifecycle active\|rejected_within_scope\|retired`**, **`--reason`**, `--evidence ID` |
| `option add DESCRIPTION` | `option.create` | `--question Q`, `--tradeoff TEXT`, `--dependency TEXT` (repeatable), `--feasibility`, `--context` |
| `option amend OPT_ID` | `option.amend` | **`--reason`**, `--description`, `--tradeoff`, `--dependency` |
| `option dispose OPT_ID` | `option.disposition` | **`--lifecycle eligible\|ruled_out\|withdrawn\|superseded`**, **`--reason`**, `--criterion CRIT_ID` |
| `option criterion NAME` | `criterion.create` | **`--kind hard\|soft`**, **`--direction higher\|lower\|target\|unordered`**, **`--scale TEXT`**, `--unit`, `--threshold TEXT\|JSON`, `--at-most\|--at-least\|--less-than\|--greater-than\|--equal N` (a measured threshold in `--unit`, no JSON; one operator, not with `--threshold`), `--weight JSON`; scope defaults to all options of the question |
| `option compare OPT_ID` | `comparison.add` | **`--criterion CRIT_ID`**, **`--outcome meets\|fails\|partially_meets\|unknown\|not_applicable`**, **`--reason`**, `--evidence ID`, `--measured-by OBS_ID` (a measurement observation, `observation add --value N --unit U`: its number and unit become the value, and a hard measured threshold decides `--outcome`), `--method TEXT` (default `inspection`), `--uncertainty TEXT` (default `not stated`) |
| `assessment add SUBJECT_ID` | `assessment.add` | **`--relation supports\|contradicts\|non_diagnostic\|inconclusive`**, **`--evidence ID`** (repeatable), **`--reason`** |
| `assessment retract ASSESS_ID` | `assessment.retract` | **`--reason`** |
| `conclusion add STATEMENT` | `conclusion.create` | **`--support ID`** (repeatable), **`--scope TEXT`**, **`--significance TEXT`**, `--caveat TEXT`, `--contradiction ID` (repeatable) |
| `conclusion request-review CONCL_ID` | `conclusion.request_review` | none |
| `conclusion validate CONCL_ID` | `conclusion.validate` | **`--review REV_ID`** |
| `decision propose OPT_ID` or `decision propose --defer REASON` | `decision.propose` | `--question Q`, **`--reopen-trigger TEXT`**, `--consequence TEXT`, `--tradeoff TEXT`, `--comparison ID`, `--evidence ID`, `--alternative OPT_ID` (repeatable) |
| `decision accept DEC_ID` | `decision.accept` | **`--review REV_ID`** |
| `case close` | `case.close` | **`--outcome answered\|chosen\|inconclusive\|abandoned\|superseded`**, **`--reason`**, `--reopen-condition`, `--retrospective-waived TEXT`, `--unresolved Q` (repeatable) |
| `case pause` | `case.pause` | **`--reason`** |
| `case reopen` | `case.reopen` | **`--reason`** |
| `source withdraw SOURCE_ID` | `source.withdraw` | **`--category other\|retracted_by_origin\|corrected_by_erratum\|superseded\|authenticity_doubt\|collection_error\|out_of_scope`**, **`--reason`**, `--evidence ID`; scope defaults to entire |

`case close/pause/reopen` act on the selected case (`--case`, or the only case).

Two new read commands (no operation behind them):

- `case list`: every case in the workspace, one line each: ID, state, title, head sequence. JSON:
  `{cases: [{id, state, title, head}]}`. It replaces the case list that today appears only in
  "pass --case" refusals.
- `source list`: the sources of the case, one line each: source ID, title, the decoded text
  artifact that `source read` and `observation add --source` would use, size, status (withdrawn
  or not). JSON `{sources: [...]}`.

**Refinement: `conclusion request-review`, not `conclusion review`.** `conclusion review` reads
as "review this conclusion", which is `review.submit`, a different operation, and there is also a
`review` group. `request-review` names the operation (`conclusion.request_review`).

**Refinement (decision asked for): criteria and comparisons go under `option`** as
`option criterion` and `option compare`. They exist only to evaluate options, and this keeps the
Reasoning group at seven commands. The other choice, top-level `criterion add` and
`comparison add`, adds two nouns that are rarely used.

### Operations that stay `record`-only

`assessment.supersede`, `assumption.assess`, `assumption.create`, `likelihood.set`,
`likelihood.resolve`, `measurement.assess`, `origin.trace`, `origin.judge_dependence`,
`source.assess`, `artifact.withdraw`, `artifact.expire`, `selector.attest`, `question.create`,
`question.resolve`, `case.amend`, `method_pack.adopt`, `criterion.amend`, `criterion.retire`,
`comparison.revise`, `comparison.retract`, `conclusion.amend`, `conclusion.disposition`,
`decision.supersede`, `objection.raise`, `objection.resolve`, `objection.withdraw`,
`review.submit`, `coverage.define`, `coverage.link`, `coverage.revise`, `inquiry.create`,
`inquiry.amend`, `inquiry.freeze`, `inquiry.retire`, `run.start`, `run.record`, `run.reconcile`,
`retrospective.record`, `retrospective.supersede`, `lesson.admit`, `lesson.record_outcome`,
`lesson.consult` (also written by `review retrospective --consult`),
`classification.raise`, `classification.downgrade`.

Note: `conclusion validate` and `decision accept` need a review ID, and `review.submit` stays in
`record`. Their help says so and names `schema review.submit`.

`schema --list` gains one column: the noun command of each operation that has one, so that an
agent reading the catalog finds the shortcut.

## 4. Root help

The short root help now fits within 4,500 bytes (bn-m2n2). It walks through a first batch,
then adds a later source and revises the earlier observation. It also shows how to recover
a lost reply. The command index groups nouns with their verbs and lists workspace commands
by name. Run `investigation docs tldr` for the task reference or `investigation docs help`
for full descriptions, the task reference and exit codes. The original layout below records
the design before the short form changed.

Root help accounted for 12% of CLI input tokens in the finishing evaluation (bn-2tg7).
The first reduction (bn-2138) brought it from 8.7 KB to about 6.6 KB. The help lint checks
the short form against its byte budget and applies the usual checks to the full form.

Layout of the full form, top to bottom; the first ~20 lines hold what agents read with `--help | head -40`:

```
Preserve evidence, test explanations, and evaluate options.

Use investigation when a question needs several observations, the explanation of a failure,
a comparison of sources or options, or a handoff to another agent. It keeps the exact bytes
of each source beside attributed records of what was observed and concluded, so a successor
can resume from committed facts; every write returns a durable receipt.

Model: sources -> observations -> hypotheses and options -> assessments -> conclusions and decisions.
Common writes have their own commands; record writes any operation as one JSON transaction.

Example: a deploy failed and deploy.log is in the working directory.
  investigation init ./casework --actor agent:investigator --no-vault --import-root .
  investigation --workspace ./casework start 'Why did the deploy fail?' --attach ./deploy.log
start prints the case ID and the source ID (src-...); use the source ID below.
  investigation --workspace ./casework observation add 'Migration 0042 failed' --source SOURCE_ID --quote 'ERROR migration 0042 failed'
  investigation --workspace ./casework brief

Usage: investigation [OPTIONS] <COMMAND>

Start:
  init  ...
(the six groups of section 1)

Run investigation COMMAND --help for one command.

Options:
  (globals, with --no-color and --no-pager hidden)

QUICK REFERENCE
  (tldr.rs, names updated; see below)

Exit codes: ...
```

- The text "Quick reference by task: investigation tldr, also at the end of this help." becomes
  "Quick reference: investigation docs tldr, also at the end of this help."
- The worked example replaces the QUESTION/FILE placeholders. `help_examples.rs` runs it in a
  fixture with a `deploy.log` that holds the quoted line; SOURCE_ID is filled from the start
  receipt. `start`'s text receipt labels the source line (`source  src-…`) so the sentence
  "start prints … the source ID" is true on sight. Its `Next:` line already prints the filled-in
  observation command; that line moves to `observation add`.
- **Grouped commands.** clap has no subcommand groups. The root uses a custom `help_template`
  without `{subcommands}`; a function renders the groups from a static table
  `GROUPS: &[(&str, &[&str])]` and takes each one-liner from the clap `Command` itself, so a
  description lives in one place. A `help_lint` test fails when a visible subcommand is in no
  group, is in two, or a group names a missing command.
- `-h` and `--help` stay identical: nothing sets `long_about` or `long_help`, and `help_lint`
  asserts byte-equal `-h` and `--help` output on every command path. There is no
  `--help --verbose` in this change; depth stays in `docs agents`, `schema` and each
  subcommand's own help.
- The group parents (`source`, `observation`, `case`, `gaps`, `review`, `workspace`, …) print
  their subcommands with one example each in their after-help.

Quick reference (`tldr.rs`), one or two commands per task, no `--format`:

| Task | Commands |
|---|---|
| Open a workspace beside your files, then a case on one file | `init …`, `start 'QUESTION' --attach ./FILE` |
| Retain one more file in the case | `source add ./FILE` |
| Read a retained source | `source read <SOURCE_ID> --whole` |
| Record what a source shows, with its exact words | `observation add 'STATEMENT' --source <SOURCE_ID> --quote 'EXACT TEXT'` |
| Propose an explanation, then weigh evidence on it | `hypothesis add 'STATEMENT'`, `assessment add <HYP_ID> --relation supports --evidence <OBS_ID> --reason 'WHY'` |
| Add a note to a record | `note add 'TEXT' --on <RECORD_ID>` |
| Resume: read the case, then its next gaps | `brief`, `next` |
| Read one record in full | `show <ID> --depth full` |
| Hand off: a successor runs brief; to pass files instead, export | `export --kind handoff --audience internal` |
| Write any other record in one transaction | `schema --list`, `record --input FILE` |
| Learn the model and the main loop | `docs agents` |

## 5. One-liner and help text fixes

- `case`: "Create and inspect case-level items." becomes "Cases in this workspace: new, list,
  close, pause, reopen". `case new`: "Create one case using case.create." becomes "Create an
  empty case with a title".
- No one-liner ends with a period. Today the shortcut summaries and parents do (`observe`,
  `note`, `case`, `source`, `case new`, `source add`). `help_lint` gets a rule: an `about` has no
  trailing period.
- Jargon and caveats leave the one-liners and stay in each subcommand's own help:

| Old one-liner | New one-liner |
|---|---|
| next: "Rank up to three snapshot-bound investigative gaps" | "Rank up to three gaps to work on next" |
| frontier: "List every snapshot-bound gap with filters, paging and rule explanations" | gaps list: "List every detected gap, with filters and paging" |
| blindspots: "Audit recorded structure for gaps; never a completeness certificate" | gaps audit: "Audit the recorded structure for missing rivals, criteria and reviews" |
| capture: "…through the inv.capture.v1 protocol" | "Record an external program's run: begin, append, attach, finalize, recover" |
| retention: "Preview withdrawing Artifact availability, or reclaim bytes…" | workspace retention: "Preview removing stored bytes, or reclaim bytes nothing holds" |
| source add: "Retain one source through the standard ingest path." | "Retain one local file as a source" |
| observe: "Record one source-bound text observation." | observation add: "Record what a source shows, quoting it exactly" |
| note: "Attach one narrative note without evidentiary standing." | note add: "Attach a note to a record or the case; a note is not evidence" |
| ingest: "Preserve original local bytes from a JSON manifest; for one file, use source add FILE" | source ingest: "Retain files from a JSON manifest or a producer bundle" |
| export: "Write an immutable report or bundle of one case at one verified snapshot to a new directory" | "Write a report or handoff bundle of one case" |
| search: "…; results are labelled pointers, not evidence" | "Find records by text" (the caveat stays in its after-help) |

  ("acquisition IDs" and "snapshot-bound gaps" do not occur in the bn-2da7 one-liners; the rule
  is the same for any that come back.)
- Help examples (`help_teach.rs`, every `after_help`, `INGEST_HELP`, `schema` after-help) drop
  `--format json`. The `schema ingest` example drops it too. A `help_lint` rule fails on
  `--format json` in an example line, except in the help of `--format` itself and of `schema`'s
  `--schema-only`, where JSON is the point.
- Runtime `Next:` lines and `repair.argv` are not help examples; they keep echoing the
  invocation's own `--format`, as now.

## 6. Files to change

Found with a grep for every moved name, in prose (`investigation <name>`) and in argv arrays
(`["<name>", …]`, `PROGRAM_NAME, "<name>"`). The implementer re-runs the grep after the move;
`just check` and `scripts/check-cli-goldens.py` catch the rest.

### CLI crate, `crates/investigation-cli/src/`

- `main.rs`: the `Commands` enum (new parents `Source` keeps `add` and gains `ingest`, `read`,
  `list`, `withdraw`; new `Gaps`, `Review`, `Workspace`, `Docs` page, `Method show`), the root
  template, group renderer, `WHEN_TO_USE`, `INGEST_HELP`, `Global` help strings, dispatch.
- `shortcuts.rs`: parent descriptions, new parents and leaves, one payload builder per new
  operation, repeatable reference flags, `--reason` mapping, default `--question`.
- `evidence.rs` (`source read`, Source ID resolution), `frontier.rs`, `blindspots.rs`, `guide.rs`,
  `review_packet.rs`, `retrospective.rs`, `calibration.rs`, `exposure.rs`, `retention.rs`,
  `config.rs`, `doctor.rs`, `migrate.rs`, `journal_repair.rs`, `capture.rs` (`RETIRE_HELP` names
  `repair staging`), `obsidian_setup.rs`, `tldr.rs`, `docs.rs` (`tldr` page), `onboard.rs`.
- `first_use.rs`: `observe_step` and every emitted argv (`source add`, `observe`, `init`
  repairs) and `parse_repair`; `prose_repair`.
- `help_teach.rs` (examples, `--format json`), `help_lint.rs` (group coverage, `-h` = `--help`,
  no trailing period, no `--format json` in examples), `read_only.rs` (the command-path effect
  table; its test fails on stale entries).
- Text that names commands in output or repairs: `selection.rs`, `quote_hint.rs`,
  `source_text.rs`, `unretained.rs` (also the scan, section 7), `brief.rs`, `next.rs`,
  `explain.rs`, `export.rs`, `search.rs`, `views.rs`, `view_text.rs`, `web.rs`, `web/tests.rs`,
  `schema.rs` (noun column), `dry_run.rs`, `lessons.rs`, `archive.rs`, `vault_copy_map.rs`,
  `demo.rs`, `demo/replay.rs`.

### Other crates (repair argv and guidance text)

- `investigation-core/src`: `catalog.rs` (`SHORTCUTS`), `guidance.rs`, `guardrails.rs`,
  `case_ops.rs`, `observation_ops.rs`, `source_ops.rs`, `retention_ops.rs`, `review_ops.rs`,
  `review_packet.rs`, `selector_attest.rs`, `blindspot_review.rs`, `authored_text.rs`,
  `pack_policy.rs` and `pack_policy/tests.rs`, `method_pack/tests.rs`,
  `method_pack/testdata/complete.toml`, `receipt_check/tests.rs`.
- `investigation-store/src`: `check.rs`, `evidence_read.rs`, `journal.rs`, `capture_retire.rs`,
  `producer_run.rs`, `projection.rs`, `store.rs`, `workspace/format.rs`, and the tests
  `capture_late_tests.rs`, `closure_drill_tests.rs`, `ingest_streaming_tests.rs`,
  `read_path_hash_tests.rs`; `investigation-store/tests/canonical_journal.rs`, `production.rs`,
  `reference_only.rs`.
- `investigation-render/src`: `bases.rs`, `export/handoff.rs`, `export/producer_bundle.rs`,
  `layout.rs`, `migrate.rs`, `records/overview.rs`, `records/views.rs`, `set_aside.rs`,
  `start_here.rs`; tests `export_decision_record.rs`, `safe_markdown.rs`, `selector_notes.rs`,
  `table_views.rs`.
- `investigation-view/src`: `model.rs`, `summary.rs`, `text.rs`.
- `investigation-bench/src`: `lib.rs`, `load.rs`. `investigation-recording/tests/finalize.rs`.

### Tests, `crates/investigation-cli/tests/`

Every file that invokes a moved name (about 90). The ones that pin help or names:
`cli_conventions.rs` (repairs to `source add`, the help-only slips, `ingest` repairs,
`pretty` test: `pretty` becomes a hidden value), `help_examples.rs` (runs the new root example
and quick reference), `cli.rs`, `docs.rs` (instruction version and embedded pages),
`first_use.rs`, `first_use_actor.rs`, `printed_repairs.rs`, `refusal_messages.rs`,
`read_only.rs`, `evidence_read_whole.rs`, `frontier.rs`, `blindspots.rs`, `guide.rs`,
`retrospective.rs`, `retention.rs`, `exposure.rs`, `config.rs`, `doctor.rs`, `journal_repair.rs`,
`migration.rs`, `obsidian_setup.rs`, `obsidian_docs.rs`, `note_on_case.rs`, `quote_hint.rs`,
`capture.rs`, `streaming_ingest.rs`, `producer_bundle.rs`, `support/tutorial.rs`, plus the
drills (`drill_*`, `drills_3_4.rs`, `scenario_d.rs`, `milestone_b_gaps_*`, `trial_tasks*.rs`,
`release_trial*.rs`). New tests: each new noun command commits the same record as its
`--print-envelope` request through `record`; `case list`; `source list`; `source read SRC_ID`.

### Fixtures and goldens

- `fixtures/development/cli-goldens.json`: regenerate with
  `python3 scripts/check-cli-goldens.py target/release/investigation --write`.
- `scripts/check-cli-goldens.py` `SCOPES`: replace `ingest`, `evidence read`, `observe`, `note`,
  `frontier`, `blindspots`, `review-packet`, `retrospective`, `guide`, `check`, `exposure`,
  `retention *`, `repair *`, `migrate`, `config *`, `doctor*`, `obsidian setup` with the new
  paths; add every new noun leaf, `case list`, `source list`, `source withdraw`, `method show`,
  `docs`.
- `fixtures/vault-goldens/scenario-{a,b,c,d}/vault/Start*` and `Cases/*/Overview.md`: rendered
  text names commands; regenerate through the renderer's golden test.
- `methods/general.toml` (two cards name the blindspots command and retrospective --draft) and its copies
  `fuzz/corpus/load_method_pack/{general,complete,bench-notes}.toml`. Lead decision: the built-in
  pack's digest changes. Every pin and test that depends on it is updated, and the commit message
  says that the digest changed.

### Agent docs and repo text

- `docs/agent/agents.md` and `docs/agent/skill.md`: new names; bump to
  `inv.agent-instructions.v7`; keep the when-to-use boundary. `docs/agent/producer.md`,
  `docs/agent/exposure.md` (embedded pages). `integration` writes these, so its tests follow.
- `README.md`, `obsidian/README.md`, `docs/walkthroughs/{README,a-request-timeout,
  b-latency-regression,c-architecture-choice,d-source-research}.md`, `docs/schema-v1.md`,
  `docs/support-matrix.md`, `docs/recording.md`, `docs/obsidian-sync.md`, `docs/milestone-b.md`,
  `docs/gate-content.md`, `docs/deferred.md`, `docs/cli-conventions-audit.md`,
  `schemas/v1/operations/review.submit.schema.json` (a description names `blindspots`),
  `training/trial-tasks/protocol.md`.
- ADRs `docs/adr/0014-migration-framework.md` and `0016-byte-canonical-journal-files.md`: leave
  the decision text, add one line naming the new command path.

### Scripts

- Classifiers that the dev loop's metrics depend on. They must classify old and new names alike,
  so that a main baseline (old names) and the candidate (new names) are counted the same way:
  - `scripts/investigate-release-trial.py`: `subcommand()` returns the two-word path for groups;
    `HELP_SUBCOMMANDS` adds `docs tldr`/`tldr`, `method show`/`guide`; the retain detector
    (line ~251) counts `source add`, `source ingest` and `ingest`, not `source read` or
    `source list`; the help regex at line ~158 adds the new names.
  - `scripts/trial-tasks-8-10.py` `DISCOVERY`, `WRITES`, `LAYERED`, `DEEP`, `classify()`:
    `source read` = `evidence.read`; noun writes = write; `gaps list` = frontier; `gaps audit` =
    blindspots; `review packet` and `review retrospective` as before; `method show` = discovery.
    Its drills' argv (`blindspots`, `retrospective --draft`, `show`) move too.
    `release-trial.py` loads this file and pins its digest in `harness_inputs`, so new plans
    pin the new digest; frozen trials are unaffected.
  - Landed first, in this workspace: both scripts map each new path to the old name it replaced
    (`LEGACY_PATHS`), and the old names keep their classes. `tldr` and `docs tldr` are counted as
    the old `tldr` was (a read, not help), so earlier numbers do not move. The retain detector
    counts `source add`, `source ingest`, `ingest` and a bare old `source`, and not
    `source read`, `source list` or `source withdraw`. Check: on nine dev-loop trials of the old
    tree (`base-3f2f4198-f24`, `luna-base-3f2f4198-f24`, `it1`, `it2`, `it4`, `it5`, `it6`,
    `cand-aafd44c7-f48`, `smoke-main-67179c7d`), the analyzer's JSON and Markdown outputs are
    byte-identical before and after the change. The 038d6b1f trial itself sits under the
    evaluator's `trial-*` directory, which this worker may not read; the lead or the owner runs
    that comparison against `results-038d6b1f/investigation-tables.md`.
- `scripts/release-trial.py`: its prompts and stub plan use only `--help`, `init`, `start` and
  `brief`; nothing to rename. Checked.
- Argv in: `scripts/trial-tasks.py` (`check`, now `workspace check`), `acceptance-measures.py`,
  `a-gate-cost.py`, `analyze-first-use.py`, `analyze-release-trial.py`,
  `check-a-gate-fixtures.py`, `check-first-use.py`, `check-neutrality.py`,
  `grade-gate-content.py`, `obsidian-ui-check.py` and `test-obsidian-ui-check.py`,
  `prove_milestone_a.py`, `run-conformance.py`,
  `scenario_{a,b,c}_proof.py`, `scenario_a_successor.py`, `test-investigate-release-trial.py`.
- Spent task instances `training/release-trial/spent-038d6b1f/trial-tasks/task-{5,6,7,8,10}/*.json`
  hold setup and grading argv (`frontier --rule …`, `ingest --input`, `retrospective --draft`).
  Lead decision: rewrite every spent instance to the new names so that tasks 5 to 10 still run
  on the development set (task 9's instances name no moved command). They are not pinned by a
  registry digest; `scripts/check-spent-families.py` checks their counts, inputs and rehearsal
  scoring and must keep passing. The frozen 038d6b1f trial directory and every sealed file stay
  untouched.
- **Sealed trials.** The task bundle of the next sealed trial (tasks 5 to 10) must be built from
  the new CLI: its setup and grading argv name commands, and old names no longer parse. See
  bn-26pu.

### Not changed: historical records

`notes/plan*.md`, published release notes and release records under `notes/release/`,
`notes/dogfood/**`, `training/first-use/**` results, `training/release-trial/results-*`, earlier
experiment logs. They record what the tool was called at the time. A draft for the next release,
such as `notes/release/DRAFT-release-notes.md`, is not historical: it uses the current names.

## 7. Cheaper "not retained" scan in `brief` (`unretained.rs`)

Today each `brief` hashes up to 512 files of up to 1 MiB per import root. Keep the behaviour
(the same files are reported) and hash only when the answer can depend on it:

1. Collect the retained artifacts as a map from `size_bytes` to digests.
2. For each candidate file, after the existing name, link and size filters, look up its size.
   No retained artifact has that size: the file is not retained, and it is not read.
3. Only a size match reads and hashes the file.
4. An artifact with a digest but no `size_bytes` (old records) turns step 2 off for that brief,
   so the result never differs from today's.

Equal digests imply equal sizes, so the result is the same. The common case (a few retained
files, a few others) hashes nothing. Tests: a same-size file with other bytes is still reported;
a renamed copy of a retained file is not.

## 8. Measurement plan (phase 2)

As bn-2da7: `scripts/iterate.py`, development set `spent-038d6b1f`, the 24-family subset
(`--families 24`, subset seed 20261128), both arms and variants. A new haiku baseline from merged
main (old names), then the candidate; luna against its own baseline from the same main.
Log in `training/release-trial/experiments/bn-3dri.md`. Reported: paired inv−notes and change vs
baseline (haiku, luna), investigators that opened a case (of 48), CLI errors per run, help KB
per run, inv/notes wall ratio, out-of-budget runs, and what the transcripts show agents trip on
with the new names. The classifier changes in section 6 land before the baseline is graded.

## 9. Refinements and open questions for the owner

The lead approved 1 to 8 as written on 2026-11-28; the owner may still veto any of them.

1. `conclusion request-review` instead of `conclusion review` (ambiguous with `review.submit`
   and the `review` group).
2. Criteria and comparisons as `option criterion` and `option compare` (the tree left the
   placement open).
3. `vault obsidian-setup` as the name for `obsidian setup` under `vault`.
4. `source read` takes a Source ID as well as an Artifact ID (agents get the source ID from
   `start`; today they must find the artifact ID).
5. `--reason` for every free-text justification, and `--category` for `source withdraw`'s
   reason code.
6. `--format pretty` becomes a hidden accepted value rather than removed.
7. Two new read commands, `case list` and `source list`, which the tree names but which have no
   code behind them today.
8. Accepted as is, but worth knowing: `--workspace ./casework workspace check` repeats the
   word. No better group name was found.

## 10. Iteration 2: fixes from the first 48-family measurement

The first measurement (experiments/bn-3dri.md)
raised haiku case use from 38 to 84 of 96. It also raised budget exhaustion from 2 to 17
runs and CLI calls from 7.1 to 21.0 per run. The lead's decisions for iteration 2:

1. **Validity.** The default stays `unknown`: a verified quote proves the words are in the
   file, not that the claim holds.
   - `observation add` and `observation correct` take an explicit `--validity`.
   - The `observation add` example shows `--validity valid`.
   - `observation correct OBS_ID --validity valid --reason WHY` needs no TEXT and keeps the
     current statement and quote.
   - The GATE_FAILED refusal now names that command, with the case, actor and Observation ID
     filled in, as its repair. This applies when an assessment cites an Observation of
     unknown validity, and when a conclusion's `--support` does. The conclusion gate now
     reports the refused Observation in `actual.observation`.
2. **Relations.** The help and examples of `assessment add` say what each `--relation` means.
   An invented value (`weakens`, `neutral` and the like) gets a refusal that lists the four,
   with a repair that uses the one the word meant.
3. **Bare `schema`** prints `schema --list`.
4. **List commands.** `observation`, `hypothesis`, `assessment`, `conclusion`, `option` and
   `decision` each have a `list` command: the current records, one line each, after a first line that gives the count
   (`observations 1-50 of 212; next page: --offset 50`). `--limit N` (1 to 500, default 50) and
   `--offset N` page through them; the JSON adds `total`, `offset`, `limit` and `omitted_results`.
   `--newest` lists the most recent records first. `hypothesis list` adds `assessed N (supports N, contradicts N, ...)`
   to each row (JSON: `assessments`) and takes `--unassessed` (bn-3jbt).
   `search` takes `--offset N` the same way. `list observation`
   is refused with `observation list` as its repair.
5. **Old names.** An old command name is refused with its new command as the repair, for
   example `frontier` → `gaps list`. Clap's tip, which sent `frontier` to `note`, no longer
   shows. `measurement` is refused with a pointer to `observation correct`.
6. **Cost.** The text receipt of a noun write now says the next write needs no brief, and
   that `record --input FILE` writes several at once. Before, it named `show ID --format json`.
   The help of the common writes, the root help and `tldr` say the same. The help Next lines
   of `observation add` and `assessment add` lead to the next write, not to `brief`. Agent
   instructions v8 add the relations, `--validity` and the batching advice.
