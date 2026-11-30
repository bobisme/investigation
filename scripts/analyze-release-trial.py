#!/usr/bin/env python3
"""Preregistered analysis of one graded, frozen release trial (W14.13, plan §20.5).

    analyze-release-trial.py TRIAL [--output PATH] [--markdown PATH] [--expected-digest HEX] [--allow-non-gate]

Reads only. It implements docs/release-trial.md, "Primary outcome and decision" and "Execution and
analysis", over the records described in training/release-trial/protocol.md. It is the release
gate's pass rule. The method is documented in training/release-trial/protocol.md, "Analysis
(W14.13)"; this docstring fixes the parts that a reproduction needs exactly.

Admission (before any record is read for analysis)
  1. TRIAL/frozen.json must exist. The harness's own `verify()` (scripts/release-trial.py) recomputes
     every file's SHA-256 and the digest over that list; any changed, missing or added file refuses
     the trial. frozen.json's plan_sha256 must equal plan.json's digest and plan.sha256.
     `--expected-digest` also requires the frozen digest to equal a digest recorded elsewhere.
     These checks apply with or without --allow-non-gate.
  2. The harness's `admit_to_gate()` / `gate_evidence()` decides whether the plan may count: an
     exploratory plan or a development plan is refused. `--allow-non-gate` reports such a trial
     anyway, labelled NOT GATE EVIDENCE, and its verdict is always WITHHELD.

Primary outcome
  Rows: grades/graded-runs.json rows whose assignment has `primary: true` (672 on the sealed split:
  84 families x 2 variants x 2 models x 2 arms). A row's accuracy is `answer_grade.accuracy`, the
  proportion of warranted rubric items present. The harness grades every planned assignment that has
  a key, including runs that timed out, exhausted a budget or never ran; a missing answer is graded
  as empty and misses every warranted item. A row with `answer_grade: null` scores 0. No assignment
  is excluded: the frozen plan has no invalidation policy, so every status counts as attempted.
  Cell d(f, v, m) = accuracy(inv) - accuracy(notes) for family f, variant v, model m; each cell must
  have exactly one row per arm. Family effect D_f = mean of d over that family's cells (variants and
  models). Estimate = mean over domains of (mean of D_f over the domain's families): families weigh
  equally within a domain and the four domains equally.

Wall time
  A run's wall time is the sum of `wall_ms` over its phases (investigator plus successor);
  `setup_and_harness_ms` is excluded. It comes from `cost_total.wall_ms`; when that is null the
  phases in runs/<id>/run.json that carry `wall_ms` are summed. A planned run with no record has no
  wall time and is left out of the means (the count is reported; such a trial is incomplete and
  WITHHELD anyway). Mean per arm = plain mean over primary runs with a wall time. Ratio = CLI mean /
  notes mean. The 1.25 rule applies to this point ratio; its interval is reported alongside.

Bootstrap (accuracy, wall-time ratio and every subgroup interval share the same draws)
  rng = random.Random(872308) (CPython's Mersenne Twister; randrange is stable across 3.x).
  Domains are sorted by name; families within a domain are sorted by family ID. For replicate
  b = 1..10000, for each domain in that order, draw n_d indices with rng.randrange(n_d), where n_d is
  the domain's family count: a resample with replacement that keeps every domain's count. Each
  statistic is recomputed on the resampled families (with multiplicity). The two-sided 95% interval
  is the 2.5th and 97.5th percentiles of the 10,000 replicates, by linear interpolation between
  order statistics (h = (B - 1) p; the "type 7" rule, numpy's default).

Verdict
  PASS only if all hold: accuracy interval lower endpoint >= 0.10; CLI mean wall time <= 1.25 x
  notes mean (point ratio); reconcile.json says complete (no planned assignment unattempted and no
  reused session ID) and attempted == planned; the primary row count is the preregistered 672; and
  the trial is gate evidence. Otherwise WITHHELD with every failing reason. Comparisons allow 1e-9 for
  floating-point rounding.

Zero-error bound
  For an error class with zero observed in an arm, the report gives the exact one-sided 95% binomial
  (Clopper-Pearson) upper bound 1 - 0.05^(1/n) with n the number of independent families, and the
  rule of three (3/n) beside it.

Secondary outcomes (lookups, tasks 5-10, any `primary: false` row) are descriptive counts and means
per arm and never feed the verdict.

Exit status: 0 when a report is written (PASS or WITHHELD), 2 when the trial is refused.
"""

import argparse
from collections import Counter, defaultdict
import hashlib
import json
import math
from pathlib import Path
import random
import runpy
import sys


ROOT = Path(__file__).resolve().parents[1]
HARNESS_PATH = ROOT / "scripts/release-trial.py"
SCHEMA = "inv.release-trial-analysis.v1"
SEED = 872308
RESAMPLES = 10_000
LEVEL = 0.95
MIN_GAIN = 0.10
WALL_RATIO_MAX = 1.25
PRIMARY_ASSIGNMENTS = 672
EPS = 1e-9
ARMS = ("inv", "notes")
NOT_GATE = "NOT GATE EVIDENCE"

