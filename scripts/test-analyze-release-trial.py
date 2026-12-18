#!/usr/bin/env python3
"""Tests for scripts/analyze-release-trial.py (W14.13) on synthetic graded rows and trials.

    test-analyze-release-trial.py [--bin BIN]

Covers: a known paired effect recovered by the estimator (variant and model averaging, equal domain
weight); stratified resampling that keeps domain counts; determinism under the fixed seed; missing and
timed-out runs scored 0; the verdict on each threshold edge; the wall-time definition; and refusal of
a non-gate, unfrozen, tampered or wrong-digest trial, checked against the harness's gate_evidence().
With --bin it also runs the analysis end to end on a development dry run of the harness.
Run by crates/investigation-cli/tests/release_trial_analysis.rs.
"""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import shutil
import stat
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/analyze-release-trial.py"
A = runpy.run_path(str(SCRIPT))
H = A["harness"]()
DOMAINS = ("architecture", "debugging", "measurement", "source-research")
MODELS = ("model-a", "model-b")
WARRANTED, UNWARRANTED = 5, 2
GATE = {"gate_evidence": True, "reason": None}
COMPLETE = {"planned": 1, "attempted": 1, "complete": True, "not_run": [], "reused_session_ids": []}


def grade(correct, flagged=0):
    return {"correct": {f"w{i}": i < correct for i in range(WARRANTED)},
            "unwarranted": {f"u{i}": i < flagged for i in range(UNWARRANTED)},
            "accuracy": correct / WARRANTED, "missed_warranted": WARRANTED - correct,
            "false_promotion_rate": flagged / UNWARRANTED}


def rows_for(families, score, wall=lambda arm, family, variant, model: 1000, status=None):
    """Primary rows. families: [(family, domain, twin)]; score(arm, family, variant, model) -> correct
    count, or None for no grade; status(...) -> status string."""
    rows, sequence = [], 0
    for family, domain, twin in families:
        for variant in ("original", twin):
            for model in MODELS:
                for arm in ("notes", "inv"):
                    sequence += 1
                    correct = score(arm, family, variant, model)
                    found = status(arm, family, variant, model) if status else "completed"
                    rows.append({
                        "assignment": {"id": f"r{sequence:04d}", "sequence": sequence, "task_type": "family",
                                       "family": family, "variant": variant, "twin": variant, "domain": domain,
                                       "model": model, "arm": arm, "primary": True, "stage": None,
                                       "condition": None, "task": None},
                        "status": found,
                        "answer_grade": None if correct is None else grade(correct),
                        "mechanics_passed": None,
                        "cost_total": None if found == "not_run" else {
                            "wall_ms": wall(arm, family, variant, model), "input_tokens": 10,
                            "uncached_input_tokens": 7, "cached_input_tokens_reported": 3, "shell_calls": 2},
                    })
    return rows


def standard(per_domain=21):
    return [(f"{domain}-{i:02d}", domain, "missing" if i % 2 else "cosmetic")
            for domain in DOMAINS for i in range(per_domain)]


def run(graded, seed=A["SEED"], resamples=200, reconcile=COMPLETE, gate=GATE, trial=None):
    return A["analyze_rows"](graded, reconcile, gate, trial, seed, resamples, cost_fields=("wall_ms", "input_tokens"))


TESTS = []


def test(function):
    TESTS.append(function)
    return function


