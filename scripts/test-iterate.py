#!/usr/bin/env python3
"""Tests for scripts/iterate.py (bn-32dc), the development loop on a spent development set.

    test-iterate.py [--bin BIN]

Covers: stratified, seeded and nested family subsets, short family IDs and the reserve; dealing
whole blocks to per-host lanes; the baseline comparison on shared cells with the analyzer's
estimator; refusal of sealed trial and opened bundle paths; the harness's development-only
--subset-* filters. With --bin it also runs the loop end to end on the stub backend: two lanes that
each stop once on a fake login check and resume by themselves, grading, a saved baseline, and a
second run compared with it. Run by crates/investigation-cli/tests/release_trial_iterate.rs.
"""

import argparse
from collections import Counter
import json
import os
from pathlib import Path
import runpy
import subprocess
import sys
import tempfile
import types


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/iterate.py"
I = runpy.run_path(str(SCRIPT))
H = I["module"](I["HARNESS_PATH"])
DOMAINS = ("architecture", "debugging", "measurement", "source-research")
RESULTS = []


def check(name, condition, detail=None):
    RESULTS.append((name, bool(condition), detail))


def raises(function, *arguments, kind=None):
    try:
        function(*arguments)
    except Exception as error:  # noqa: BLE001
        return kind is None or isinstance(error, kind), str(error)
    return False, "no exception"


# --- Subset selection ----------------------------------------------------------------------------


def test_subsets():
    pool, reserve = I["family_pool"]("spent-038d6b1f", False)
    check("pool_leaves_out_the_reserve", len(pool) == 64 and not set(pool) & set(reserve) and len(reserve) == 20,
          (len(pool), len(reserve)))
    eight = I["select_families"](pool, 8)
    per_domain = Counter(pool[family] for family in eight)
    check("eight_families_two_per_domain", per_domain == Counter({domain: 2 for domain in DOMAINS}), per_domain)
    check("subset_reproducible", eight == I["select_families"](pool, 8))
    sixteen = I["select_families"](pool, 16)
    check("subsets_nested_under_one_seed", set(eight) <= set(sixteen) and len(sixteen) == 16)
    check("seed_changes_subset", eight != I["select_families"](pool, 8, 7))
    nine = Counter(pool[family] for family in I["select_families"](pool, 9))
    check("quotas_differ_by_at_most_one", max(nine.values()) - min(nine.values()) == 1 and sum(nine.values()) == 9)
    everything = I["select_families"](pool, len(pool))
    check("whole_pool_selectable", sorted(everything) == sorted(pool))
    ok, _ = raises(I["select_families"], pool, 0, kind=I["IterateError"])
    check("zero_families_refused", ok)
    ok, _ = raises(I["select_families"], pool, len(pool) + 1, kind=I["IterateError"])
    check("too_many_families_refused", ok)
    short = I["resolve_family_ids"](["debugging-01", "spent-038d6b1f-architecture-02"], pool, reserve, "spent-038d6b1f")
    check("short_family_ids_resolve", short == ["spent-038d6b1f-architecture-02", "spent-038d6b1f-debugging-01"], short)
    ok, message = raises(I["resolve_family_ids"], [reserve[0]], pool, reserve, "spent-038d6b1f", kind=I["IterateError"])
    check("reserve_family_needs_include_reserve", ok and "reserve" in message, message)
    with_reserve, _ = I["family_pool"]("spent-038d6b1f", True)
    check("include_reserve_widens_pool", len(with_reserve) == 84 and set(reserve) <= set(with_reserve))


# --- Lanes ---------------------------------------------------------------------------------------


def plan_assignments(models, blocks_per_model):
    assignments, sequence, block = [], 0, 0
    for model in models:
        for _ in range(blocks_per_model[model]):
            block += 1
            for arm in ("inv", "notes"):
                sequence += 1
                assignments.append({"id": f"r{sequence:04d}", "sequence": sequence, "block": f"b{block:04d}",
                                    "model": model, "arm": arm})
    return assignments