_HARNESS = None


def harness():
    """The release-trial harness module, loaded the way the other scripts load their helpers."""
    global _HARNESS
    if _HARNESS is None:
        _HARNESS = runpy.run_path(str(HARNESS_PATH))
    return _HARNESS


class Refused(Exception):
    """The trial may not be analysed (unfrozen, tampered with, or not gate evidence)."""


class AnalysisError(Exception):
    """The records do not have the shape the preregistered analysis needs."""


def sha_file(path):
    return hashlib.sha256(Path(path).read_bytes()).hexdigest()


def read_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


# --- Admission -----------------------------------------------------------------------------------


def admit(directory, allow_non_gate=False, expected_digest=None):
    """Frozen-record checks, then the gate's admission rule. Returns the admission facts."""
    directory = Path(directory).resolve()
    h = harness()
    if not (directory / "frozen.json").is_file():
        raise Refused(f"{directory} has no frozen.json: grade (and so freeze) the trial before analysing it")
    verified = h["verify"](directory)
    if not verified["ok"]:
        raise Refused("the frozen trial changed since it was frozen: " + json.dumps(
            {key: verified[key] for key in ("digest", "frozen_digest", "changed", "missing", "added")}))
    frozen = read_json(directory / "frozen.json")
    plan_sha = sha_file(directory / "plan.json")
    if frozen.get("plan_sha256") != plan_sha or (directory / "plan.sha256").read_text().strip() != plan_sha:
        raise Refused("plan.json does not match frozen.json's plan_sha256 or plan.sha256")
    if expected_digest is not None and expected_digest != frozen["digest"]:
        raise Refused(f"frozen digest {frozen['digest']} differs from the expected {expected_digest}")
    plan = read_json(directory / "plan.json")
    found = h["gate_evidence"](plan)
    if not allow_non_gate:
        try:
            h["admit_to_gate"](directory)  # the harness's own rule; raises unless the plan may count
        except h["HarnessError"] as error:
            raise Refused(str(error)) from None
    return {"directory": directory, "plan": plan, "plan_sha256": plan_sha, "frozen": frozen,
            "verified": verified, "gate": found}


# --- Primary rows --------------------------------------------------------------------------------


def accuracy(row):
    grade = row.get("answer_grade")
    return 0.0 if grade is None else float(grade["accuracy"])


def run_wall_ms(row, trial=None):
    total = (row.get("cost_total") or {}).get("wall_ms")
    if total is not None:
        return total
    if trial is None:
        return None
    path = Path(trial) / "runs" / row["assignment"]["id"] / "run.json"
    if not path.is_file():
        return None
    phases = read_json(path).get("phases") or {}
    values = [(phase.get("cost") or {}).get("wall_ms") for phase in phases.values()]
    values = [value for value in values if value is not None]
    return sum(values) if values else None


def build_families(rows, trial=None):
    """Group primary rows into per-family structures with paired cells and wall-time sums."""
    cells = defaultdict(dict)
    for row in rows:
        a = row["assignment"]
        if a["arm"] not in ARMS:
            raise AnalysisError(f"{a['id']}: unknown arm {a['arm']!r}")
        key = (a["family"], a["variant"], a["model"])
        if a["arm"] in cells[key]:
            raise AnalysisError(f"two {a['arm']} rows for family {key[0]} variant {key[1]} model {key[2]}")
        cells[key][a["arm"]] = row
    families = {}
    for (family, variant, model), arms in sorted(cells.items()):
        if set(arms) != set(ARMS):
            raise AnalysisError(f"family {family} variant {variant} model {model} lacks an arm: {sorted(arms)}")
        domains = {arms[arm]["assignment"]["domain"] for arm in ARMS}
        if len(domains) != 1:
            raise AnalysisError(f"family {family} has rows in more than one domain")
        entry = families.setdefault(family, {"family": family, "domain": domains.pop(), "cells": [],
                                             "twin": None, "wall": {arm: [0, 0] for arm in ARMS},
                                             "wall_missing": {arm: 0 for arm in ARMS}})
        if entry["domain"] != arms["inv"]["assignment"]["domain"]:
            raise AnalysisError(f"family {family} has rows in more than one domain")
        twin = arms["inv"]["assignment"].get("twin")
        if variant != "original" and twin:
            entry["twin"] = twin
        entry["cells"].append({"variant": variant, "model": model,
                               "d": accuracy(arms["inv"]) - accuracy(arms["notes"])})
        for arm in ARMS:
            wall = run_wall_ms(arms[arm], trial)
            if wall is None:
                entry["wall_missing"][arm] += 1
            else:
                entry["wall"][arm][0] += wall
                entry["wall"][arm][1] += 1
    for entry in families.values():
        entry["effect"] = mean([cell["d"] for cell in entry["cells"]])
        entry["by_model"] = {}
        for model in sorted({cell["model"] for cell in entry["cells"]}):
            entry["by_model"][model] = mean([cell["d"] for cell in entry["cells"] if cell["model"] == model])
        original = [cell["d"] for cell in entry["cells"] if cell["variant"] == "original"]
        twins = [cell["d"] for cell in entry["cells"] if cell["variant"] != "original"]
        entry["original_effect"] = mean(original) if original else None
        entry["twin_effect"] = mean(twins) if twins else None
    return families