@test
def known_effect_with_variant_model_and_domain_weighting():
    # Domain architecture: one family with cell differences 0.4, 0.2, 0.0, -0.2 (family effect 0.1).
    # Every other domain: three families with effect 0. Equal domain weight gives 0.1 / 4 = 0.025;
    # weighting the ten families equally would give 0.01.
    families = [("arch-0", "architecture", "missing")] + [
        (f"{domain}-{i}", domain, "cosmetic") for domain in DOMAINS[1:] for i in range(3)]
    gains = {("original", "model-a"): 2, ("original", "model-b"): 1, ("missing", "model-a"): 0,
             ("missing", "model-b"): -1}

    def score(arm, family, variant, model):
        if arm == "notes" or family != "arch-0":
            return 2
        return 2 + gains[(variant, model)]
    report = run(rows_for(families, score))
    assert abs(report["primary"]["accuracy_difference"] - 0.025) < 1e-12, report["primary"]
    domains = report["diagnostics"]["per_domain"]
    assert abs(domains["architecture"]["estimate"] - 0.1) < 1e-12
    assert domains["debugging"]["families"] == 3 and domains["debugging"]["paired_cells"] == 12
    models = report["diagnostics"]["per_model"]
    assert abs(models["model-a"]["estimate"] - 0.4 / 2 / 4) < 1e-12, models  # (0.4 + 0) / 2 in arch
    twins = report["diagnostics"]["twin_types"]
    assert twins["missing"]["families"] == 1 and abs(twins["missing"]["twin_variant_effect"] - (-0.1)) < 1e-12
    assert abs(twins["original"]["variant_effect"] - 0.3 / 10) < 1e-12


@test
def constant_effect_gives_a_degenerate_interval():
    report = run(rows_for(standard(), lambda arm, *_: 4 if arm == "inv" else 2))
    primary = report["primary"]
    assert primary["assignments"] == 672 and primary["families"] == 84 and primary["paired_cells"] == 336
    assert abs(primary["accuracy_difference"] - 0.4) < 1e-12
    assert abs(primary["interval"]["low"] - 0.4) < 1e-12 and abs(primary["interval"]["high"] - 0.4) < 1e-12


@test
def stratified_resampling_keeps_domain_counts():
    sizes = [3, 7, 1, 5]
    draws = list(A["resample"](sizes, 872308, 500))
    assert len(draws) == 500
    varied = False
    for draw in draws:
        assert [len(indices) for indices in draw] == sizes
        for indices, n in zip(draw, sizes):
            assert all(0 <= i < n for i in indices)
        varied |= draw[1] != list(range(7))
    assert varied
    families = A["build_families"](rows_for(
        [(f"{d}-{i}", d, "missing") for d, n in zip(DOMAINS, sizes) for i in range(n)],
        lambda arm, family, *_: int(family[-1]) % 5 if arm == "inv" else 0))
    groups = A["strata"](families)
    assert [domain for domain, _ in groups] == sorted(DOMAINS)
    for draw in A["resample"]([len(e) for _, e in groups], 1, 50):
        chosen = [(domain, [entries[i] for i in indices]) for (domain, entries), indices in zip(groups, draw)]
        for (domain, entries), (_, picked) in zip(groups, chosen):
            assert len(picked) == len(entries) and all(entry["domain"] == domain for entry in picked)


def heterogeneous():
    return rows_for(standard(), lambda arm, family, variant, model:
                    (hash_int(family + variant + model) % 4 + 1) if arm == "inv" else 1,
                    wall=lambda arm, family, variant, model: 900 + hash_int(arm + family + model) % 400)


def hash_int(text):
    return int(hashlib.sha256(text.encode()).hexdigest()[:8], 16)


@test
def fixed_seed_is_deterministic():
    first, second = run(heterogeneous()), run(heterogeneous())
    assert json.dumps(first, sort_keys=True) == json.dumps(second, sort_keys=True)
    other = run(heterogeneous(), seed=1)
    assert other["primary"]["interval"] != first["primary"]["interval"]
    assert other["primary"]["accuracy_difference"] == first["primary"]["accuracy_difference"]
    low, high = first["primary"]["interval"]["low"], first["primary"]["interval"]["high"]
    assert low < first["primary"]["accuracy_difference"] < high
    ratio = first["wall_time"]["ratio_interval"]
    assert ratio["low"] < first["wall_time"]["ratio_inv_to_notes"] < ratio["high"]


