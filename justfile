# The cargo-deny version CI installs (docs/support-matrix.md). A mise shim reads
# this to pick its version; anywhere else the variable has no effect.
export MISE_CARGO_DENY_VERSION := "0.20.2"

check: gate audit

# Needs `cargo fetch --locked` once in the root and once with `--manifest-path fuzz/Cargo.toml`.
check-offline: gate (audit "--offline")

# Every check but the dependency audit, for `check` and `check-offline` alike. Add a new
# check here, not as a CI step of its own, so it fails before a push and not after one.
[private]
gate: format lint fuzz-build test boundaries neutrality finish-path hygiene devsets traceability fixtures contracts worked-cases

format:
    cargo fmt --all --check

install:
    cargo install --locked --path crates/investigation-cli

lint:
    cargo clippy --locked --workspace --all-targets --all-features -- -D warnings

# Type-checks the fuzz targets, so an internal interface change cannot leave
# them behind until the weekly Fuzz run (bn-2zxx). Stable toolchain: no
# nightly, sanitizer or fuzzing. fuzz/ is its own workspace with its own lock
# file and cache (fuzz/target, shared with cargo-fuzz).
fuzz-build:
    cargo check --locked --manifest-path fuzz/Cargo.toml --bins --keep-going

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
        cargo test --locked --workspace --all-features --no-fail-fast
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

# Fixture digests, answer keys and the first-use and A-gate graders. Under a second.
fixtures:
    python3 scripts/check-fixture-families.py
    python3 scripts/check-scenario-d-fixture.py
    python3 scripts/check-scenario-b-fixture.py
    python3 scripts/grade-a-gate.py self-test
    python3 scripts/check-a-gate-fixtures.py
    python3 scripts/check-first-use.py

# What the built executable publishes: the frozen v1 schemas, compared with those of a
# base revision, the help and error goldens, and both quickstarts as written. The base is
# V1_SCHEMA_BASE (CI sets it), else where this tree left origin/main, which is what CI
# compares a push with. About 3 s once the binary is built.
contracts:
    #!/usr/bin/env bash
    set -euo pipefail
    base="${V1_SCHEMA_BASE:-$(git merge-base HEAD origin/main 2>/dev/null || git merge-base HEAD main)}"
    binary="$(python3 scripts/built_binary.py)"
    set -x
    python3 scripts/check-v1-schemas.py "$binary" --against "$base"
    python3 scripts/check-cli-goldens.py "$binary"
    python3 scripts/check-readme-quickstart.py "$binary"

# Worked cases through the built executable, side by side: about 12 s in all.
[parallel]
worked-cases: scenario-b diagnostic-logs python-producer

scenario-b:
    python3 scripts/scenario_b_proof.py --bin "$(python3 scripts/built_binary.py)"

# Scenarios A and C with trace logging: no evidence text or local path reaches stderr.
diagnostic-logs:
    python3 scripts/check-diagnostic-logs.py "$(python3 scripts/built_binary.py)"

# The Python example's own self-check. The conformance tests drive only its adapter.
python-producer:
    #!/usr/bin/env bash
    set -euo pipefail
    binary="$(python3 scripts/built_binary.py)"
    scratch="$(mktemp -d)"
    trap 'rm -rf -- "$scratch"' EXIT
    python3 examples/python-producer/producer.py --bin "$binary" --workspace "$scratch/work" --fixtures fixtures

audit *options:
    cargo-deny --locked --all-features {{options}} check advisories licenses sources

# Plan §20.5 deterministic acceptance measures: runs the tests behind each
# measure and writes target/acceptance/deterministic-report.json. Not part of
# `check` (whose tests include every one it runs); CI runs it in the offline
# job. `just acceptance --quick` skips the slow trial-task rehearsals.
acceptance *options:
    python3 scripts/acceptance-measures.py {{options}}

# The CI steps `just check` leaves out because each takes minutes: the offline job, the
# install block of docs/quickstart.md, the minimum Rust version and the Milestone B proof
# (of the committed tree; its report stays in target/milestone-b.json). Keep TMPDIR to 70
# characters or fewer (84 for `check`): the release-trial harness puts a Unix socket below
# it, and a socket path holds at most 107 bytes.
check-slow: offline
    #!/usr/bin/env bash
    set -euo pipefail
    binary="$(python3 scripts/built_binary.py)"
    scratch="$(mktemp -d)"
    trap 'rm -rf -- "$scratch"' EXIT
    minimum="$(sed -n 's/^rust-version = "\(.*\)"$/\1.0/p' Cargo.toml)"
    set -x
    python3 scripts/check-readme-quickstart.py "$binary" --install "$scratch/install"
    cargo "+$minimum" check --locked --workspace --all-targets --all-features
    python3 scripts/prove_milestone_b.py "$binary" --output target/milestone-b.json

# The CI offline job: every test, then the acceptance measures, with loopback and no other
# network, a cleared environment and a minimal PATH (scripts/offline-job.sh).
offline:
    cargo fetch --locked
    bash scripts/offline-job.sh cargo test --locked --offline --workspace --all-features --no-fail-fast
    bash scripts/offline-job.sh python3 scripts/acceptance-measures.py --offline

# Plan §10.5 benchmarks on release builds; writes target/bench/report.json.
# Not part of `check` (a smoke run of the harness is). Pass options through,
# e.g. `just bench --samples 50 --fixtures target/bench/fixtures`.
bench *options:
    cargo build --release --locked -p investigation-cli -p investigation-bench
    target/release/investigation-bench {{options}}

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
