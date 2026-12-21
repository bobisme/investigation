# investigation

![Investigation — Trace conclusions back to their sources. A hooded investigator aligns a carved stone fragment with its matching broken edge above a gorge.](docs/investigation.webp)

**Status.** The A-gate pilot met its decision rule: with the CLI available, successor accuracy was 76.7% against 64.2% with Markdown notes. [Pilot results](docs/a-gate.md). The first sealed release trial, of release candidate 0.1.0-038d6b1f on 84 held-out families with two hosted models, withheld its verdict. Accuracy with the CLI minus accuracy with notes was +2.3 pp, 95% interval [−1.4, +6.1]; the rule needed the lower end at +10 pp. Wall time with the CLI was 1.254 times that with notes; the rule allows 1.25. [Trial result](training/release-trial/results-038d6b1f/README.md). Development since then has cut the cost of recording, with batch writes, quotes taken by line number and a compact brief, measured on spent families only. No improvement claim is made until a new sealed trial runs. The command and response contracts are frozen at v1. [v1 contracts](docs/schema-v1.md)

`investigation` is an offline workbench for questions that need multiple observations, competing explanations or options, and a handoff. It retains original bytes, binds observations to selectors, and records attributed claims, comparisons, reviews, objections, and retrospectives. A successor can trace a finding to the exact revisions and select the next useful observation from the committed case.

## Install and check

```sh
cargo install --locked --path crates/investigation-cli
```

This installs one executable, `investigation`, into Cargo's install directory (`~/.cargo/bin` by default). Nothing else is installed. Some people add `inv` as a shell alias; the documents use `investigation`. To build and test without installing:

```sh
cargo build --locked -p investigation-cli
just check
```

The built executable is `target/debug/investigation`. Use the pinned Rust toolchain and a local Linux filesystem. The support matrix lists the tested platforms and filesystems, how each was tested, and the toolchain and contract versions. [Support matrix](docs/support-matrix.md)

## Quickstart

Put the executable on `PATH` and run these commands in an empty directory. They open a case beside a log file, record what the log shows in one batch and read the handoff; `start` creates the workspace. CI runs them as written. The [full quickstart](docs/quickstart.md) adds JSON output, receipt recovery after a lost response, a rendered vault and an exported report.

<!-- quickstart:start -->
```sh
printf '%s\n' '12:00:01 pool: checkout conn-7 for job 41' '12:00:01 job 41: awaiting callback' \
  '12:00:31 pool: wait timeout, 0 free connections' > pool.log
echo 'Checkout timed out at 12:00:31.' | investigation start 'What held the connection?' --attach - --actor agent:me
investigation batch - <<'EOF'
  s1: source add pool.log
  o1: observation add 'Job 41 held conn-7 while it awaited a callback' \
      --source @s1 --lines 1-2
  o2: observation add 'The pool then ran out of connections' \
      --source @s1 --lines 3
  h1: hypothesis add 'The callback wait held the only connection' \
      --falsifier 'A free connection during the wait'
  assessment add @h1 --relation supports --evidence @o1 --evidence @o2 \
      --reason 'The timeout follows the held checkout'
  conclusion add 'The callback wait held the connection' \
      --support @o1 --support @o2 --scope 'This log'
EOF
investigation brief
```
<!-- quickstart:end -->