def mean(values):
    return sum(values) / len(values)


def strata(families):
    """Families grouped by domain: domains sorted by name, families sorted by ID within each."""
    domains = sorted({entry["domain"] for entry in families.values()})
    return [(domain, [families[name] for name in sorted(families) if families[name]["domain"] == domain])
            for domain in domains]


def resample(sizes, seed=SEED, resamples=RESAMPLES):
    """The fixed bootstrap draw: for each replicate, n_d indices with replacement per stratum."""
    rng = random.Random(seed)
    for _ in range(resamples):
        yield [[rng.randrange(n) for _ in range(n)] for n in sizes]


def statistics(groups):
    """Every bootstrapped statistic on one (possibly resampled) list of (domain, [family entries])."""
    out = {}
    domain_means = []
    for domain, entries in groups:
        value = mean([entry["effect"] for entry in entries])
        out[f"domain:{domain}"] = value
        domain_means.append(value)
    out["accuracy_difference"] = mean(domain_means)
    models = sorted({model for _, entries in groups for entry in entries for model in entry["by_model"]})
    for model in models:
        per_domain = []
        for _, entries in groups:
            values = [entry["by_model"][model] for entry in entries if model in entry["by_model"]]
            if values:
                per_domain.append(mean(values))
        out[f"model:{model}"] = mean(per_domain) if per_domain else None
    everyone = [entry for _, entries in groups for entry in entries]
    for twin in sorted({entry["twin"] for entry in everyone if entry["twin"]}):
        subset = [entry for entry in everyone if entry["twin"] == twin]
        out[f"twin:{twin}:family"] = mean([entry["effect"] for entry in subset]) if subset else None
        values = [entry["twin_effect"] for entry in subset if entry["twin_effect"] is not None]
        out[f"twin:{twin}:twin_variant"] = mean(values) if values else None
    originals = [entry["original_effect"] for entry in everyone if entry["original_effect"] is not None]
    out["variant:original"] = mean(originals) if originals else None
    sums = {arm: [sum(entry["wall"][arm][0] for entry in everyone), sum(entry["wall"][arm][1] for entry in everyone)]
            for arm in ARMS}
    wall_mean = {arm: (sums[arm][0] / sums[arm][1] if sums[arm][1] else None) for arm in ARMS}
    out["wall_mean_inv"], out["wall_mean_notes"] = wall_mean["inv"], wall_mean["notes"]
    out["wall_ratio"] = (wall_mean["inv"] / wall_mean["notes"]
                         if wall_mean["inv"] is not None and wall_mean["notes"] else None)
    return out


def percentile(sorted_values, p):
    """Linear interpolation between order statistics (type 7): h = (B - 1) p."""
    h = (len(sorted_values) - 1) * p
    low = math.floor(h)
    high = min(low + 1, len(sorted_values) - 1)
    return sorted_values[low] + (h - low) * (sorted_values[high] - sorted_values[low])


def bootstrap(families, seed=SEED, resamples=RESAMPLES):
    """Point estimates and percentile intervals for every statistic, from the same draws."""
    groups = strata(families)
    point = statistics(groups)
    replicates = defaultdict(list)
    undefined = Counter()
    for draw in resample([len(entries) for _, entries in groups], seed, resamples):
        chosen = [(domain, [entries[i] for i in indices]) for (domain, entries), indices in zip(groups, draw)]
        for key, value in statistics(chosen).items():
            if value is None:
                undefined[key] += 1
            else:
                replicates[key].append(value)
    alpha = (1 - LEVEL) / 2
    intervals = {}
    for key in point:
        values = sorted(replicates.get(key, []))
        intervals[key] = {"low": percentile(values, alpha), "high": percentile(values, 1 - alpha),
                          "replicates": len(values), "undefined_replicates": undefined[key]} if values else None
    return point, intervals, groups


# --- Verdict -------------------------------------------------------------------------------------