def test_deal():
    hosts = {"haiku": "claude", "gpt-6-luna": "codex"}
    assignments = plan_assignments(["haiku", "gpt-6-luna"], {"haiku": 9, "gpt-6-luna": 3})
    lanes = I["deal"](assignments, 4, hosts.get)
    dealt = [item for lane in lanes for item in lane["assignments"]]
    check("every_assignment_dealt_once", sorted(dealt) == sorted(item["id"] for item in assignments))
    block_of = {item["id"]: item["block"] for item in assignments}
    lane_of_block = {}
    whole = True
    for lane in lanes:
        for assignment in lane["assignments"]:
            whole &= lane_of_block.setdefault(block_of[assignment], lane["name"]) == lane["name"]
    check("blocks_stay_whole", whole)
    model_of = {item["id"]: item["model"] for item in assignments}
    check("lane_holds_one_host", all(len({hosts[model_of[item]] for item in lane["assignments"]}) == 1
                                     and lane["host"] == hosts[model_of[lane["assignments"][0]]] for lane in lanes))
    per_host = Counter(lane["host"] for lane in lanes)
    check("lanes_follow_block_counts", per_host == Counter({"claude": 3, "codex": 1}), per_host)
    sizes = sorted(len(lane["blocks"]) for lane in lanes if lane["host"] == "claude")
    check("round_robin_balances_blocks", sizes == [3, 3, 3], sizes)
    order = [item["id"] for item in assignments]
    check("lane_keeps_plan_order", all(lane["assignments"] == sorted(lane["assignments"], key=order.index)
                                       for lane in lanes))
    few = I["deal"](assignments, 1, hosts.get)
    check("every_host_gets_a_lane", sorted(lane["host"] for lane in few) == ["claude", "codex"])
    one = I["deal"](plan_assignments(["haiku"], {"haiku": 1}), 3, hosts.get)
    check("no_empty_lanes", len(one) == 1 and len(one[0]["blocks"]) == 1)


# --- Comparison ----------------------------------------------------------------------------------


def row(family, domain, variant, model, arm, correct, status="completed", flagged=0, primary=True, out=0.5):
    grade = {"correct": {f"w{i}": i < correct for i in range(5)},
             "unwarranted": {f"u{i}": i < flagged for i in range(2)},
             "accuracy": correct / 5, "missed_warranted": 5 - correct, "false_promotion_rate": flagged / 2}
    return {"assignment": {"id": f"{family}-{variant}-{model}-{arm}", "block": "b", "task_type": "family",
                           "family": family, "variant": variant, "twin": "original" if variant == "original" else variant,
                           "domain": domain, "model": model, "arm": arm, "primary": primary, "stage": None,
                           "condition": None},
            "status": status, "answer_grade": grade, "mechanics_passed": None,
            "cost_total": {"wall_ms": 100_000 if arm == "inv" else 80_000, "output_tokens": 1000},
            "diagnostics": {"output_fraction": {"investigator": out, "successor": out / 2},
                            "cli_calls": 10 if arm == "inv" else 0, "cli_errors": 2 if arm == "inv" else 0,
                            "help_calls": 1, "help_bytes": 4096 if arm == "inv" else 0,
                            "says_shell_unavailable": False, "limit": []}}


def trial_rows(families, inv_correct, notes_correct, models=("m1",), out=0.5):
    rows = []
    for family, domain in families:
        for variant in ("original", "missing"):
            for model in models:
                rows.append(row(family, domain, variant, model, "inv", inv_correct(family), out=out))
                rows.append(row(family, domain, variant, model, "notes", notes_correct(family), out=out))
    return rows


def test_compare():
    families = [(f"f{domain[:3]}{index}", domain) for domain in DOMAINS for index in range(3)]
    baseline = trial_rows(families, lambda family: 3, lambda family: 3, out=0.5)
    current = trial_rows(families + [("fnew0", "debugging")], lambda family: 4, lambda family: 3, out=0.9)
    result = I["compare"](current, baseline)
    check("comparison_uses_shared_runs_only", result["shared_runs"] == len(baseline) and result["only_current"] == 4
          and result["only_baseline"] == 0, (result["shared_runs"], result["only_current"]))
    changes = result["change_intervals"]
    check("inv_accuracy_change_estimated", abs(changes["accuracy_inv"]["estimate"] - 0.2) < 1e-9
          and abs(changes["accuracy_inv"]["interval"]["low"] - 0.2) < 1e-9, changes["accuracy_inv"])
    check("notes_accuracy_unchanged", abs(changes["accuracy_notes"]["estimate"]) < 1e-9)
    check("paired_difference_change", abs(changes["paired_difference"]["estimate"] - 0.2) < 1e-9)
    current_paired = result["current"]["paired"]
    check("paired_on_shared_cells_with_analyzer", current_paired["cells"] == 24 and current_paired["families"] == 12
          and abs(current_paired["estimate"] - 0.2) < 1e-9, current_paired)
    inv = result["current"]["by_model_arm"]["m1"]["inv"]
    check("output_cap_counted", inv["output_tokens_vs_cap"]["any_phase_at_or_above_80pct"] == 24
          and abs(inv["output_tokens_vs_cap"]["investigator"]["p90"] - 0.9) < 1e-9)
    check("cli_metrics_per_run", inv["cli_calls_per_run"] == 10 and inv["cli_errors_per_run"] == 2
          and inv["help_bytes_per_run"] == 4096)
    check("wall_seconds_per_arm", inv["wall_s_mean"] == 100 and
          result["current"]["by_model_arm"]["m1"]["notes"]["wall_s_mean"] == 80)
    check("deltas_reported", abs(result["deltas"]["m1"]["inv"]["mean_accuracy"] - 0.2) < 1e-9
          and abs(result["deltas"]["m1"]["inv"]["output_tokens_vs_cap.investigator.p50"] - 0.4) < 1e-9,
          result["deltas"]["m1"]["inv"])
    flagged = trial_rows(families, lambda family: 5, lambda family: 3)
    flagged[0] = row(*families[0], "original", "m1", "inv", 2, status="budget_exhausted", flagged=1)
    summary = I["summarize"](flagged)["by_model_arm"]["m1"]["inv"]
    check("false_promotions_and_statuses", summary["false_promotion_runs"]["numerator"] == 1
          and summary["statuses"] == {"budget_exhausted": 1, "completed": 23}
          and summary["missed_warranted_items"]["numerator"] == 3, summary)
    one_arm = [item for item in current if item["assignment"]["arm"] == "inv"]
    alone = I["compare"](one_arm, [item for item in baseline if item["assignment"]["arm"] == "inv"])
    check("one_arm_runs_compare_without_pairs", alone["current"]["paired"] is None
          and abs(alone["change_intervals"]["accuracy_inv"]["estimate"] - 0.2) < 1e-9
          and alone["change_intervals"]["paired_difference"] is None)
    text = I["markdown"]({"meta": {"name": "t", "dev_set": "spent-038d6b1f", "models": ["m1"], "arms": ["inv", "notes"],
                                   "variants": ["original", "twin"], "tasks": [], "binary": {"commit": "abc"},
                                   "backend": "stub", "lanes": []},
                          "summary": result["current"], "comparison": {"baseline_name": "b", **result}})
    check("markdown_has_comparison", "Against baseline `b`" in text and "NOT GATE EVIDENCE" in text
          and "baseline → current" in text)