@test
def percentile_is_type_7():
    values = [float(i) for i in range(11)]
    assert A["percentile"](values, 0.025) == 0.25 and A["percentile"](values, 0.975) == 9.75
    assert A["percentile"]([3.0], 0.025) == 3.0


@test
def missing_and_timed_out_runs_score_zero_and_count_as_attempted():
    families = [("arch-0", "architecture", "missing")]

    def score(arm, family, variant, model):
        if arm == "inv" and model == "model-a":
            return None if variant == "original" else 0  # not run / timed out with an empty answer
        return 3

    def status(arm, family, variant, model):
        if arm == "inv" and model == "model-a":
            return "not_run" if variant == "original" else "timed_out"
        return "completed"
    report = run(rows_for(families, score, status=status))
    primary = report["primary"]
    # Cells: (orig, a) -0.6, (orig, b) 0, (missing, a) -0.6, (missing, b) 0.
    assert abs(primary["accuracy_difference"] - (-0.3)) < 1e-12, primary
    assert primary["rows_without_grade_scored_zero"] == 1 and primary["assignments"] == 8
    errors = report["diagnostics"]["errors"]["inv"]
    assert errors["all"]["missed_warranted_runs"] == {"numerator": 4, "denominator": 4, "rate": 1.0}
    assert errors["all"]["missed_warranted_items"]["numerator"] == 5 + 5 + 2 + 2
    assert errors["all"]["missed_warranted_items"]["denominator"] == 20
    assert errors["interrupted"]["runs"] == 2 and errors["all"]["ungraded_runs_scored_zero"] == 1
    assert report["diagnostics"]["statuses"]["inv"] == {"not_run": 1, "timed_out": 1, "completed": 2}
    wall = report["wall_time"]
    assert wall["runs_without_wall_time"] == {"inv": 1, "notes": 0}


@test
def wall_time_sums_phases_and_excludes_setup():
    with tempfile.TemporaryDirectory() as directory:
        run_dir = Path(directory) / "runs/r0001"
        run_dir.mkdir(parents=True)
        (run_dir / "run.json").write_text(json.dumps({
            "phases": {"investigator": {"cost": {"wall_ms": 100}}, "successor": {"cost": {"wall_ms": 50}}},
            "setup_and_harness_ms": 999}))
        row = {"assignment": {"id": "r0001"}, "cost_total": {"wall_ms": None}}
        assert A["run_wall_ms"](row, directory) == 150
        assert A["run_wall_ms"]({"assignment": {"id": "r0001"}, "cost_total": {"wall_ms": 7}}, directory) == 7
        assert A["run_wall_ms"]({"assignment": {"id": "r0002"}, "cost_total": None}, directory) is None
    report = run(rows_for(standard(1), lambda *_: 3, wall=lambda arm, *_: 1250 if arm == "inv" else 1000))
    assert report["wall_time"]["mean_ms"] == {"inv": 1250.0, "notes": 1000.0}
    assert report["wall_time"]["ratio_inv_to_notes"] == 1.25