def verdict(lower, ratio, reconcile, primary_count, gate):
    """The preregistered pass rule. Every failing condition is listed."""
    reasons = []
    if not gate["gate_evidence"]:
        reasons.append(f"{NOT_GATE}: {gate['reason']}")
    if lower is None or lower < MIN_GAIN - EPS:
        reasons.append(f"accuracy interval lower endpoint {fmt(lower)} is below +{MIN_GAIN:.2f}")
    if ratio is None or ratio > WALL_RATIO_MAX + EPS:
        reasons.append(f"CLI mean wall time is {fmt(ratio)} times the notes mean, above {WALL_RATIO_MAX}")
    if not reconcile.get("complete"):
        reasons.append("reconciliation is incomplete: " + json.dumps(
            {"not_run": len(reconcile.get("not_run") or []), "reused_session_ids": reconcile.get("reused_session_ids")}))
    if reconcile.get("attempted") != reconcile.get("planned"):
        reasons.append(f"attempted {reconcile.get('attempted')} of {reconcile.get('planned')} planned assignments")
    if gate["gate_evidence"] and primary_count != PRIMARY_ASSIGNMENTS:
        reasons.append(f"{primary_count} primary assignments, not the preregistered {PRIMARY_ASSIGNMENTS}")
    return {"verdict": "WITHHELD" if reasons else "PASS", "reasons": reasons,
            "rule": (f"PASS iff accuracy interval lower endpoint >= +{MIN_GAIN:.2f} AND the point ratio of CLI to "
                     f"notes mean wall time <= {WALL_RATIO_MAX} AND reconciliation complete (all planned "
                     f"assignments attempted) AND {PRIMARY_ASSIGNMENTS} primary assignments AND gate evidence; "
                     f"comparisons allow {EPS} for floating-point rounding"),
            "wall_rule_applies_to": "point ratio (the interval is reported, not tested)"}


def fmt(value):
    return "undefined" if value is None else f"{value:.4f}"


# --- Diagnostics ---------------------------------------------------------------------------------


def zero_bound(n):
    return {"method": "exact one-sided 95% binomial (Clopper-Pearson) upper bound, 1 - 0.05^(1/n)",
            "n_independent_families": n, "upper_bound": 1 - 0.05 ** (1 / n) if n else None,
            "rule_of_three": 3 / n if n else None}


def ratio(numerator, denominator):
    return {"numerator": numerator, "denominator": denominator,
            "rate": numerator / denominator if denominator else None}


def rubric_sizes(rows):
    sizes = {}
    for row in rows:
        grade = row.get("answer_grade")
        if grade is not None:
            a = row["assignment"]
            sizes[(a["family"], a["variant"])] = (len(grade["correct"]), len(grade["unwarranted"]))
    return sizes


def error_counts(rows, sizes):
    runs = len(rows)
    false_runs = missed_runs = false_items = missed_items = 0
    warranted_total = unwarranted_total = 0
    ungraded = unknown_size = 0
    for row in rows:
        grade = row.get("answer_grade")
        a = row["assignment"]
        size = sizes.get((a["family"], a["variant"]))
        if grade is None:
            ungraded += 1
            missed_runs += 1
            if size is None:
                unknown_size += 1
            else:
                missed_items += size[0]
                warranted_total += size[0]
                unwarranted_total += size[1]
            continue
        flagged = sum(bool(value) for value in grade["unwarranted"].values())
        false_runs += flagged > 0
        false_items += flagged
        missed_runs += grade["missed_warranted"] > 0
        missed_items += grade["missed_warranted"]
        warranted_total += len(grade["correct"])
        unwarranted_total += len(grade["unwarranted"])
    return {"runs": runs,
            "false_promotion_runs": ratio(false_runs, runs),
            "false_promotion_items": ratio(false_items, unwarranted_total),
            "missed_warranted_runs": ratio(missed_runs, runs),
            "missed_warranted_items": ratio(missed_items, warranted_total),
            "ungraded_runs_scored_zero": ungraded, "ungraded_runs_of_unknown_rubric_size": unknown_size}


