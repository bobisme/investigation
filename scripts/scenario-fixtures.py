#!/usr/bin/env python3
"""Rebuild the Scenario A, B, C and D fixture workspaces from the scenario proofs.

Each scenario under fixtures/scenarios/ is a checked-in canonical workspace
(investigation.toml and state/). Tests and `demo` only read them; only this script
writes them:

  python3 scripts/scenario-fixtures.py BINARY                     # rebuild every scenario
  python3 scripts/scenario-fixtures.py BINARY --only scenario-b   # one scenario

Rebuild only when a scenario proof gains records worth keeping: every ID and timestamp
changes, so the whole fixture changes. The `demo` command replays these workspaces'
journals (crates/investigation-cli/src/demo.rs), so a rebuild changes the demo workspaces
too.

The checked-in configs still carry the `[vault_policy]` table of the removed vault
projection (ADR 0043), which every build accepts; a rebuild writes the config the
current `init` writes instead.
"""

import argparse
import os
from pathlib import Path
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "fixtures/scenarios"
SCENARIOS = ("scenario-a", "scenario-b", "scenario-c", "scenario-d")


def keep_workspace(source, scenario):
    target = FIXTURES / scenario
    if target.exists():
        shutil.rmtree(target)
    target.mkdir(parents=True)
    shutil.copy2(source / "investigation.toml", target / "investigation.toml")
    shutil.copytree(source / "state", target / "state")
    # The store keeps retained blobs read-only; a checked-in copy must stay
    # writable, or a later git checkout cannot replace it.
    for path in (target / "state").rglob("*"):
        path.chmod(path.stat().st_mode | 0o200)


def rebuild_workspaces(binary, scratch, scenarios):
    proofs = scratch / "proofs"
    proofs.mkdir()
    builders = {
        "scenario-a": lambda: subprocess.run(
            [sys.executable, ROOT / "scripts/scenario_a_proof.py", binary, proofs / "handoff.json",
             "--workspace", proofs / "scenario-a"],
            cwd=ROOT, check=True, stdout=subprocess.DEVNULL,
        ),
        "scenario-b": lambda: subprocess.run(
            [sys.executable, ROOT / "scripts/scenario_b_proof.py", "--bin", binary,
             "--workspace", proofs / "scenario-b"],
            cwd=ROOT, check=True, stdout=subprocess.DEVNULL,
        ),
        "scenario-c": lambda: subprocess.run(
            [sys.executable, ROOT / "scripts/scenario_c_proof.py", "--bin", binary,
             "--workspace", proofs / "scenario-c"],
            cwd=ROOT, check=True, stdout=subprocess.DEVNULL,
        ),
        "scenario-d": lambda: subprocess.run(
            ["cargo", "test", "--locked", "--quiet", "-p", "investigation-cli", "--test", "cli",
             "scenario_d::scenario_d_baseline_conditional_conclusion_from_sources_alone", "--", "--exact"],
            cwd=ROOT, check=True, stdout=subprocess.DEVNULL,
            env={**os.environ, "INVESTIGATION_KEEP_SCENARIO_D": str(proofs / "scenario-d")},
        ),
    }
    for scenario in scenarios:
        builders[scenario]()
        keep_workspace(proofs / scenario, scenario)
        print(f"{scenario}: rebuilt")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("binary", type=Path)
    parser.add_argument("--only", action="append", choices=SCENARIOS,
                        help="Rebuild only this scenario (repeatable).")
    args = parser.parse_args()
    chosen = tuple(args.only) if args.only else SCENARIOS
    binary = args.binary.resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="scenario-fixtures-") as directory:
        rebuild_workspaces(binary, Path(directory), chosen)


if __name__ == "__main__":
    main()
