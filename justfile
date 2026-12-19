# The cargo-deny version CI installs (docs/support-matrix.md). A mise shim reads
# this to pick its version; anywhere else the variable has no effect.
export MISE_CARGO_DENY_VERSION := "0.20.2"

check: format lint test boundaries neutrality finish-path hygiene devsets traceability audit

check-offline: format lint test boundaries neutrality finish-path hygiene devsets traceability (audit "--offline")

format:
    cargo fmt --all --check

install:
    cargo install --locked --path crates/investigation-cli

lint:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# Runs every test binary in parallel with cargo-nextest when it is installed
# (doctests separately, since nextest does not run them); otherwise falls back
# to `cargo test`. Point TMPDIR at a tmpfs for a much faster run: the crash and
# recovery tests are bound by fsync, not by CPU.
test:
    #!/usr/bin/env bash
    set -euo pipefail
    if cargo nextest --version >/dev/null 2>&1; then
        cargo nextest run --locked --workspace --all-features --no-fail-fast
        cargo test --locked --workspace --all-features --doc
    else
        cargo test --locked --workspace --all-features
    fi

# The tests an edit can affect, for the edit-test loop (bn-jl2v): every crate
# with a changed file since this workspace left main (committed, staged,
# unstaged or untracked), plus every crate that depends on one. A change
# outside crates/ (scripts, fixtures, docs, schemas, Cargo files) runs the
# whole suite, since the CLI tests read those. Extra arguments go to nextest;
# a name filter narrows the run, but a second -E would be unioned and widen it.
# Not a substitute for `just check` before a commit.
test-affected *args:
    #!/usr/bin/env bash
    set -euo pipefail
    base="$(git merge-base HEAD main)"
    changed="$( { git diff --name-only "$base"; git ls-files --others --exclude-standard; } | sort -u)"
    if [ -z "$changed" ]; then
        echo "test-affected: nothing changed since main"
        exit 0
    fi
    filter=""
    while IFS= read -r path; do
        case "$path" in
            crates/*/*) crate="${path#crates/}"; crate="${crate%%/*}" ;;
            *) echo "test-affected: $path is outside crates/; running everything"; filter=""; break ;;
        esac
        case " $filter " in *"rdeps($crate)"*) ;; *) filter="${filter:+$filter | }rdeps($crate)" ;; esac
    done <<< "$changed"
    if [ -n "$filter" ]; then
        echo "test-affected: $filter"
        cargo nextest run --locked --workspace --all-features -E "$filter" {{args}}
    else
        cargo nextest run --locked --workspace --all-features {{args}}
    fi

boundaries:
    python3 scripts/check-boundaries.py

# The Milestone B proof's neutrality step alone (plan §20.1 X3): root and
# subcommand help, every schema, a fresh workspace and its onboard text against
# the deny-list, named tools and security terms; each allowed match names its
# plan text. About 3 s once the binary is built (the tests have built it).
neutrality:
    python3 scripts/check-neutrality.py

# The pool case from start to a closed case and a checked, recorded report, with only
# commands that help, receipts and next teach (bn-11k5): next names each finishing step,
# gaps audit clears, and both finishing batches replay. (The refused close of an unfinished
# case is finish_batch.rs's golden test.) About 5 s once the binary is built.
finish-path:
    python3 scripts/check-finish-path.py

# Fails on tracked Python bytecode; warns, with the chmod fix, on a tracked
# file that is read-only in this worktree, which breaks a later checkout.
hygiene:
    python3 scripts/check-worktree.py

# The spent-038d6b1f development set (bn-c6f2), loaded with the release-trial harness's case set
# and graded with its grader: every reference answer scores fully, every overclaim is flagged, the
# reserve is left out by default, and the task 5-10 instances load and rehearse. Under a second.
devsets:
    python3 scripts/check-spent-families.py

# Offline report and blinded reader controls, and the trial's syscall cost meter checked
# against hand-counted bytes and calls (bn-312l). No hosted calls or sealed data.
traceability:
    python3 -B scripts/flint-selection.py
    python3 -B scripts/test-trace-reader.py
    python3 -B scripts/test-trace-report.py
    python3 -B scripts/test-trace-analysis.py
    python3 -B scripts/test-trace-runner.py
    python3 -B scripts/test-a-gate-cost.py

audit *options:
    cargo-deny --locked --all-features {{options}} check advisories licenses sources

# Plan §20.5 deterministic acceptance measures: runs the tests behind each
# measure and writes target/acceptance/deterministic-report.json. Not part of
# `check` (whose tests include every one it runs); CI runs it in the offline
# job. `just acceptance --quick` skips the slow trial-task rehearsals.
acceptance *options:
    python3 scripts/acceptance-measures.py {{options}}

# Plan §10.5 benchmarks on release builds; writes target/bench/report.json.
# Not part of `check` (a smoke run of the harness is). Pass options through,
# e.g. `just bench --samples 50 --fixtures target/bench/fixtures`.
bench *options:
    cargo build --release --locked -p investigation-cli -p investigation-bench
    target/release/investigation-bench {{options}}

# Plan §12.5 vault load test: about 50,000 notes over 650 cases, with and
# without the viewer features. Slow (tens of minutes to hours) and writes
# several GiB under DIR, which must be absent or empty and is left in place.
# Not part of `check`. Needs GNU `time` for peak memory. Writes
# target/bench/load-report.json; add `--smoke` for a seconds-long harness check.
# e.g. `TMPDIR=/var/tmp just load-test /var/tmp/vault-load --samples 5`.
load-test dir *options:
    cargo build --release --locked -p investigation-cli -p investigation-bench
    target/release/investigation-bench --load --fixtures {{dir}} {{options}}

# Optional real-viewer gate (W12.07, plan §13.4): drives a running Obsidian
# through its official CLI. Not part of `check`, which tests this adapter only
# against a fake CLI. `prepare DIR` needs no viewer; `run DIR` and `timings`
# call the CLI, which launches the app if it is not running, and skip with exit
# 0 when no CLI is found. See obsidian/README.md, "Integration gate".
# e.g. `just obsidian-ui prepare ~/inv-ui`, open
# ~/inv-ui/investigation-ui-check in the viewer once, then
# `just obsidian-ui run ~/inv-ui`. Reports go to target/obsidian-ui/.
obsidian-ui *options:
    cargo build --locked -p investigation-cli
    python3 -B scripts/obsidian-ui-check.py --bin target/debug/investigation {{options}}

# Release candidate package for Linux x86_64 (REL.04): builds the committed
# tree twice at different paths (locked, offline, SOURCE_DATE_EPOCH, host
# paths remapped), fails unless both are byte-identical, and writes the
# archive, SHA256SUMS and package-report.json to target/package/. Slow: two
# release builds from scratch. Not part of `check`; see docs/packaging.md.
package *options:
    python3 scripts/package-release.py {{options}}

# Installs that package into isolated prefixes (keeping an unrelated `inv` on
# PATH) and smoke-tests it in a bubblewrap clean root without network or
# checkout paths; writes target/package/smoke-report.json and the transcript.
smoke-package *options:
    python3 scripts/smoke-release.py {{options}}