@test
def verdict_threshold_edges():
    verdict = A["verdict"]
    assert verdict(0.10, 1.25, COMPLETE, 672, GATE)["verdict"] == "PASS"
    assert verdict(0.09999999999999998, 1.2500000000000002, COMPLETE, 672, GATE)["verdict"] == "PASS"
    low = verdict(0.0999, 1.0, COMPLETE, 672, GATE)
    assert low["verdict"] == "WITHHELD" and len(low["reasons"]) == 1 and "lower endpoint" in low["reasons"][0]
    slow = verdict(0.5, 1.2501, COMPLETE, 672, GATE)
    assert slow["verdict"] == "WITHHELD" and len(slow["reasons"]) == 1 and "wall time" in slow["reasons"][0]
    incomplete = dict(COMPLETE, complete=False, not_run=["r0001"], attempted=0)
    every = verdict(0.0, 2.0, incomplete, 671, {"gate_evidence": False, "reason": "a development dry run"})
    assert every["verdict"] == "WITHHELD" and len(every["reasons"]) == 5, every["reasons"]
    assert every["reasons"][0].startswith("NOT GATE EVIDENCE")
    assert verdict(None, None, COMPLETE, 672, GATE)["verdict"] == "WITHHELD"
    assert verdict(0.2, 1.0, COMPLETE, 671, GATE)["verdict"] == "WITHHELD"
    # End to end at both edges at once: cell differences 0.2, 0, 0.2, 0 (a float mean just under 0.1)
    # and a wall ratio of exactly 1.25.
    rows = rows_for(standard(), lambda arm, family, variant, model:
                    3 if arm == "inv" and model == "model-a" else 2,
                    wall=lambda arm, *_: 1250 if arm == "inv" else 1000)
    report = run(rows)
    assert report["primary"]["interval"]["low"] < 0.1, report["primary"]["interval"]
    assert report["verdict"]["verdict"] == "PASS", report["verdict"]
    slower = rows_for(standard(), lambda arm, family, variant, model:
                      3 if arm == "inv" and model == "model-a" else 2,
                      wall=lambda arm, *_: 1251 if arm == "inv" else 1000)
    assert run(slower)["verdict"]["reasons"] == [
        "CLI mean wall time is 1.2510 times the notes mean, above 1.25"]


@test
def unpaired_records_are_rejected():
    rows = rows_for(standard(1), lambda *_: 3)
    try:
        run(rows[1:])
    except A["AnalysisError"]:
        pass
    else:
        raise AssertionError("an unpaired cell was accepted")


def make_trial(root, name, plan_fields, rows, freeze=True):
    trial = root / name
    (trial / "grades").mkdir(parents=True)
    plan = {"schema_version": "inv.release-trial-plan.v1", **plan_fields,
            "assignments": [row["assignment"] for row in rows]}
    (trial / "plan.json").write_text(json.dumps(plan, indent=2))
    (trial / "plan.sha256").write_text(H["sha_file"](trial / "plan.json") + "\n")
    (trial / "grades/graded-runs.json").write_text(json.dumps(rows))
    (trial / "grades/reconcile.json").write_text(json.dumps(
        {"planned": len(rows), "attempted": len(rows), "not_run": [], "statuses": {"completed": len(rows)},
         "aborted_attempts": [], "deviations": [{"kind": "run_aborted", "assignment": "r0001"}],
         "reused_session_ids": [], "complete": True}))
    if freeze:
        H["freeze"](trial)
    return trial


def writable(path):
    for item in [path, *path.rglob("*")]:
        if not item.is_symlink():
            item.chmod(stat.S_IMODE(item.stat().st_mode) | stat.S_IWUSR)


def refused(trial, **options):
    try:
        A["analyze"](trial, **options)
    except A["Refused"] as error:
        return str(error)
    return None