A batch holds one noun command per line, and a line may continue onto the next after a trailing `\`; it commits as one transaction with one receipt. A label such as `o1:` names the item a line creates, and `@o1` refers to it in later lines and later batches of the case. `--lines 1-2` takes the exact quote from the source's numbered lines, which `source read SOURCE_ID --whole` prints, and a repeated `--lines` (`--lines 1-2 --lines 4`) quotes several ranges of one source in one observation; `--quote` remains for a span inside a line. A flag that takes several records is repeated, as in `--evidence @o1 --evidence @o2`. An observation quoted by `--lines` or `--quote` counts as valid unless `--validity` says otherwise, and the brief marks it "(default: quoted)"; a conclusion needs `--scope`, and `--significance` is optional. When some lines are refused, the valid ones are still written, the command exits 8, and the receipt lists each refused line with its reason; `--atomic` writes nothing unless every line is valid. The default batch receipt includes the case state, so a brief is usually needed only at the end or for a handoff. Commands run in the directory that holds the workspace find it there; elsewhere, pass `--workspace PATH`. Every write is also a command of its own, noun then verb, such as `observation add`; the root help lists the groups, and `investigation docs tldr` is a one-page reference. Text is the default output; add `--format json` where a program reads the result.

For shorter text on routine writes, add `--concise` to `start` or `batch`, for example `investigation batch --concise -`. Warnings and refused lines stay visible. The flag leaves JSON unchanged. When handing off a correction, use `--revises` and `--revision-note` on the new observation so `brief` can link it to the earlier claim. Check any omissions before relying on a bounded handoff.

When no workspace encloses the working directory, `start` creates `./casework` with the working directory as its import root and no vault, and records `--actor` as this machine's actor. For another layout, create the workspace first with `investigation init DIR --import-root ROOT`. Import roots are read-only inputs; a file passed to `--attach` must lie beneath one. Running `init` again on an existing workspace with `--import-root DIR` adds DIR. `init DIR --actor ACTOR` records ACTOR in `DIR/local/actor.toml` as this machine's actor for writes that name none; `--actor`, a request's actor, the `investigation.toml` actor and `AGENT` take precedence. Every write's receipt names the actor it used and where it came from (`attribution`, and an `Actor:` line in text), and warns when `AGENT` overrode the actor `init` recorded.

To learn on a worked case first, `investigation demo ./demo-case --scenario choice` builds a tutorial workspace with real IDs (scenarios `debug`, `performance`, `research` and `choice`) and prints the tutorial path of plan §17.5, which its help lists too. The same scenario always gives the same bytes, and the workspace marker says it is a demo. The [method walkthroughs](docs/walkthroughs/README.md) explain each scenario step by step; CI runs every command in them.

For a Git checkout with recorded cases, run `investigation --workspace ./notes/investigations --read-only web` directly. Reads tolerate empty directories omitted by Git. If the checkout also omitted lock files, or you need to write, preview `investigation --workspace ./notes/investigations workspace repair layout`. Stop other processes using that workspace before restoring missing locks. Add `--apply` to create the listed directories and locks. Repair cannot replace lost journals or evidence. Run `investigation --workspace ./notes/investigations --read-only workspace check` to verify the case journals and retained blobs.

### Pick up an existing investigation

```sh
investigation discover ./notes/investigations --query 'build time'
investigation --workspace PATH --case CASE_ID brief --level orientation
investigation --workspace PATH --case CASE_ID next
```

Omit `--query` to list cases under the directory, including nested workspaces. Discovery reports unreadable workspaces and scan limits. Search covers titles, conclusions and admitted lessons; a lesson match points to the consultation workflow. Use the path and ID together. The short orientation view gives the leading answer, its limits, review status and commands for deeper reads. `next` flags stale question links separately from open gaps. Compare the cited and current evidence before relying on an earlier resolution.

For a written handoff, `investigation --workspace PATH --case CASE_ID report publish FILE` is another spelling of `report submit FILE`. Both check the Markdown, record it locally and verify the exact revision against the checked bytes. Run only one. A committed receipt with an unavailable readback calls for inspection before retrying. Keep the same audience and give `--reason` when revising.

Run `investigation --workspace casework web` to read a case in the browser. The read-only viewer shows how long ago each case changed, newest first. Search by topic, workload, case ID or bone. Filter by stage to find cases that need review or closure. An active case stays open until someone explicitly pauses or closes it. `All cases` returns to the same list. Use `--case ID` to open a single case, `--port N` to choose the port or `--no-open` to print the URL without opening it.

In a case, expand **Evidence for this answer** below a finding to check its citations and exact excerpts. **On this page** jumps between findings or sections on long pages. Back returns to the evidence you had open. An optional [reading guide](docs/reading-guide.md) adds short questions, background, comparisons and terms to the case and groups related cases on the workspace overview.

When the evidence supports a comparison, `report draft` can suggest an optional [report figure](docs/report-figures.md). Move the `chart` block into your finding or discard it with the notes. The web viewer and offline HTML export draw it from measurements, reported comparisons, retained CSV or TSV tables, or inline data.

While writing a finding, use `investigation report evidence concl-000000000001` with the conclusion ID from your draft. It traces recorded support, contrary assessments and open rivals, with exact revisions, source reads and existing backticked IDs to copy into your own prose. Use the same audience and snapshot for `report check`. [Response fields and limits](docs/schema-v1.md#reading-evidence-for-a-finding)

**Overview** opens the agent’s submitted report, with a warning if it needs review. Without a report, cases with multiple findings separate validated conclusions, decisions, tentative work and items needing attention. Expand a finding to see its full text, limits, question and evidence. Open questions stay near the top. **Findings** lists current and earlier answers. **Evidence** leads to measurements and exact excerpts. **History** orders the latest revision of each record by journal step. **Records** includes the other sections and report preparation. Agents use `report draft`, write the brief, then run `report check` and `report submit`. See the [agent instructions](docs/agent/agents.md).

The server listens on `127.0.0.1` and answers only `GET` requests. The printed URL works once. Start a second viewer for a second browser. An open case updates live and keeps your place and open sections. On a return visit, **Since your last visit** links to changed findings, decisions, questions and newly cited evidence. This uses local browser storage for up to 16 cases on the same host and port. It saves identifiers, hashes, status and revision information without case text. Clearing site data resets it. The header shows the recorded date separately from the connection state. If the connection drops, the viewer warns you and retries. Stop it with Ctrl-C.

Run `investigation onboard` from an existing workspace, the directory that contains it, or an empty directory. `investigation schema --list` lists active operations. `investigation schema observation.add --format json` describes the payload and its repair guidance. Supply an exact revision for changes to an existing record and reuse the original command ID after a lost response.

`investigation docs agents` prints the versioned agent instructions for an `AGENTS.md` file, and `investigation docs skill` prints an optional installable skill. Both pages are built into the binary and work offline; `onboard` reports their version. Producers that only record program runs read `investigation docs producer`; a program with its own journal reads `investigation docs migration`. If a secret reached a workspace, `investigation workspace exposure --text-file FILE` lists every local place that holds it and `investigation docs exposure` gives the manual remediation; nothing in this build erases journal text.

For agents that load `~/.agents/skills/`, install or refresh the skill after upgrading the CLI:

```sh
mkdir -p "$HOME/.agents/skills/investigation"
investigation integration apply --target skill-file --path "$HOME/.agents/skills/investigation/SKILL.md"
```

Keep project conventions in `AGENTS.md`: where to find cases, who reviews consequential claims, and where to save reports. For example: “Use the investigation skill for substantial investigations. Look for related cases in `./notes/investigations/` first. Hand off the workspace path, case ID and submitted report revision.”

Nothing installs them for you. `investigation integration show --target agents-block` prints the exact managed block, and `investigation integration apply --target agents-block --path AGENTS.md` adds it to the file you name, between begin and end markers that carry the version. Apply prints a diff, accepts `--dry-run`, changes nothing outside the block, and a second apply changes nothing. `investigation integration remove --target agents-block --path AGENTS.md` restores the file's original bytes. The `skill-file` target writes a file that holds only the skill. Both refuse symbolic links and paths inside a workspace, where a file named `AGENTS.md` is evidence. `investigation integration inspect` lists the targets, versions, limits, selector validation and built-in method packs.

`investigation next` ranks up to three open gaps by ordinal factors read from recorded structure, such as whether a result could change a hard-criterion disposition or an option's Pareto status, and shows each factor with its source. It is a heuristic, not a probability or score. It groups repeated cells for one criterion, withholds soft-criterion cells on options that already fail a hard criterion, and returns snapshot-bound `frontier` routes for groups and for blocked and deferred gaps. `investigation gaps list --format json` lists every gap at the same committed snapshot, unranked, with `--status`, `--kind`, `--rule` and `--reads` filters and a cursor that stays on the first page's snapshot. `investigation gaps list --explain GAP_ID` names the rule and rule version that emits a gap and the fields it reads. A gap is missing or stale recorded information. It is not an assignment, and neither command dispatches work.

`investigation gaps audit --format json` is a read-only audit of the recorded structure at one committed snapshot. It returns an `inv.audit.v1` response that names every check that ran and, for each finding, its check version, a stable `gap_id`, the exact subject revisions and a schema or method card. `--subject ID` narrows it to one conclusion, comparison or decision and the records it cites, and `--snapshot SEQUENCE` re-reads an earlier snapshot, labelled `historical`. A result with no finding reads "no structural gap identified under checks X". It is not proof that nothing is missing.

A recommendation from `next` can carry one method card, chosen by the rule that produced it. `investigation method show NAME` prints one card with its pack ID, version and digest, and `investigation method list` lists the packs and their cards by stage. Both work outside a workspace with the built-in `general` pack. Inside a case, a pack pinned with `method_pack.adopt` can also supply cards. A pack file that is not pinned is never used.

`investigation search WORDS --format json` finds records whose recorded text contains every word, in the selected case unless you pass `--all-cases`. Results are pointers, not evidence. Each match is labelled `editorial_summary`, `authored_text` or `recorded_evidence`, and only `recorded_evidence` counts as a source hit. Excerpts are quoted data. Records above the default audience stay out of results unless you pass `--include-restricted`. Verify a claim with `show ID`, which cites its source, or `evidence read` with a selector.

Run `investigation --case ID case finish` to see what still needs work without changing the case. Follow any review steps first. When a batch is available, copy its lines into `finish.txt`, fill in the missing judgments and check the proposed changes with `investigation --case ID batch --atomic --dry-run finish.txt`. Apply them together with `investigation --case ID batch --atomic finish.txt`. If work must wait, record the blocker and restart condition with `case pause --reason TEXT`. When handing off active work, identify the next owner and action.

For a handoff that needs a reader report, give the successor one instruction.

> Continue case `ID` from its current brief and check the update against the evidence. If all questions are settled, finish the case and submit a checked Final. Otherwise leave it open and submit a Draft explaining what remains.

Before you close a substantial case, run `investigation --case ID retrospective draft`. It reads the case at its verified snapshot and lists recorded process facts: invalid, failed or unfinished runs, plans amended after freezing, rejected hypotheses, options that were ruled out, stale reviews, and superseded or retracted conclusions. Each fact has a stable item ID and a record ID to cite. It also puts each recorded expectation beside the recorded outcome, and reports "no expectation recorded" where there is none. The digest covers recorded work only. `retrospective record` writes the account from that digest with repeatable `--method`, `--worked`, `--misled`, `--residual`, `--costs` and `--lesson` flags. Each step or lesson cites the record IDs its text names, else the digest's records, and `case close --retrospective-ref ID` cites the account. `investigation --case ID review retrospective` reads the recorded accounts and the review status of each lesson. Another case sees a lesson only after `lesson.admit`, and reads its text with `review retrospective --lessons --consult LESSON`, which records the consultation. Validation reviews and objections have commands too: `review submit` fills in the reviewed record's revision and read set, and `objection raise` records a concern a review must answer.

## Worked cases

```sh
python3 scripts/prove_milestone_a.py target/debug/investigation
```

Use `--output PATH` to keep the case workspaces and their handoffs in a new directory. The proof records a scoped timeout explanation, checks a conditional architecture choice under a changed requirement, and tests both handoffs. The proof note records the independent cold reads and durability evidence. [Milestone A proof](docs/milestone-a.md)

`python3 scripts/prove_milestone_b.py target/debug/investigation` runs the Milestone B checks on one executable from a clean copy of the committed tree. It covers four domains with their blindspot reviews and retrospectives, the producer conformance suite, the vault renders, drills 1–6 and neutrality, and writes one JSON report. [Milestone B proof](docs/milestone-b.md)

## Repository contents

| Path | Contents |
| --- | --- |
| [`crates/`](crates/) | Rust core, storage, recording boundary, and CLI |
| [`fixtures/`](fixtures/) | Synthetic sources, development cases, and adversarial variants |
| [`schemas/`](schemas/) | Published v1 envelopes, operation schemas, and reserved names |
| [`scripts/`](scripts/) | Worked proofs, local qualification, and repository checks |
| [`docs/adr/`](docs/adr/) | Architecture and product decisions |
| [`docs/deferred.md`](docs/deferred.md) | Deferred features and revisit conditions |
| [`docs/support-matrix.md`](docs/support-matrix.md) | Filesystem support, durability tests, and recovery limits |
| [`notes/plan.md`](notes/plan.md) | Implementation specification, review dispositions, and acceptance gates |
| [`training/release-trial/`](training/release-trial/) | Release-trial protocol, the development loop, experiment logs and sealed-trial results |

The release trial's preregistration fixes the outcome, burden limit and sample size before sealed cases are opened; the next sealed trial needs a new preregistration. [Release trial](docs/release-trial.md)