def diagnostics(primary, families, groups, point, intervals, reconcile, cost_fields):
    n_families = len(families)
    sizes = rubric_sizes(primary)
    by_arm = {arm: [row for row in primary if row["assignment"]["arm"] == arm] for arm in ARMS}
    errors = {}
    for arm, rows in by_arm.items():
        completed = [row for row in rows if row["status"] == "completed"]
        interrupted = [row for row in rows if row["status"] != "completed"]
        overall = error_counts(rows, sizes)
        bounds = {name: zero_bound(n_families) for name in ("false_promotion_runs", "missed_warranted_runs")
                  if overall[name]["numerator"] == 0}
        errors[arm] = {"all": overall, "completed": error_counts(completed, sizes),
                       "interrupted": error_counts(interrupted, sizes), "zero_observed_bounds": bounds}
    domains = {}
    for domain, entries in groups:
        domains[domain] = {"families": len(entries), "paired_cells": sum(len(entry["cells"]) for entry in entries),
                           "estimate": point[f"domain:{domain}"], "interval": intervals[f"domain:{domain}"]}
    models = {}
    for key in point:
        if key.startswith("model:"):
            model = key[len("model:"):]
            members = [entry for entry in families.values() if model in entry["by_model"]]
            models[model] = {"families": len(members),
                             "paired_cells": sum(1 for entry in members for cell in entry["cells"]
                                                 if cell["model"] == model),
                             "estimate": point[key], "interval": intervals[key]}
    twins = {}
    for twin in sorted({entry["twin"] for entry in families.values() if entry["twin"]}):
        members = [entry for entry in families.values() if entry["twin"] == twin]
        twins[twin] = {"families": len(members), "by_domain": dict(Counter(entry["domain"] for entry in members)),
                       "family_effect": point[f"twin:{twin}:family"],
                       "family_effect_interval": intervals[f"twin:{twin}:family"],
                       "twin_variant_effect": point[f"twin:{twin}:twin_variant"],
                       "twin_variant_effect_interval": intervals[f"twin:{twin}:twin_variant"],
                       "weighting": "plain mean over the families of this twin type"}
    twins["original"] = {"families": n_families, "variant_effect": point["variant:original"],
                         "variant_effect_interval": intervals["variant:original"]}
    variants = defaultdict(lambda: {arm: [] for arm in ARMS})
    for row in primary:
        a = row["assignment"]
        variants[(a["family"], a["variant"])][a["arm"]].append(row)
    full = {}
    for arm in ARMS:
        hits = 0
        for observations in variants.values():
            rows = observations[arm]
            hits += bool(rows) and all(
                row.get("answer_grade") is not None and row["answer_grade"]["missed_warranted"] == 0
                and not any(row["answer_grade"]["unwarranted"].values()) for row in rows)
        models_per_variant = sorted({len(observations[arm]) for observations in variants.values()})
        full[arm] = {**ratio(hits, len(variants)), "model_observations_per_variant": models_per_variant}
    costs = {arm: cost_summary(rows, cost_fields) for arm, rows in by_arm.items()}
    statuses = {arm: dict(Counter(row["status"] for row in rows)) for arm, rows in by_arm.items()}
    deviations = reconcile.get("deviations") or []
    by_kind = defaultdict(list)
    for item in deviations:
        by_kind[item.get("kind", "unknown")].append(item)
    return {
        "errors": errors,
        "zero_error_bound_method": "exact one-sided 95% binomial (Clopper-Pearson) bound 1 - 0.05^(1/n), n = "
                                   "independent families; the rule of three 3/n is shown beside it",
        "per_domain": domains, "per_model": models, "twin_types": twins,
        "variants_meeting_all_warranted_without_false_promotion": full,
        "cost": costs, "statuses": statuses,
        "deviations": {"count": len(deviations), "by_kind": {kind: {"count": len(items), "items": items}
                                                             for kind, items in sorted(by_kind.items())}},
        "aborted_attempts": reconcile.get("aborted_attempts") or [],
    }


def cost_summary(rows, fields):
    out = {}
    for field in fields:
        values = [(row.get("cost_total") or {}).get(field) for row in rows]
        present = [value for value in values if value is not None]
        out[field] = {"sum": sum(present), "mean": sum(present) / len(present) if present else None,
                      "runs": len(present), "null": len(values) - len(present)}
    depth = defaultdict(lambda: {"calls": 0, "bytes": 0})
    for row in rows:
        for group, entry in ((row.get("cost_total") or {}).get("read_depth") or {}).items():
            depth[group]["calls"] += entry["calls"]
            depth[group]["bytes"] += entry["bytes"]
    out["read_depth"] = dict(sorted(depth.items()))
    out["note"] = ("input_tokens = uncached_input_tokens (newly evaluated) + cached_input_tokens_reported; "
                   "budget_input_tokens is the conversation delta the input budget counts (bn-1us6; absent in "
                   "earlier records, whose budget counted uncached_input_tokens); raw totals as recorded by the harness")
    return out


def secondary(rows):
    groups = {}
    for row in rows:
        a = row["assignment"]
        key = (a["task_type"], a["arm"], a.get("stage"), a.get("condition"))
        group = groups.setdefault(key, {"planned": 0, "statuses": Counter(), "answers_graded": 0, "accuracy": [],
                                        "false_promotion_runs": 0, "mechanics_graded": 0, "mechanics_passed": 0,
                                        "wall_ms": []})
        group["planned"] += 1
        group["statuses"][row["status"]] += 1
        if row.get("answer_grade") is not None:
            group["answers_graded"] += 1
            group["accuracy"].append(row["answer_grade"]["accuracy"])
            group["false_promotion_runs"] += any(row["answer_grade"]["unwarranted"].values())
        if row.get("mechanics_passed") is not None:
            group["mechanics_graded"] += 1
            group["mechanics_passed"] += bool(row["mechanics_passed"])
        wall = (row.get("cost_total") or {}).get("wall_ms")
        if wall is not None:
            group["wall_ms"].append(wall)
    out = []
    for (task_type, arm, stage, condition), group in sorted(groups.items(), key=lambda item: [str(v) for v in item[0]]):
        out.append({"task_type": task_type, "arm": arm, "stage": stage, "condition": condition,
                    "planned": group["planned"], "statuses": dict(group["statuses"]),
                    "answers_graded": group["answers_graded"],
                    "mean_accuracy": mean(group["accuracy"]) if group["accuracy"] else None,
                    "false_promotion_runs": ratio(group["false_promotion_runs"], group["answers_graded"]),
                    "mechanics_passed": ratio(group["mechanics_passed"], group["mechanics_graded"]),
                    "mean_wall_ms": mean(group["wall_ms"]) if group["wall_ms"] else None,
                    "wall_ms_runs": len(group["wall_ms"])})
    return {"note": "Descriptive only; secondary outcomes never feed the verdict.", "rows": out}