@test
def refusals_follow_the_harness_rule_and_the_freeze():
    root = Path(tempfile.mkdtemp(prefix="analysis-test-"))
    try:
        rows = rows_for(standard(), lambda arm, *_: 4 if arm == "inv" else 2,
                        wall=lambda arm, *_: 1100 if arm == "inv" else 1000)
        plans = {"sealed": {"split": "sealed"},
                 "development": {"split": "development"},
                 "exploratory": {"split": "sealed", "exploratory": True, "exploratory_reason": "try model c",
                                 "gate_evidence": False}}
        for name, fields in plans.items():
            trial = make_trial(root, name, fields, rows)
            expected = H["gate_evidence"](json.loads((trial / "plan.json").read_text()))
            reason = refused(trial)
            assert (reason is None) == expected["gate_evidence"], (name, reason)
            if reason:
                assert "not gate evidence" in reason
                report = A["analyze"](trial, allow_non_gate=True)
                assert report["label"] == "NOT GATE EVIDENCE" and report["gate_evidence"] is False
                assert report["verdict"]["verdict"] == "WITHHELD"
            else:
                report = A["analyze"](trial)
                assert report["gate_evidence"] is True and report["label"] is None
                assert report["verdict"]["verdict"] == "PASS", report["verdict"]
                assert report["frozen_digest"] == json.loads((trial / "frozen.json").read_text())["digest"]
                assert report["analysis_script_sha256"] == H["sha_file"](SCRIPT)
                assert report["seed"] == 872308 and report["resamples"] == 10_000
                assert report["diagnostics"]["deviations"]["by_kind"]["run_aborted"]["count"] == 1
                assert refused(trial, expected_digest="0" * 64).startswith("frozen digest")
                assert refused(trial, expected_digest=report["frozen_digest"]) is None
        unfrozen = make_trial(root, "unfrozen", plans["sealed"], rows, freeze=False)
        assert "no frozen.json" in refused(unfrozen)
        assert "no frozen.json" in refused(unfrozen, allow_non_gate=True)
        tampered = root / "sealed"
        writable(tampered)
        graded = json.loads((tampered / "grades/graded-runs.json").read_text())
        graded[0]["answer_grade"] = grade(5)
        (tampered / "grades/graded-runs.json").write_text(json.dumps(graded))
        assert "changed since it was frozen" in refused(tampered)
        assert "changed since it was frozen" in refused(tampered, allow_non_gate=True)
        cli = subprocess.run([sys.executable, str(SCRIPT), str(root / "development")], capture_output=True, text=True)
        assert cli.returncode == 2 and "not gate evidence" in cli.stderr, cli
    finally:
        writable(root)
        shutil.rmtree(root)


def dry_run_end_to_end(binary):
    root = Path(tempfile.mkdtemp(prefix="analysis-dry-run-"))
    try:
        # One family and the task types the assertions read: the full set is the self-test's dry run.
        family = sorted(H["CaseSet"]("development").entries)[0]
        trial, _ = H["dry_run"](binary, root / "trial", parallel=4, subset_family=[family],
                                subset_task_type=["family", "lookup", "task-5", "task-10"])
        cli = subprocess.run([sys.executable, str(SCRIPT), str(trial)], capture_output=True, text=True)
        assert cli.returncode == 2 and "not gate evidence" in cli.stderr, cli.stderr
        output, markdown = root / "report.json", root / "report.md"
        cli = subprocess.run([sys.executable, str(SCRIPT), str(trial), "--allow-non-gate", "--output", str(output),
                              "--markdown", str(markdown)], capture_output=True, text=True)
        assert cli.returncode == 0, cli.stderr
        report = json.loads(output.read_text())
        assert report["label"] == "NOT GATE EVIDENCE" and report["verdict"]["verdict"] == "WITHHELD"
        assert report["primary"]["assignments"] == 4 and report["primary"]["families"] == 1
        assert report["wall_time"]["runs_with_wall_time"] == {"inv": 2, "notes": 2}
        assert report["frozen_verified"] is True and len(report["frozen_digest"]) == 64
        assert {row["task_type"] for row in report["secondary"]["rows"]} >= {"lookup", "task-5", "task-10"}
        assert "NOT GATE EVIDENCE" in markdown.read_text()
    finally:
        writable(root)
        shutil.rmtree(root)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("--bin", help="also analyse a development dry run made with this binary")
    args = parser.parse_args()
    failed = []
    cases = list(TESTS) + ([lambda: dry_run_end_to_end(args.bin)] if args.bin else [])
    names = [case.__name__ for case in TESTS] + (["dry_run_end_to_end"] if args.bin else [])
    for name, case in zip(names, cases):
        try:
            case()
            print(f"ok    {name}")
        except Exception as error:  # noqa: BLE001 - report every failing case
            failed.append(name)
            print(f"FAIL  {name}: {type(error).__name__}: {error}")
    print(f"{len(cases) - len(failed)} of {len(cases)} analysis tests passed.")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