# --- Refusals and the harness filters ------------------------------------------------------------


def test_refusals():
    with tempfile.TemporaryDirectory() as scratch:
        evaluator = Path(scratch) / "evaluator"
        for name in ("trial-038d6b1f/runs", "opened-038d6b1f", "trial-x"):
            ok, _ = raises(I["refuse_sealed_path"], evaluator / name, evaluator, kind=I["IterateError"])
            check(f"refuses_{name.split('/')[0]}", ok)
        for name in ("adapter/adapter.py", "lanes-038d6b1f"):
            I["refuse_sealed_path"](evaluator / name, evaluator)
        I["refuse_sealed_path"](evaluator, evaluator)
        check("allows_adapter_and_other_paths", True)
    ok, message = raises(I["Store"], ROOT / "target/iterate", kind=I["IterateError"])
    check("root_inside_repository_refused", ok, message)
    cases = H["CaseSet"]("development", dev_set="spent-038d6b1f")
    family = cases.manifest["families"][0]["id"]
    sealed = types.SimpleNamespace(split="sealed", manifest=cases.manifest, reserve=cases.reserve)
    args = types.SimpleNamespace(subset_family=[family], subset_variant=[], subset_task_type=[], subset_arm=[])
    ok, message = raises(H["development_subset"], args, sealed, kind=H["HarnessError"])
    check("harness_subset_refused_on_sealed", ok and "development split only" in message, message)
    check("harness_no_subset_is_none", H["development_subset"](types.SimpleNamespace(), sealed) is None)
    held = types.SimpleNamespace(subset_family=[cases.reserve[0]], subset_variant=[], subset_task_type=[], subset_arm=[])
    ok, message = raises(H["development_subset"], held, cases, kind=H["HarnessError"])
    check("harness_reserve_family_refused", ok and "reserve" in message, message)
    subset = H["development_subset"](types.SimpleNamespace(subset_family=[family], subset_variant=["twin"],
                                                           subset_task_type=["family"], subset_arm=["inv"]), cases)
    kept = H["apply_subset"](H["units"](cases), subset)
    check("harness_subset_filters_units", len(kept) == 1 and kept[0]["family"] == family
          and kept[0]["variant"] != "original" and kept[0]["arms"] == ["inv"], kept)


# --- End to end on the stub backend --------------------------------------------------------------


# Two lanes of one host can run the check at the same moment; creating the marker with O_EXCL lets
# exactly one of them stop, where exists-then-write let both stop under load (bn-1y8s).
FAKE_LOGIN = """import os
import sys
try:
    os.close(os.open(sys.argv[1], os.O_CREAT | os.O_EXCL | os.O_WRONLY))
except FileExistsError:
    sys.exit(0)
sys.exit(3)
"""


def run_iterate(root, *arguments):
    return subprocess.run([sys.executable, "-B", str(SCRIPT), "--root", str(root), *arguments],
                          capture_output=True, text=True, check=False)