# --- Analysis ------------------------------------------------------------------------------------


COST_OUTCOMES = ("output_tokens", "total_tokens", "wall_ms")


def percentile(values, p):
    """Linear interpolation between order statistics (type 7), or None."""
    values = sorted(values)
    if not values:
        return None
    position = (len(values) - 1) * p
    low = int(position)
    high = min(low + 1, len(values) - 1)
    return values[low] + (values[high] - values[low]) * (position - low)


def run_cost(row):
    """A run's cost outcomes from its cost total: output tokens, total tokens (input as recorded, new plus
    cached, and output) and wall time (investigator plus successor). None where a counter is missing."""
    total = row.get("cost_total") or {}
    output, given = total.get("output_tokens"), total.get("input_tokens")
    return {"output_tokens": output, "total_tokens": None if output is None or given is None else output + given,
            "wall_ms": total.get("wall_ms")}


def cost_outcome(rows):
    """Cost as its own outcome (bn-1il0), descriptive and never in the verdict: per arm, overall and per
    model, the mean, p50 and p90 of each COST_OUTCOMES field over runs, the inv/notes ratio of means and
    of medians, and the runs that ended budget_exhausted. Under budget ceilings a run is no longer cut
    short for its cost, so cost differences show here instead of in accuracy."""
    def arm_entry(members):
        costs = [run_cost(row) for row in members]
        entry = {"runs": len(members), "budget_exhausted": sum(row.get("status") == "budget_exhausted" for row in members)}
        for field in COST_OUTCOMES:
            values = [cost[field] for cost in costs if cost[field] is not None]
            entry[field] = {"mean": mean(values) if values else None, "p50": percentile(values, 0.5),
                            "p90": percentile(values, 0.9), "runs": len(values)}
        return entry

    def group(members):
        arms = {arm: arm_entry([row for row in members if row["assignment"]["arm"] == arm]) for arm in ARMS}
        ratios = {}
        for field in COST_OUTCOMES:
            inv, notes = arms["inv"][field], arms["notes"][field]
            ratios[field] = {key: (inv[key] / notes[key] if inv[key] is not None and notes[key] else None)
                             for key in ("mean", "p50")}
        return {**arms, "ratio_inv_to_notes": ratios}
    models = sorted({row["assignment"]["model"] for row in rows})
    return {"definition": "per run: output_tokens; total_tokens = input_tokens (new + cached) + output_tokens; "
                          "wall_ms = phase wall time; ratios are inv / notes of the means and of the medians",
            "all": group(rows), "per_model": {model: group([row for row in rows if row["assignment"]["model"] == model])
                                              for model in models}}


def analyze_rows(graded, reconcile, gate, trial=None, seed=SEED, resamples=RESAMPLES, cost_fields=None):
    """The preregistered analysis on graded rows. Pure apart from reading run.json for a wall-time
    fallback when `trial` is given."""
    primary = [row for row in graded if row["assignment"].get("primary")]
    if not primary:
        raise AnalysisError("no primary assignments")
    families = build_families(primary, trial)
    point, intervals, groups = bootstrap(families, seed, resamples)
    lower = (intervals["accuracy_difference"] or {}).get("low")
    decided = verdict(lower, point["wall_ratio"], reconcile, len(primary), gate)
    wall_missing = {arm: sum(entry["wall_missing"][arm] for entry in families.values()) for arm in ARMS}
    wall_runs = {arm: sum(entry["wall"][arm][1] for entry in families.values()) for arm in ARMS}
    fields = cost_fields if cost_fields is not None else harness()["SUMMED"]
    return {
        "primary": {
            "assignments": len(primary), "families": len(families),
            "families_by_domain": {domain: len(entries) for domain, entries in groups},
            "paired_cells": sum(len(entry["cells"]) for entry in families.values()),
            "rows_without_grade_scored_zero": sum(row.get("answer_grade") is None for row in primary),
            "accuracy_difference": point["accuracy_difference"],
            "interval": intervals["accuracy_difference"],
            "mean_accuracy": {arm: mean([accuracy(row) for row in primary if row["assignment"]["arm"] == arm])
                              for arm in ARMS},
            "outcome": "answer_grade.accuracy: proportion of warranted rubric items present; null grade = 0",
            "estimator": "d = inv - notes per (family, variant, model); mean over a family's cells; mean over "
                         "families within a domain; mean over domains",
        },
        "wall_time": {
            "definition": "sum of phase wall_ms (investigator + successor); setup_and_harness_ms excluded",
            "mean_ms": {"inv": point["wall_mean_inv"], "notes": point["wall_mean_notes"]},
            "runs_with_wall_time": wall_runs, "runs_without_wall_time": wall_missing,
            "ratio_inv_to_notes": point["wall_ratio"], "ratio_interval": intervals["wall_ratio"],
            "threshold": WALL_RATIO_MAX, "rule_applies_to": "point ratio",
        },
        "verdict": decided,
        "cost": cost_outcome(primary),
        "diagnostics": diagnostics(primary, families, groups, point, intervals, reconcile, fields),
        "secondary": secondary([row for row in graded if not row["assignment"].get("primary")]),
    }


