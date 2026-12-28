# Quickstart

This page takes you from a checkout of this repository to a case with a retained source, a handoff brief, a ranked next step, a static web copy and an exported report. CI runs the command blocks below exactly as written: the walkthrough from an empty directory on each push, and the install from the repository root on each version tag. [What CI runs](../scripts/check-readme-quickstart.py)

## Install

You need the Rust toolchain that `rust-toolchain.toml` pins (see [Versions](support-matrix.md#versions)) and a local Linux filesystem from the [support matrix](support-matrix.md). From the repository root:

<!-- install:start -->
```sh
cargo install --locked --path crates/investigation-cli
```
<!-- install:end -->

This installs one executable, `investigation`, into Cargo's install directory (`~/.cargo/bin` unless `CARGO_INSTALL_ROOT` says otherwise), which must be on `PATH`. Nothing else is installed: no alias, no agent instructions file and no background process. Some people add `inv` as a shell alias; every document uses `investigation`.

## First case

Run these commands in an empty directory. Each prints one JSON object.

<!-- quickstart:start -->
```sh
investigation init casework --format json
printf '%s\n' 'The connection stayed checked out while the callback waited.' |
  investigation --workspace casework --actor agent:quickstart start 'What held the connection?' --attach - --command-id first-source --format json
investigation --workspace casework brief --level standard --format json
investigation --workspace casework next --format json
investigation --workspace casework export --kind web --audience internal --out site --format json
investigation --workspace casework export --kind case-report --audience internal --out report --format json
```
<!-- quickstart:end -->

What each step does:

1. `init` creates the workspace `casework/`: canonical state in `state/`, a rebuildable index in `cache/`, and `investigation.toml`.
2. `start` opens an exploratory case and retains the text from standard input as its first source in the same transaction. The receipt names the case, the source and the retained artifact with its digest. `--command-id` names the transaction, so `investigation --workspace casework --actor agent:quickstart receipt first-source --format json` recovers the same receipt after a lost response.
3. `brief` is the handoff a successor reads first, at the committed snapshot.
4. `next` ranks up to three open gaps by recorded structure. It is a heuristic, not a probability. A case that holds only a question and a source has no gap to rank yet, so `recommendations` is empty here; `frontier_argv` is the command that lists every gap at the same snapshot.
5. `export --kind web` writes a static, read-only copy of the case at the verified snapshot into `site/`, for the internal audience. Open `site/index.html` in a browser: the report, every record the audience may see and each cited source, with no server.
6. `export` writes `report/case-report.md` and `report/export-manifest.json`, which lists the snapshot, the audience and the digest of each file.

To read the case in the browser, run `investigation --workspace casework web`. It prints a local URL, opens it, and serves a read-only view until you press Ctrl-C. The page updates live while you or an agent record into the case.

Next, record an observation with `investigation schema observation.add --format json` for the payload shape, or learn the method on a worked case with `investigation demo ./demo-case --scenario debug`. Agents read `investigation docs agents`; programs that record runs read `investigation docs producer`.