def test_end_to_end(binary):
    with tempfile.TemporaryDirectory(prefix="iterate-test-") as scratch:
        scratch = Path(scratch)
        root = scratch / "root"
        fake = scratch / "fake-login.py"
        fake.write_text(FAKE_LOGIN)
        login = f"{sys.executable} {fake} {scratch}/stopped-{{host}}"
        base = ["run", "--bin", binary, "--binary-commit", "test", "--backend", "stub", "--models", "m1,m2",
                "--host", "m1=claude", "--host", "m2=codex", "--lanes", "3", "--login-wait", "0",
                "--no-login-nudge", "--login-check-command", login]
        first = run_iterate(root, *base, "--families", "2", "--name", "first", "--save-baseline", "b1")
        check("stub_run_succeeds", first.returncode == 0, first.stderr[-2000:])
        if first.returncode != 0:
            return
        home = root / "trials/first"
        meta = json.loads((home / "iterate.json").read_text())
        results = meta["lane_results"][0]["results"]
        stops = Counter()
        for lane in meta["lanes"]:
            stops[lane["host"]] += results[lane["name"]]["login_stops"]
        # The fake check stops each host once: the first lane of that host to reach it waits and resumes.
        check("lanes_resume_after_login_stop", stops == Counter({"claude": 1, "codex": 1})
              and all(result["exit"] == 0 for result in results.values()), (stops, results))
        check("lanes_per_host", sorted(lane["host"] for lane in meta["lanes"]) == ["claude", "claude", "codex"]
              or sorted(lane["host"] for lane in meta["lanes"]) == ["claude", "codex", "codex"], meta["lanes"])
        trial = home / "trial"
        plan = json.loads((trial / "plan.json").read_text())
        check("plan_is_the_subset", plan["subset"]["families"] == meta["families"] and len(meta["families"]) == 2
              and {item["task_type"] for item in plan["assignments"]} == {"family"}
              and len(plan["assignments"]) == 2 * 2 * 2 * 2, plan.get("subset"))
        check("trial_graded_and_frozen", (trial / "frozen.json").is_file())
        check("reports_written_beside_trial", all((home / name).is_file() for name in
                                                  ("report.json", "report.md", "analysis.json", "diagnostics.json")))
        check("stdout_is_markdown", first.stdout.startswith("## iterate first") and "Saved baseline `b1`" in first.stdout)
        check("baseline_saved", (root / "baselines/b1.json").is_file())
        analysis = json.loads((home / "analysis.json").read_text())
        check("analysis_not_gate_evidence", analysis.get("label") == "NOT GATE EVIDENCE"
              and analysis["verdict"]["verdict"] == "WITHHELD")
        again = run_iterate(root, *base, "--families", "2", "--name", "again", "--save-baseline", "b1")
        check("existing_baseline_not_replaced", again.returncode == 2 and "exists" in again.stderr, again.stderr)
        shared = meta["families"][0]
        second = run_iterate(root, *base, "--family-ids", f"{shared},{meta['families'][1]}", "--variants", "original",
                             "--name", "second", "--baseline", "b1")
        check("second_run_compares", second.returncode == 0 and "Against baseline `b1`" in second.stdout,
              second.stderr[-2000:])
        if second.returncode == 0:
            report = json.loads((root / "trials/second/report.json").read_text())
            comparison = report["comparison"]
            check("comparison_on_shared_cells", comparison["shared_runs"] == 2 * 2 * 2
                  and comparison["only_baseline"] == 8 and comparison["only_current"] == 0,
                  {key: comparison[key] for key in ("shared_runs", "only_current", "only_baseline")})
            check("stub_change_is_zero", abs(comparison["change_intervals"]["accuracy_inv"]["estimate"]) < 1e-9)
        listed = run_iterate(root, "baselines")
        check("baselines_listed", listed.returncode == 0 and listed.stdout.startswith("b1\t"), listed.stdout)
        evaluator_root = Path.home() / ".local/share/investigation-evaluator/trial-iterate-test"
        refused = run_iterate(evaluator_root, "baselines")
        check("refuses_root_under_evaluator_trial", refused.returncode == 2 and "refused" in refused.stderr
              and not evaluator_root.exists(), refused.stderr)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", help="run the end-to-end stub loop with this binary")
    args = parser.parse_args()
    test_subsets()
    test_deal()
    test_compare()
    test_refusals()
    if args.bin:
        test_end_to_end(os.path.abspath(args.bin))
    failed = [(name, detail) for name, ok, detail in RESULTS if not ok]
    for name, detail in failed:
        print(f"FAIL {name}: {detail}")
    print(f"{len(RESULTS) - len(failed)} of {len(RESULTS)} iterate tests passed.")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