def analyze(directory, allow_non_gate=False, expected_digest=None):
    admitted = admit(directory, allow_non_gate, expected_digest)
    trial = admitted["directory"]
    graded = read_json(trial / "grades/graded-runs.json")
    reconcile = read_json(trial / "grades/reconcile.json")
    planned = {assignment["id"] for assignment in admitted["plan"]["assignments"]}
    if {row["assignment"]["id"] for row in graded} != planned or len(graded) != len(planned):
        raise AnalysisError("graded-runs.json does not hold exactly one row per planned assignment")
    result = analyze_rows(graded, reconcile, admitted["gate"], trial)
    gate = admitted["gate"]
    return {
        "schema_version": SCHEMA,
        "label": None if gate["gate_evidence"] else NOT_GATE,
        "gate_evidence": gate["gate_evidence"], "gate_evidence_reason": gate["reason"],
        "trial": str(trial), "split": admitted["plan"].get("split"),
        "exploratory": bool(admitted["plan"].get("exploratory")),
        "frozen_digest": admitted["frozen"]["digest"], "frozen_files": admitted["frozen"]["files"],
        "frozen_verified": admitted["verified"]["ok"], "plan_sha256": admitted["plan_sha256"],
        "analysis_script_sha256": sha_file(__file__), "harness_sha256": sha_file(HARNESS_PATH),
        "seed": SEED, "resamples": RESAMPLES, "interval_level": LEVEL,
        "resampling": ("random.Random(seed); per replicate, per domain in sorted order, n_d draws of "
                       "randrange(n_d) over the domain's families sorted by ID; percentile interval by linear "
                       "interpolation (type 7)"),
        "reconcile": {key: reconcile.get(key) for key in ("planned", "attempted", "complete", "statuses",
                                                         "not_run", "reused_session_ids", "aborted_attempts")},
        **result,
    }


# --- Markdown ------------------------------------------------------------------------------------


def pct(value):
    return "n/a" if value is None else f"{100 * value:+.1f} pp"


def interval_text(interval, scale=pct):
    return "n/a" if not interval else f"[{scale(interval['low'])}, {scale(interval['high'])}]"


def rate_text(entry):
    rate = "n/a" if entry["rate"] is None else f"{entry['rate']:.3f}"
    return f"{entry['numerator']}/{entry['denominator']} ({rate})"


def markdown(report):
    plain = lambda value: "n/a" if value is None else f"{value:.3f}"  # noqa: E731
    lines = ["# Release-trial analysis", ""]
    if report["label"]:
        lines += [f"**{report['label']}**: {report['gate_evidence_reason']}", ""]
    v = report["verdict"]
    lines += [f"**Verdict: {v['verdict']}**", ""]
    lines += [f"- {reason}" for reason in v["reasons"]] + ([""] if v["reasons"] else [])
    p, w = report["primary"], report["wall_time"]
    lines += [
        f"Trial `{report['trial']}`, frozen digest `{report['frozen_digest']}`, plan `{report['plan_sha256']}`, "
        f"analysis script `{report['analysis_script_sha256']}`, seed {report['seed']}, {report['resamples']} resamples.",
        "",
        "| Quantity | Estimate | 95% interval | Threshold |", "|---|---|---|---|",
        f"| Accuracy difference (CLI - notes), {p['families']} families | {pct(p['accuracy_difference'])} | "
        f"{interval_text(p['interval'])} | lower >= +10.0 pp |",
        f"| Wall-time ratio (CLI / notes mean) | {plain(w['ratio_inv_to_notes'])} | "
        f"{interval_text(w['ratio_interval'], plain)} | point <= {w['threshold']} |",
        "",
        f"Mean wall time: CLI {plain(w['mean_ms']['inv'])} ms, notes {plain(w['mean_ms']['notes'])} ms. "
        f"Primary assignments {p['assignments']}; reconcile complete: {report['reconcile']['complete']}.",
        "", "## Diagnostics", "",
        "| Arm | False-promotion runs | Missed-warranted runs | Missed items | All warranted, no false promotion (variants) |",
        "|---|---|---|---|---|",
    ]
    d = report["diagnostics"]
    for arm in ARMS:
        e = d["errors"][arm]["all"]
        lines.append(f"| {arm} | {rate_text(e['false_promotion_runs'])} | {rate_text(e['missed_warranted_runs'])} | "
                     f"{rate_text(e['missed_warranted_items'])} | "
                     f"{rate_text(d['variants_meeting_all_warranted_without_false_promotion'][arm])} |")
    for arm in ARMS:
        for name, bound in d["errors"][arm]["zero_observed_bounds"].items():
            lines.append(f"\n{arm} {name}: 0 observed; 95% upper bound {plain(bound['upper_bound'])} "
                         f"(exact binomial, n = {bound['n_independent_families']} families; rule of three "
                         f"{plain(bound['rule_of_three'])}).")
    lines += ["", "| Subgroup | Families | Estimate | 95% interval |", "|---|---|---|---|"]
    for domain, entry in d["per_domain"].items():
        lines.append(f"| domain {domain} | {entry['families']} | {pct(entry['estimate'])} | {interval_text(entry['interval'])} |")
    for model, entry in d["per_model"].items():
        lines.append(f"| model {model} | {entry['families']} | {pct(entry['estimate'])} | {interval_text(entry['interval'])} |")
    for twin, entry in d["twin_types"].items():
        if twin == "original":
            lines.append(f"| original variant | {entry['families']} | {pct(entry['variant_effect'])} | "
                         f"{interval_text(entry['variant_effect_interval'])} |")
        else:
            lines.append(f"| {twin} twin variant | {entry['families']} | {pct(entry['twin_variant_effect'])} | "
                         f"{interval_text(entry['twin_variant_effect_interval'])} |")
    cost = report.get("cost")
    if cost:
        lines += ["", "## Cost (descriptive, not in the verdict)", "",
                  "| Group | Arm | Runs | Output tokens p50/p90 | Total tokens p50/p90 | Wall s p50/p90 | Exhausted |",
                  "|---|---|---|---|---|---|---|"]
        number = lambda value: "n/a" if value is None else f"{value:,.0f}"  # noqa: E731
        for name, entry in [("all", cost["all"])] + list(cost["per_model"].items()):
            for arm in ARMS:
                e = entry[arm]
                wall = "/".join(number(None if e["wall_ms"][key] is None else e["wall_ms"][key] / 1000)
                                for key in ("p50", "p90"))
                lines.append(f"| {name} | {arm} | {e['runs']} | {number(e['output_tokens']['p50'])}/"
                             f"{number(e['output_tokens']['p90'])} | {number(e['total_tokens']['p50'])}/"
                             f"{number(e['total_tokens']['p90'])} | {wall} | {e['budget_exhausted']} |")
            r = entry["ratio_inv_to_notes"]
            lines.append(f"| {name} | inv/notes (mean) | | {plain(r['output_tokens']['mean'])} | "
                         f"{plain(r['total_tokens']['mean'])} | {plain(r['wall_ms']['mean'])} | |")
    lines += ["", "Statuses: " + "; ".join(f"{arm} {d['statuses'][arm]}" for arm in ARMS),
              f"Deviations: {d['deviations']['count']} "
              + json.dumps({kind: entry["count"] for kind, entry in d["deviations"]["by_kind"].items()}),
              "", "Secondary outcomes (descriptive only, never in the verdict) and per-arm cost counters are in the "
              "JSON report.", ""]
    return "\n".join(lines)


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("trial", type=Path)
    parser.add_argument("--output", type=Path, help="write the JSON report here instead of stdout")
    parser.add_argument("--markdown", type=Path, help="also write a short Markdown rendering")
    parser.add_argument("--expected-digest", help="also require this frozen digest")
    parser.add_argument("--allow-non-gate", action="store_true",
                        help="report a development or exploratory trial, labelled NOT GATE EVIDENCE")
    args = parser.parse_args()
    try:
        report = analyze(args.trial, args.allow_non_gate, args.expected_digest)
    except (Refused, AnalysisError) as error:
        print(f"analyze-release-trial: refused: {error}", file=sys.stderr)
        sys.exit(2)
    text = json.dumps(report, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.write_text(text, encoding="utf-8")
    else:
        sys.stdout.write(text)
    if args.markdown:
        args.markdown.write_text(markdown(report), encoding="utf-8")


if __name__ == "__main__":
    main()
