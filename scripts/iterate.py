#!/usr/bin/env python3
"""Development loop for the CLI on a spent development set (bn-32dc): build, plan, run, grade, compare.

    iterate.py run [--workspace PATH | --bin BIN] [--families N | --family-ids IDS] [--models M,M]
                   [--arms inv,notes] [--variants original,twin] [--tasks lookup,task-5,...]
                   [--lanes N] [--adapter PATH] [--adapter-args ARGS] [--baseline NAME] [--save-baseline NAME]
    iterate.py resume NAME [--baseline NAME] [--save-baseline NAME]
    iterate.py report NAME [--baseline NAME] [--save-baseline NAME]
    iterate.py baselines
    iterate.py login-check HOST MINUTES -- ADAPTER-ARGV...

`run` builds the `investigation` binary from a workspace (cargo, release mode) or takes `--bin`, and
records its commit and dirty state. It plans a development trial with scripts/release-trial.py
(`plan --split development --dev-set ... --subset-*`), deals whole paired blocks to `--lanes`
parallel `release-trial.py run --only ...` processes, grades with `release-trial.py grade`, and
reports. It never plans the sealed split, and it refuses any path under
~/.local/share/investigation-evaluator/trial-* or opened-*.

Subset. `--families N` picks N families stratified by domain with a fixed seed (`--subset-seed`):
the domains are visited in a seeded order, one family at a time, so quotas differ by at most one;
within each domain the families are shuffled once and the first ones taken. The same seed gives
nested subsets (the 8 families of N=8 are among the 16 of N=16). The reserve is left out unless
`--include-reserve`. Lookups and tasks 5-10 are off unless named in `--tasks`.

Lanes. Each lane runs blocks of one host only, so its `--before-each` login check (`login-check`, a
port of the trial's lane-check.py) is judged on that host alone. A lane that stops on a login
(release-trial.py exit 3) waits `--login-wait` seconds and resumes by itself; a Claude lane also
makes one tiny ordinary Claude Code call while it waits, so Claude Code refreshes the login the
normal way (`--no-login-nudge` turns that off). The adapter handles every credential; this script
never reads one.

Report. Accuracy, false promotions and missed items, statuses, output tokens against each phase's
cap (p50/p90 and runs at or above 80%), CLI calls, CLI errors, help/schema bytes, wall time per arm
and shell-unavailable claims, per model and arm. The paired inv-notes difference and its family
bootstrap interval come from scripts/analyze-release-trial.py (`analyze_rows`, the gate's estimator,
read as NOT GATE EVIDENCE); the per-run diagnostics come from scripts/investigate-release-trial.py.
A comparison with a baseline uses only the cells both runs have, and gives the change of each
metric; its intervals for the change apply the same estimator to cells whose two "arms" are the
current and the baseline value. Markdown goes to stdout; JSON is written next to the trial.

Layout under --root (default ~/.cache/investigation-iterate, or $INVESTIGATION_ITERATE_ROOT):
  trials/NAME/trial/          the release-trial directory (frozen by grade)
  trials/NAME/iterate.json    what was built and planned, the lanes, and phase times
  trials/NAME/lanes/*.log     each lane's harness output
  trials/NAME/report.json     the summary (and comparison); report.md is the same in Markdown
  trials/NAME/analysis.json   analyze-release-trial.py --allow-non-gate on the trial (paired runs)
  trials/NAME/diagnostics.json  investigate-release-trial.py on the trial
  baselines/NAME.json         a saved summary with its per-run rows, for later comparison

A result on a spent set is never gate evidence and supports no release claim.
"""

import argparse
from collections import Counter, defaultdict
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import random
import runpy
import shlex
import subprocess
import sys
import tempfile
import threading
import time


ROOT = Path(__file__).resolve().parents[1]
HARNESS_PATH = ROOT / "scripts/release-trial.py"
ANALYZE_PATH = ROOT / "scripts/analyze-release-trial.py"
INVESTIGATE_PATH = ROOT / "scripts/investigate-release-trial.py"
EVALUATOR = Path.home() / ".local/share/investigation-evaluator"
FORBIDDEN_PREFIXES = ("trial-", "opened-")
DEFAULT_ROOT = Path.home() / ".cache/investigation-iterate"
DEFAULT_ADAPTER = EVALUATOR / "adapter/adapter.py"
# The host arguments of the installed adapter (training/release-trial/hosted-adapter.md), relative to
# the adapter's directory.
DEFAULT_ADAPTER_ARGS = ("--claude {dir}/hosts/claude-2.1.332 --codex {dir}/hosts/codex-0.172.0/bin/codex "
                        "--codex-manifest {dir}/hosts/codex-0.172.0.json")
DEFAULT_HOSTS = {"haiku": "claude", "gpt-6-luna": "codex"}
DEFAULT_DEV_SET = "spent-038d6b1f"
SUBSET_SEED = 20261128
TASK_CHOICES = ("lookup", "task-5", "task-6", "task-7", "task-8", "task-9", "task-10")
ARMS = ("inv", "notes")
PHASES = ("investigator", "successor")
NEAR_CAP = 0.8
NUDGE = ["claude", "-p", "ok", "--model", "haiku", "--no-session-persistence", "--tools", ""]
NOT_GATE = "NOT GATE EVIDENCE: a development set; supports no release claim"
REPORT_SCHEMA = "inv.iterate-report.v1"
BASELINE_SCHEMA = "inv.iterate-baseline.v1"

_MODULES = {}


class IterateError(Exception):
    pass


def module(path):
    """A sibling script loaded the way the other scripts load their helpers, once."""
    if path not in _MODULES:
        _MODULES[path] = runpy.run_path(str(path))
    return _MODULES[path]


def now():
    return datetime.now(timezone.utc).isoformat()


def read_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def write_json(path, value):
    """Write through a temporary file and a rename, so a reader never sees half a file."""
    path = Path(path)
    temporary = path.with_name(path.name + ".tmp")
    temporary.write_text(json.dumps(value, indent=2, sort_keys=True, ensure_ascii=False) + "\n", encoding="utf-8")
    os.replace(temporary, path)


def split_list(text):
    return [item.strip() for item in (text or "").split(",") if item.strip()]


# --- Refusals ------------------------------------------------------------------------------------


def refuse_sealed_path(path, evaluator=EVALUATOR):
    """Refuse a path under the evaluator's sealed trial or opened bundle directories."""
    if path is None:
        return
    resolved = Path(path).expanduser().resolve()
    base = Path(evaluator).expanduser().resolve()
    if resolved == base or not resolved.is_relative_to(base):
        return
    first = resolved.relative_to(base).parts[0]
    if first.startswith(FORBIDDEN_PREFIXES):
        raise IterateError(f"refused: {path} is under {base / first}, a sealed trial or opened bundle; "
                           "iterate works on development sets only")


# --- Subset selection ----------------------------------------------------------------------------


def family_pool(dev_set, include_reserve):
    """{family ID: domain} for the planned families of a development set, and its reserve list."""
    h = module(HARNESS_PATH)
    cases = h["CaseSet"]("development", dev_set=dev_set, include_reserve=include_reserve)
    pool = {entry["id"]: cases.families[entry["id"]]["domain"] for entry in cases.manifest["families"]}
    return pool, list(cases.reserve)


def resolve_family_ids(ids, pool, reserve, prefix):
    """Full family IDs for --family-ids; a short form `debugging-07` gets the set's prefix."""
    found = []
    for item in ids:
        name = item if item in pool or item in reserve else f"{prefix}-{item}"
        if name in pool:
            found.append(name)
        elif name in reserve:
            raise IterateError(f"{item} is in the reserve; add --include-reserve to plan it")
        else:
            raise IterateError(f"{item} is not a family of {prefix}")
    return sorted(set(found))


def select_families(pool, count, seed=SUBSET_SEED):
    """`count` families stratified by domain. The domains are visited in a seeded order, one family
    at a time, skipping a full domain, so quotas differ by at most one where families allow; each
    domain's sorted families are shuffled once and the first `quota` taken. The random draws do not
    depend on `count`, so a smaller subset is contained in a larger one with the same seed."""
    if count < 1 or count > len(pool):
        raise IterateError(f"--families must be between 1 and {len(pool)}")
    rng = random.Random(seed)
    domains = sorted(set(pool.values()))
    order = list(domains)
    rng.shuffle(order)
    shuffled = {}
    for domain in domains:
        members = sorted(family for family, found in pool.items() if found == domain)
        rng.shuffle(members)
        shuffled[domain] = members
    quota = Counter()
    index = 0
    while sum(quota.values()) < count:
        domain = order[index % len(order)]
        if quota[domain] < len(shuffled[domain]):
            quota[domain] += 1
        index += 1
    return sorted(family for domain in domains for family in shuffled[domain][:quota[domain]])


# --- Building the binary -------------------------------------------------------------------------


def git(workspace, *arguments):
    done = subprocess.run(["git", "-C", str(workspace), *arguments], capture_output=True, text=True, check=False)
    return done.stdout if done.returncode == 0 else None


def workspace_state(workspace):
    """The workspace's commit and dirty state: changed paths and a digest of `git diff HEAD`."""
    head = (git(workspace, "rev-parse", "HEAD") or "").strip() or None
    status = git(workspace, "status", "--porcelain", "--untracked-files=normal")
    changed = [line for line in (status or "").splitlines() if line.strip()]
    diff = subprocess.run(["git", "-C", str(workspace), "diff", "HEAD", "--binary"], capture_output=True,
                          check=False).stdout if head else b""
    return {"workspace": str(Path(workspace).resolve()), "commit": head, "dirty": bool(changed),
            "changed": changed, "diff_sha256": hashlib.sha256(diff).hexdigest() if changed else None}


def build_binary(workspace, log=sys.stderr):
    """`cargo build --release --locked -p investigation-cli` in the workspace; the executable's path."""
    command = ["cargo", "build", "--release", "--locked", "-p", "investigation-cli",
               "--message-format=json-render-diagnostics"]
    print(f"iterate: building {workspace} ({shlex.join(command)})", file=log, flush=True)
    done = subprocess.run(command, cwd=workspace, stdout=subprocess.PIPE, stderr=log, text=True, check=False)
    if done.returncode != 0:
        raise IterateError(f"cargo build failed with exit {done.returncode}")
    executable = None
    for line in done.stdout.splitlines():
        try:
            message = json.loads(line)
        except ValueError:
            continue
        if message.get("reason") == "compiler-artifact" and message.get("executable") \
                and message.get("target", {}).get("name") == "investigation":
            executable = message["executable"]
    if executable is None:
        raise IterateError("cargo built no `investigation` executable")
    return Path(executable)


# --- Lanes ---------------------------------------------------------------------------------------


def blocks_of(assignments):
    """[(block ID, model, [assignment IDs in plan order])] in plan order."""
    blocks = {}
    for assignment in sorted(assignments, key=lambda item: item["sequence"]):
        entry = blocks.setdefault(assignment["block"], (assignment["model"], []))
        if entry[0] != assignment["model"]:
            raise IterateError(f"block {assignment['block']} spans two models")
        entry[1].append(assignment["id"])
    return [(block, model, ids) for block, (model, ids) in blocks.items()]


def deal(assignments, lanes, host_of):
    """Deal whole blocks to lanes. A lane holds one host's blocks, so its login check is judged on
    that host. Every host gets at least one lane; the others go to the host with the most blocks per
    lane. Within a host, blocks are dealt round-robin in plan order."""
    blocks = blocks_of(assignments)
    by_host = {}
    for block, model, ids in blocks:
        by_host.setdefault(host_of(model), []).append((block, ids))
    hosts = sorted(by_host)
    if not hosts:
        raise IterateError("the plan has no assignments")
    lanes = max(int(lanes), len(hosts))
    count = {host: 1 for host in hosts}
    for _ in range(lanes - len(hosts)):
        host = max(hosts, key=lambda name: (len(by_host[name]) / count[name], name))
        count[host] += 1
    result = []
    for host in hosts:
        members = [{"name": f"lane{len(result) + index + 1}-{host}", "host": host, "blocks": [], "assignments": []}
                   for index in range(count[host])]
        for index, (block, ids) in enumerate(by_host[host]):
            lane = members[index % len(members)]
            lane["blocks"].append(block)
            lane["assignments"].extend(ids)
        result.extend(lane for lane in members if lane["blocks"])
    return result


def run_lane(lane, trial, before_each, log_path, wait=60, max_wait=4 * 3600, nudge=True, python=sys.executable):
    """One lane: `release-trial.py run --only ...` until it ends other than by a login stop (exit
    3). After a stop it waits and runs again; the harness skips assignments that have a record.
    Returns the last exit code and the number of login stops."""
    command = [python, "-B", str(HARNESS_PATH), "run", str(trial)]
    for assignment in lane["assignments"]:
        command += ["--only", assignment]
    if before_each:
        command += ["--before-each", shlex.join(before_each)]
    stops, waited = 0, 0
    with open(log_path, "a", encoding="utf-8") as log:
        while True:
            log.write(f"# {now()} {lane['name']}: start ({len(lane['assignments'])} assignments)\n")
            log.flush()
            code = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=False).returncode
            if code != 3 or not before_each:
                log.write(f"# {now()} {lane['name']}: exit {code}\n")
                return {"exit": code, "login_stops": stops, "waited_seconds": waited}
            stops += 1
            if waited >= max_wait:
                log.write(f"# {now()} {lane['name']}: login still low after {waited} s; giving up\n")
                return {"exit": code, "login_stops": stops, "waited_seconds": waited}
            log.write(f"# {now()} {lane['name']}: login low, waiting {wait} s\n")
            log.flush()
            if nudge and lane["host"] == "claude":
                try:
                    subprocess.run(NUDGE, cwd=tempfile.gettempdir(), stdout=subprocess.DEVNULL,
                                   stderr=subprocess.DEVNULL, timeout=120, check=False)
                except (OSError, subprocess.TimeoutExpired):
                    pass
            time.sleep(wait)
            waited += wait


def run_lanes(trial, lanes, before_each_for, log_dir, wait, max_wait, nudge, quiet=False, poll=15):
    """Run every lane in parallel; report progress on stderr. Returns {lane name: result}."""
    log_dir.mkdir(exist_ok=True)
    results = {}
    total = sum(len(lane["assignments"]) for lane in lanes)

    def one(lane):
        results[lane["name"]] = run_lane(lane, trial, before_each_for(lane["host"]), log_dir / f"{lane['name']}.log",
                                         wait, max_wait, nudge)

    threads = [threading.Thread(target=one, args=(lane,), daemon=True) for lane in lanes]
    for thread in threads:
        thread.start()
    seen = -1
    while True:
        alive = [thread for thread in threads if thread.is_alive()]
        done = len(list((Path(trial) / "runs").glob("*/run.json")))
        if done != seen and not quiet:
            print(f"iterate: {done}/{total} runs recorded ({now()[11:19]} UTC)", file=sys.stderr, flush=True)
            seen = done
        if not alive:
            return results
        alive[0].join(timeout=poll)


def login_check(host, minutes, adapter_argv):
    """The lane check: the adapter's --check-login, judged on one host. Exit 0 when that host has at
    least `minutes` left, 3 when it has less, 2 when the check itself failed."""
    done = subprocess.run([*adapter_argv, "--check-login", str(minutes)], capture_output=True, text=True,
                          check=False)
    try:
        left = json.loads(done.stdout)["minutes_left"][host]
    except (ValueError, KeyError, TypeError):
        print(f"iterate login-check: login check failed (exit {done.returncode})", file=sys.stderr)
        return 2
    print(json.dumps({"host": host, "minutes_left": left, "required": minutes}))
    return 0 if left is not None and left >= minutes else 3


# --- Per-run rows --------------------------------------------------------------------------------


ROW_ASSIGNMENT = ("id", "block", "task_type", "family", "variant", "twin", "domain", "model", "arm", "primary",
                  "stage", "condition")
ROW_COST = ("wall_ms", "output_tokens", "uncached_input_tokens", "budget_input_tokens", "input_tokens", "shell_calls",
            "cli_calls", "discovery_bytes", "model_turns")
IO_FAILURE = '"IO_FAILURE"'


def harness_facts(trial, assignment, budgets, role_budgets):
    """What the harness did in one run, from its record and transcripts (bn-1us6): nudges after a
    text-only turn, an infrastructure rerun or failure, which budget an exhausted phase reached
    (input, output, tools or time), and CLI IO_FAILURE errors. Reads trials from before bn-1us6 too:
    there the input counter is uncached_input_tokens, and nudges and reruns are 0."""
    investigate = module(INVESTIGATE_PATH)
    run_dir = Path(trial) / "runs" / assignment["id"]
    record = read_json(run_dir / "run.json") if (run_dir / "run.json").is_file() else {}
    facts = {"nudges": 0, "rerun": bool(record.get("rerun")), "infrastructure_failure": record.get("status") == "crashed",
             "exhausted": [], "io_errors": 0, "io_error_runs": 0, "limits": []}
    for phase in (record.get("phases") or {}).values():
        facts["nudges"] += phase.get("nudges") or 0
        events = investigate["read_jsonl"](run_dir / phase.get("transcript", "missing.jsonl"))
        errors = sum(IO_FAILURE in (event.get("output") or "") for event in events if event.get("event") == "shell")
        facts["io_errors"] += errors
        if phase.get("status") == "timed_out":
            facts["limits"].append("time")
        elif phase.get("status") == "crashed":
            reason = phase.get("crash_reason") or ("host_stall" if any(
                "host_stall" in str(event.get("message")) for event in events if event.get("event") == "backend_error")
                else "backend_error")
            facts["limits"].append(reason)
        if phase.get("status") != "budget_exhausted":
            continue
        finished = next((event for event in events if event.get("event") == "finished"), {})
        counters = dict(finished.get("counters") or {}, wall_ms=finished.get("elapsed_ms"))
        budget = budgets.get(role_budgets.get(phase.get("role"), phase.get("role"))) or {}
        reached = investigate["limit_reached"](counters, budget)
        names = {"uncached_input_tokens": "input", "output_tokens": "output", "shell_calls": "tools", "wall_ms": "time"}
        last = next((event for event in reversed(events) if event.get("event") == "model"), {})
        if not reached and (last.get("response") or {}).get("done_reason") == "length":
            reached = ["output_tokens"]
        facts["exhausted"].append("+".join(names[name] for name in reached) or "other")
        facts["limits"].append(facts["exhausted"][-1])
    facts["io_error_runs"] = int(facts["io_errors"] > 0)
    return facts


def run_rows(trial):
    """One row per planned assignment: grade, status, cost and, for primary runs, the diagnostics
    that investigate-release-trial.py extracts from the transcripts and call logs."""
    trial = Path(trial)
    plan = read_json(trial / "plan.json")
    graded = read_json(trial / "grades/graded-runs.json")
    features, budgets = module(INVESTIGATE_PATH)["load"](trial)
    by_id = {feature["id"]: feature for feature in features}
    caps = {phase: (budgets.get(phase) or {}).get("output_tokens") for phase in PHASES}
    rows = []
    for row in graded:
        assignment = row["assignment"]
        found = {"assignment": {key: assignment.get(key) for key in ROW_ASSIGNMENT}, "status": row["status"],
                 "harness": harness_facts(trial, assignment, plan.get("budgets") or {}, plan.get("role_budgets") or {}),
                 "answer_grade": row.get("answer_grade"), "mechanics_passed": row.get("mechanics_passed"),
                 "cost_total": {key: (row.get("cost_total") or {}).get(key) for key in ROW_COST}
                 if row.get("cost_total") else None}
        feature = by_id.get(assignment["id"])
        if feature is not None:
            phases = feature["phases"]
            found["diagnostics"] = {
                "output_fraction": {phase: (phases[phase]["cost"]["output_tokens"] / caps[phase]
                                            if caps.get(phase) and phases[phase]["cost"]["output_tokens"] is not None
                                            else None) for phase in PHASES},
                "cli_calls": sum(phases[phase]["cli_calls"] for phase in PHASES),
                "cli_errors": sum(sum(phases[phase]["error_codes"].values()) for phase in PHASES),
                "help_calls": sum(phases[phase]["help_calls"] for phase in PHASES),
                "help_bytes": sum(phases[phase]["help_bytes"] for phase in PHASES),
                "says_shell_unavailable": any(phases[phase]["says_shell_unavailable"] for phase in PHASES),
                "limit": sorted({limit for phase in PHASES for limit in phases[phase]["limit"]}),
            }
        rows.append(found)
    return rows, {"budgets": budgets, "models": plan["models"]}


def row_key(row):
    a = row["assignment"]
    return (a["task_type"], a["family"], a["variant"], a["model"], a["arm"], a.get("stage"), a.get("condition"))


def cell_key(row):
    a = row["assignment"]
    return (a["family"], a["variant"], a["model"])


# --- Summary -------------------------------------------------------------------------------------


def quantile(values, p):
    return module(INVESTIGATE_PATH)["quantile"](values, p)


def mean(values):
    values = [value for value in values if value is not None]
    return sum(values) / len(values) if values else None


def group_summary(rows, sizes):
    """The descriptive metrics of one group of runs."""
    a = module(ANALYZE_PATH)
    errors = a["error_counts"](rows, sizes)
    diagnostics = [row["diagnostics"] for row in rows if row.get("diagnostics")]
    out = {
        "runs": len(rows),
        "mean_accuracy": mean([a["accuracy"](row) for row in rows]) if rows else None,
        "false_promotion_runs": errors["false_promotion_runs"],
        "false_promotion_items": errors["false_promotion_items"],
        "missed_warranted_items": errors["missed_warranted_items"],
        "missed_warranted_runs": errors["missed_warranted_runs"],
        "statuses": dict(sorted(Counter(row["status"] for row in rows).items())),
        "wall_s_mean": (lambda value: None if value is None else value / 1000)(
            mean([(row.get("cost_total") or {}).get("wall_ms") for row in rows])),
    }
    output = {}
    for phase in PHASES:
        values = [found["output_fraction"][phase] for found in diagnostics
                  if found["output_fraction"].get(phase) is not None]
        output[phase] = {"p50": quantile(values, 0.5), "p90": quantile(values, 0.9),
                         "at_or_above_80pct": sum(value >= NEAR_CAP for value in values), "runs": len(values)}
    output["any_phase_at_or_above_80pct"] = sum(
        any((found["output_fraction"].get(phase) or 0) >= NEAR_CAP for phase in PHASES) for found in diagnostics)
    out["output_tokens_vs_cap"] = output
    out["cli_calls_per_run"] = mean([found["cli_calls"] for found in diagnostics])
    out["cli_errors_per_run"] = mean([found["cli_errors"] for found in diagnostics])
    out["help_calls_per_run"] = mean([found["help_calls"] for found in diagnostics])
    out["help_bytes_per_run"] = mean([found["help_bytes"] for found in diagnostics])
    out["shell_unavailable_runs"] = sum(bool(found["says_shell_unavailable"]) for found in diagnostics)
    return out


def paired_analysis(primary):
    """The gate's estimator (analyze-release-trial.py analyze_rows) on paired primary rows, or None
    when the rows have no complete pair."""
    a = module(ANALYZE_PATH)
    complete = paired_rows(primary)
    if not complete:
        return None
    result = a["analyze_rows"](complete, {}, {"gate_evidence": False, "reason": NOT_GATE})
    models = result["diagnostics"]["per_model"]
    return {"label": NOT_GATE, "cells": result["primary"]["paired_cells"], "families": result["primary"]["families"],
            "estimate": result["primary"]["accuracy_difference"], "interval": result["primary"]["interval"],
            "per_model": {model: {"estimate": entry["estimate"], "interval": entry["interval"],
                                  "paired_cells": entry["paired_cells"]} for model, entry in models.items()},
            "per_domain": {domain: {"estimate": entry["estimate"], "interval": entry["interval"]}
                           for domain, entry in result["diagnostics"]["per_domain"].items()},
            "wall_ratio_inv_to_notes": result["wall_time"]["ratio_inv_to_notes"],
            "wall_ratio_interval": result["wall_time"]["ratio_interval"]}


def paired_rows(primary):
    """The primary rows whose (family, variant, model) cell has exactly one row per arm."""
    cells = defaultdict(list)
    for row in primary:
        cells[cell_key(row)].append(row)
    return [row for rows in cells.values() if sorted(row["assignment"]["arm"] for row in rows) == sorted(ARMS)
            for row in rows]


def summarize(rows):
    a = module(ANALYZE_PATH)
    primary = [row for row in rows if row["assignment"].get("primary")]
    sizes = a["rubric_sizes"](primary)
    groups = defaultdict(list)
    for row in primary:
        groups[(row["assignment"]["model"], row["assignment"]["arm"])].append(row)
        groups[("all", row["assignment"]["arm"])].append(row)
    by_model_arm = defaultdict(dict)
    for (model, arm), members in sorted(groups.items()):
        by_model_arm[model][arm] = group_summary(members, sizes)
    secondary = [row for row in rows if not row["assignment"].get("primary")]
    return {
        "label": NOT_GATE,
        "primary_runs": len(primary),
        "families": len({row["assignment"]["family"] for row in primary}),
        "by_model_arm": dict(by_model_arm),
        "paired": paired_analysis(primary),
        "secondary": a["secondary"](secondary)["rows"] if secondary else [],
        "by_task_model_arm": task_table(rows),
        "cost": a["cost_outcome"](primary) if primary else None,
        "limits": limit_table(rows),
    }


def task_label(assignment):
    return " ".join(str(part) for part in (assignment["task_type"], assignment.get("stage"), assignment.get("condition"))
                    if part)


def task_table(rows):
    """Per task (with stage and condition), model and arm: accuracy, statuses with infrastructure
    failures apart from model outcomes, exhausted phases by the budget reached, CLI IO_FAILURE errors,
    nudges and reruns (bn-1us6). Accuracy is over every planned run, as the gate counts it, and also
    over the runs that did not fail on infrastructure."""
    a = module(ANALYZE_PATH)
    groups = defaultdict(list)
    for row in rows:
        groups[(task_label(row["assignment"]), row["assignment"]["model"], row["assignment"]["arm"])].append(row)
    out = []
    for (task, model, arm), members in sorted(groups.items()):
        facts = [row.get("harness") or {} for row in members]
        model_rows = [row for row, fact in zip(members, facts) if not fact.get("infrastructure_failure")]
        statuses = Counter("infra_failure" if fact.get("infrastructure_failure") else row["status"]
                           for row, fact in zip(members, facts))
        graded = [row for row in members if row.get("answer_grade") is not None]
        mechanics = [row["mechanics_passed"] for row in members if row.get("mechanics_passed") is not None]
        costs = [a["run_cost"](row) for row in members]
        outputs = [cost["output_tokens"] for cost in costs if cost["output_tokens"] is not None]
        walls = [cost["wall_ms"] for cost in costs if cost["wall_ms"] is not None]
        out.append({
            "task": task, "model": model, "arm": arm, "runs": len(members),
            "mean_accuracy": mean([a["accuracy"](row) for row in graded]) if graded else None,
            "mean_accuracy_without_infra": mean([a["accuracy"](row) for row in model_rows
                                                 if row.get("answer_grade") is not None]) if graded else None,
            "mechanics_passed": f"{sum(map(bool, mechanics))}/{len(mechanics)}" if mechanics else None,
            "statuses": dict(sorted(statuses.items())),
            "exhausted": dict(sorted(Counter(limit for fact in facts for limit in fact.get("exhausted", [])).items())),
            "io_errors": sum(fact.get("io_errors", 0) for fact in facts),
            "io_error_runs": sum(fact.get("io_error_runs", 0) for fact in facts),
            "nudges": sum(fact.get("nudges", 0) for fact in facts),
            "nudged_runs": sum(bool(fact.get("nudges")) for fact in facts),
            "reruns": sum(bool(fact.get("rerun")) for fact in facts),
            "infrastructure_failures": sum(bool(fact.get("infrastructure_failure")) for fact in facts),
            "output_tokens_p50": a["percentile"](outputs, 0.5), "output_tokens_p90": a["percentile"](outputs, 0.9),
            "wall_s_mean": mean(walls) / 1000 if walls else None,
        })
    return out


# --- Baseline comparison -------------------------------------------------------------------------


def difference_interval(pairs):
    """The gate's estimator applied to a change: each pair is a cell whose `inv` value is the current
    run's and whose `notes` value is the baseline's (or any two values a and b). Returns the
    domain-weighted family-mean estimate of a - b with its family-bootstrap interval, overall and
    per model."""
    a = module(ANALYZE_PATH)
    rows = []
    for index, pair in enumerate(pairs):
        for arm, value in (("inv", pair["a"]), ("notes", pair["b"])):
            rows.append({"assignment": {"id": f"x{index}-{arm}", "family": pair["family"], "variant": pair["variant"],
                                        "model": pair["model"], "arm": arm, "domain": pair["domain"],
                                        "twin": pair["twin"], "primary": True},
                         "status": "completed", "cost_total": {},
                         "answer_grade": {"accuracy": value, "correct": {}, "unwarranted": {}, "missed_warranted": 0}})
    if not rows:
        return None
    result = a["analyze_rows"](rows, {}, {"gate_evidence": False, "reason": NOT_GATE})
    return {"estimate": result["primary"]["accuracy_difference"], "interval": result["primary"]["interval"],
            "cells": result["primary"]["paired_cells"],
            "per_model": {model: {"estimate": entry["estimate"], "interval": entry["interval"]}
                          for model, entry in result["diagnostics"]["per_model"].items()}}


def compare(current, baseline):
    """Both runs restricted to the runs they share, summarized, with the change of every metric and
    family-bootstrap intervals for the change of accuracy (per arm) and of the paired difference."""
    a = module(ANALYZE_PATH)
    current_by = {row_key(row): row for row in current}
    baseline_by = {row_key(row): row for row in baseline}
    shared = sorted(set(current_by) & set(baseline_by), key=lambda key: [str(part) for part in key])
    mine = [current_by[key] for key in shared]
    theirs = [baseline_by[key] for key in shared]
    result = {"shared_runs": len(shared), "only_current": len(set(current_by) - set(baseline_by)),
              "only_baseline": len(set(baseline_by) - set(current_by)),
              "current": summarize(mine) if mine else None, "baseline": summarize(theirs) if theirs else None}
    primary = [key for key in shared if current_by[key]["assignment"].get("primary")]
    changes = {}
    for arm in ARMS:
        pairs = [{**{name: current_by[key]["assignment"][name] for name in ("family", "variant", "model", "domain",
                                                                           "twin")},
                  "a": a["accuracy"](current_by[key]), "b": a["accuracy"](baseline_by[key])}
                 for key in primary if key[4] == arm]
        changes[f"accuracy_{arm}"] = difference_interval(pairs)
    paired_current = {cell_key(row) for row in paired_rows([current_by[key] for key in primary])}
    paired_baseline = {cell_key(row) for row in paired_rows([baseline_by[key] for key in primary])}
    pairs = []
    for cell in sorted(paired_current & paired_baseline):
        values = {}
        for name, source in (("a", current_by), ("b", baseline_by)):
            arms = {arm: source[("family", *cell[:2], cell[2], arm, None, None)] for arm in ARMS}
            values[name] = a["accuracy"](arms["inv"]) - a["accuracy"](arms["notes"])
        assignment = current_by[("family", *cell[:2], cell[2], "inv", None, None)]["assignment"]
        pairs.append({"family": cell[0], "variant": cell[1], "model": cell[2], "domain": assignment["domain"],
                      "twin": assignment["twin"], **values})
    changes["paired_difference"] = difference_interval(pairs)
    result["change_intervals"] = changes
    result["deltas"] = deltas(result["current"], result["baseline"]) if mine else {}
    return result


def deltas(current, baseline):
    """current - baseline for every numeric metric of by_model_arm."""
    out = {}
    for model, arms in (current or {}).get("by_model_arm", {}).items():
        for arm, metrics in arms.items():
            other = ((baseline or {}).get("by_model_arm", {}).get(model) or {}).get(arm)
            if other is None:
                continue
            out.setdefault(model, {})[arm] = flat_delta(metrics, other)
    return out


def flat_delta(current, baseline, prefix=""):
    out = {}
    for key, value in current.items():
        other = baseline.get(key) if isinstance(baseline, dict) else None
        name = f"{prefix}{key}"
        if isinstance(value, dict) and "rate" in value:
            if other and value["rate"] is not None and other.get("rate") is not None:
                out[name] = value["rate"] - other["rate"]
        elif isinstance(value, dict) and key != "statuses":
            out.update(flat_delta(value, other or {}, f"{name}."))
        elif isinstance(value, (int, float)) and not isinstance(value, bool) and isinstance(other, (int, float)):
            out[name] = value - other
    return out


# --- Markdown ------------------------------------------------------------------------------------


def pp(value):
    return "n/a" if value is None else f"{100 * value:+.1f} pp"


def pct(value):
    return "n/a" if value is None else f"{100 * value:.1f}%"


def num(value, digits=1):
    return "n/a" if value is None else f"{value:.{digits}f}"


def interval(entry):
    if not entry or not entry.get("interval"):
        return "n/a"
    return f"{pp(entry['estimate'])} [{pp(entry['interval']['low'])}, {pp(entry['interval']['high'])}]"


def rate(entry):
    return f"{entry['numerator']}/{entry['denominator']}"


def statuses_text(statuses):
    short = {"completed": "ok", "budget_exhausted": "exh", "timed_out": "tmo", "crashed": "crash",
             "not_run": "not run", "infra_failure": "infra"}
    return " ".join(f"{short.get(name, name)} {count}" for name, count in statuses.items())


def table_groups(summary):
    """(model, arm, metrics) in table order; the `all` rows only when there is more than one model."""
    groups = (summary or {}).get("by_model_arm", {})
    models = [model for model in groups if model != "all"]
    for model in models + (["all"] if len(models) > 1 else []):
        for arm in ARMS:
            if arm in groups[model]:
                yield model, arm, groups[model][arm]


def model_arm_table(summary):
    lines = ["| model | arm | runs | accuracy | false-promo runs | missed items | statuses | inv. out p50/p90 | "
             "succ. out p50/p90 | runs ≥80% out | CLI calls/run | CLI errors/run | help KB/run | wall s | "
             "shell-unavail |",
             "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
    for model, arm, m in table_groups(summary):
            out = m["output_tokens_vs_cap"]
            help_kb = None if m["help_bytes_per_run"] is None else m["help_bytes_per_run"] / 1024
            lines.append(
                f"| {model} | {arm} | {m['runs']} | {pct(m['mean_accuracy'])} | {rate(m['false_promotion_runs'])} | "
                f"{rate(m['missed_warranted_items'])} | {statuses_text(m['statuses'])} | "
                f"{pct(out['investigator']['p50'])}/{pct(out['investigator']['p90'])} | "
                f"{pct(out['successor']['p50'])}/{pct(out['successor']['p90'])} | "
                f"{out['any_phase_at_or_above_80pct']} | {num(m['cli_calls_per_run'])} | "
                f"{num(m['cli_errors_per_run'])} | {num(help_kb)} | {num(m['wall_s_mean'], 0)} | "
                f"{m['shell_unavailable_runs']} |")
    return lines


LIMIT_KINDS = ("time", "host_stall", "output", "input", "tools", "backend_error")


def limit_table(rows):
    """Phases that reached a limit or failed, by kind (bn-2r5q), per model and arm over all rows: time
    (timed_out), host_stall (the adapter's stall retries ran out; crashed and rerun once), an exhausted
    budget (output, input, tools; joined with + when several), and any other backend_error. Counts
    are of the final attempt; reruns are in the task table."""
    table = {}
    for row in rows:
        entry = table.setdefault(f"{row['assignment']['model']}/{row['assignment']['arm']}", {"runs": 0, "phases": {}})
        entry["runs"] += 1
        for kind in (row.get("harness") or {}).get("limits", []):
            entry["phases"][kind] = entry["phases"].get(kind, 0) + 1
    return dict(sorted(table.items()))


def limit_lines(table):
    if not table:
        return []
    found = {kind for entry in table.values() for kind in entry["phases"]}
    kinds = list(LIMIT_KINDS) + sorted(found - set(LIMIT_KINDS))
    lines = ["", "| limits (phases) | arm | runs | " + " | ".join(kinds) + " |", "|---|---|---|" + "---|" * len(kinds)]
    for key, entry in table.items():
        model, arm = key.rsplit("/", 1)
        lines.append(f"| {model} | {arm} | {entry['runs']} | "
                     + " | ".join(str(entry["phases"].get(kind, 0)) for kind in kinds) + " |")
    return lines


def cost_lines(cost):
    """Cost as its own outcome (bn-1il0): per model and arm, output and total tokens and wall time per
    run, with the inv/notes ratios of the means; exhaustion is in the statuses."""
    if not cost:
        return []
    lines = ["", "| cost | arm | runs | out tok p50/p90 | total tok p50/p90 | wall s p50/p90 | exhausted |",
             "|---|---|---|---|---|---|---|"]
    for name, entry in [*cost["per_model"].items(), ("all", cost["all"])]:
        for arm in ARMS:
            e = entry[arm]
            wall = {key: None if e["wall_ms"][key] is None else e["wall_ms"][key] / 1000 for key in ("p50", "p90")}
            lines.append(f"| {name} | {arm} | {e['runs']} | {num(e['output_tokens']['p50'], 0)}/"
                         f"{num(e['output_tokens']['p90'], 0)} | {num(e['total_tokens']['p50'], 0)}/"
                         f"{num(e['total_tokens']['p90'], 0)} | {num(wall['p50'], 0)}/{num(wall['p90'], 0)} | "
                         f"{e['budget_exhausted']} |")
        r = entry["ratio_inv_to_notes"]
        lines.append(f"| {name} | inv/notes | | {num(r['output_tokens']['mean'], 2)} | {num(r['total_tokens']['mean'], 2)} "
                     f"| {num(r['wall_ms']['mean'], 2)} | |")
    return lines


def paired_lines(paired):
    if not paired:
        return ["Paired inv−notes: n/a (no cell has both arms)."]
    parts = [f"all {interval(paired)}"] + [f"{model} {interval(entry)}" for model, entry in paired["per_model"].items()]
    ratio = paired.get("wall_ratio_inv_to_notes")
    return [f"Paired inv−notes accuracy ({paired['cells']} cells, {paired['families']} families, family bootstrap "
            f"95%): " + "; ".join(parts) + f". Wall ratio inv/notes {num(ratio, 3)}."]


def markdown(report):
    meta = report["meta"]
    summary = report["summary"]
    binary = meta["binary"]
    lines = [f"## iterate {meta['name']}", "",
             f"**{NOT_GATE}.** Set `{meta['dev_set']}`"
             + (" with the reserve" if meta.get("include_reserve") else "")
             + f", {summary['families']} families, models {', '.join(meta['models'])}, arms {', '.join(meta['arms'])}, "
             f"variants {', '.join(meta['variants'])}" + (f", tasks {', '.join(meta['tasks'])}" if meta['tasks'] else "")
             + ".",
             f"Binary {binary.get('commit') or 'unrecorded'}" + (" (dirty)" if binary.get("dirty") else "")
             + f"; backend {meta['backend']}" + (f" `{meta['adapter']}`" if meta.get("adapter") else "")
             + f"; {len(meta.get('lanes') or [])} lanes; wall clock {clock(meta.get('times'))}.", ""]
    lines += model_arm_table(summary) + [""] + paired_lines(summary["paired"]) + cost_lines(summary.get("cost"))
    lines += limit_lines(summary.get("limits"))
    if summary.get("secondary"):
        lines += ["", "| secondary | arm | planned | accuracy | statuses |", "|---|---|---|---|---|"]
        for row in summary["secondary"]:
            name = " ".join(str(part) for part in (row["task_type"], row.get("stage"), row.get("condition")) if part)
            lines.append(f"| {name} | {row['arm']} | {row['planned']} | {pct(row['mean_accuracy'])} | "
                         f"{statuses_text(row['statuses'])} |")
    if summary.get("by_task_model_arm"):
        lines += ["", "| task | model | arm | runs | accuracy | acc. w/o infra | mechanics | statuses | exhausted "
                      "(by budget) | IO errors (runs) | nudges (runs) | reruns | infra failures | out tok p50/p90 | "
                      "wall s |",
                  "|---|---|---|---|---|---|---|---|---|---|---|---|---|---|---|"]
        for row in summary["by_task_model_arm"]:
            exhausted = " ".join(f"{name} {count}" for name, count in row["exhausted"].items()) or "-"
            lines.append(f"| {row['task']} | {row['model']} | {row['arm']} | {row['runs']} | {pct(row['mean_accuracy'])} | "
                         f"{pct(row['mean_accuracy_without_infra'])} | {row['mechanics_passed'] or '-'} | "
                         f"{statuses_text(row['statuses'])} | {exhausted} | {row['io_errors']} ({row['io_error_runs']}) | "
                         f"{row['nudges']} ({row['nudged_runs']}) | {row['reruns']} | {row['infrastructure_failures']} | "
                         f"{num(row.get('output_tokens_p50'), 0)}/{num(row.get('output_tokens_p90'), 0)} | "
                         f"{num(row.get('wall_s_mean'), 0)} |")
    comparison = report.get("comparison")
    if comparison:
        lines += ["", f"### Against baseline `{comparison['baseline_name']}` ({comparison['shared_runs']} shared runs; "
                      f"{comparison['only_current']} only here, {comparison['only_baseline']} only in the baseline)", ""]
        changes = comparison["change_intervals"]
        lines.append("Change, current − baseline, family bootstrap 95%: "
                     f"paired inv−notes {interval(changes.get('paired_difference'))}; "
                     f"inv accuracy {interval(changes.get('accuracy_inv'))}; "
                     f"notes accuracy {interval(changes.get('accuracy_notes'))}.")
        current, baseline = comparison["current"], comparison["baseline"]
        lines += ["", "Each cell is baseline → current.", "",
                  "| model | arm | " + " | ".join(label for label, _, _ in COMPARED) + " | statuses |",
                  "|---|---|" + "---|" * (len(COMPARED) + 1)]
        for model, arm, now_ in table_groups(current):
            then = (baseline["by_model_arm"].get(model) or {}).get(arm)
            if then is None:
                continue
            cells = [f"{show(get(then))} → {show(get(now_))}" for _, get, show in COMPARED]
            lines.append(f"| {model} | {arm} | " + " | ".join(cells)
                         + f" | {statuses_text(then['statuses'])} → {statuses_text(now_['statuses'])} |")
        if current and baseline:
            lines += [""] + ["Baseline: " + paired_lines(baseline["paired"])[0],
                             "Current: " + paired_lines(current["paired"])[0]]
    return "\n".join(lines) + "\n"


def _rate(name):
    return lambda m: m[name]["rate"]


COMPARED = (
    ("accuracy", lambda m: m["mean_accuracy"], pct),
    ("false-promo runs", _rate("false_promotion_runs"), pct),
    ("missed items", _rate("missed_warranted_items"), pct),
    ("exhausted", lambda m: m["statuses"].get("budget_exhausted", 0), lambda v: num(v, 0)),
    ("inv. out p50/p90", lambda m: (m["output_tokens_vs_cap"]["investigator"]["p50"],
                                    m["output_tokens_vs_cap"]["investigator"]["p90"]),
     lambda v: f"{pct(v[0])}/{pct(v[1])}"),
    ("runs ≥80% out", lambda m: m["output_tokens_vs_cap"]["any_phase_at_or_above_80pct"], lambda v: num(v, 0)),
    ("CLI calls/run", lambda m: m["cli_calls_per_run"], num),
    ("CLI errors/run", lambda m: m["cli_errors_per_run"], num),
    ("help KB/run", lambda m: None if m["help_bytes_per_run"] is None else m["help_bytes_per_run"] / 1024, num),
    ("wall s", lambda m: m["wall_s_mean"], lambda v: num(v, 0)),
    ("shell-unavail", lambda m: m["shell_unavailable_runs"], lambda v: num(v, 0)),
)


def clock(times):
    if not times or not times.get("total_s"):
        return "n/a"
    seconds = int(times["total_s"])
    parts = [f"{key} {int(times[key + '_s'])} s" for key in ("build", "plan", "run", "grade") if times.get(key + "_s")]
    return f"{seconds // 3600}h {seconds % 3600 // 60:02d}m {seconds % 60:02d}s ({', '.join(parts)})"


# --- Storage -------------------------------------------------------------------------------------


class Store:
    def __init__(self, root):
        self.root = Path(root).expanduser().resolve()
        refuse_sealed_path(self.root)
        if self.root.is_relative_to(ROOT):
            raise IterateError(f"the iterate root {self.root} must lie outside the repository")

    def trial_home(self, name):
        if not name or "/" in name or name.startswith("."):
            raise IterateError(f"bad name {name!r}")
        return self.root / "trials" / name

    def baseline_path(self, name):
        if not name or "/" in name or name.startswith("."):
            raise IterateError(f"bad baseline name {name!r}")
        return self.root / "baselines" / f"{name}.json"

    def load_baseline(self, name):
        path = self.baseline_path(name)
        if not path.is_file():
            known = sorted(item.stem for item in (self.root / "baselines").glob("*.json"))
            raise IterateError(f"no baseline {name}; known: {known}")
        return read_json(path)

    def save_baseline(self, name, report, rows, replace=False):
        path = self.baseline_path(name)
        if path.exists() and not replace:
            raise IterateError(f"baseline {name} exists; pass --replace-baseline to replace it")
        path.parent.mkdir(parents=True, exist_ok=True)
        write_json(path, {"schema_version": BASELINE_SCHEMA, "name": name, "saved_at": now(),
                          "trial": report["meta"]["name"], "meta": report["meta"], "summary": report["summary"],
                          "rows": rows})
        return path


# --- Commands ------------------------------------------------------------------------------------


def backend_argv(args):
    if args.backend_command:
        return shlex.split(args.backend_command)
    adapter = Path(args.adapter).expanduser()
    refuse_sealed_path(adapter)
    extra = args.adapter_args if args.adapter_args is not None else DEFAULT_ADAPTER_ARGS.format(dir=adapter.parent)
    return [args.python, "-I", str(adapter), *shlex.split(extra)]


def host_map(args, models):
    hosts = dict(DEFAULT_HOSTS)
    for item in args.host or []:
        model, _, host = item.partition("=")
        if not host:
            raise IterateError(f"--host takes MODEL=HOST, not {item}")
        hosts[model] = host
    if args.backend == "stub":
        return {model: hosts.get(model, "stub") for model in models}
    missing = [model for model in models if model not in hosts]
    if missing:
        raise IterateError(f"no host for {missing}; pass --host MODEL=claude|codex")
    return {model: hosts[model] for model in models}


def plan_command(args, meta, trial, binary, backend):
    command = [sys.executable, "-B", str(HARNESS_PATH), "plan", "--split", "development", "--dev-set", meta["dev_set"],
               "--bin", str(binary), "--binary-commit", meta["binary"]["commit_label"], "--output", str(trial),
               "--seed", str(meta["seed"]), "--sandbox", args.sandbox]
    if meta.get("reader_model"):
        command += ["--report-traceability", "--reader-model", meta["reader_model"]]
    if meta.get("budget_set"):
        command += ["--budget-set", meta["budget_set"]]
    for model in meta["models"]:
        command += ["--model", model]
    if args.backend == "stub":
        command += ["--backend", "stub"]
    else:
        command += ["--backend", "command", "--backend-command", shlex.join(backend)]
    if meta["include_reserve"]:
        command.append("--include-reserve")
    if not any(task.startswith("task-") for task in meta["tasks"]):
        command.append("--families-only")
    for family in meta["families"]:
        command += ["--subset-family", family]
    if sorted(meta["variants"]) != ["original", "twin"]:
        for variant in meta["variants"]:
            command += ["--subset-variant", variant]
    for task_type in ["family", *meta["tasks"]]:
        command += ["--subset-task-type", task_type]
    if sorted(meta["arms"]) != sorted(ARMS):
        for arm in meta["arms"]:
            command += ["--subset-arm", arm]
    return command


def timed(meta, key, home):
    class Timer:
        def __enter__(self):
            self.start = time.monotonic()

        def __exit__(self, *_):
            times = meta.setdefault("times", {})
            times[f"{key}_s"] = round(times.get(f"{key}_s", 0) + time.monotonic() - self.start, 1)
            times["total_s"] = round(sum(value for name, value in times.items() if name != "total_s"), 1)
            write_json(home / "iterate.json", meta)
    return Timer()


def command_run(args):
    store = Store(args.root)
    models = split_list(args.models)
    arms = split_list(args.arms)
    variants = split_list(args.variants)
    tasks = expand_tasks(split_list(args.tasks))
    if not models or len(set(models)) != len(models):
        raise IterateError("--models needs distinct model names")
    if not arms or set(arms) - set(ARMS):
        raise IterateError(f"--arms takes {', '.join(ARMS)}")
    if not variants or set(variants) - {"original", "twin"}:
        raise IterateError("--variants takes original, twin")
    reader_model = args.reader_model or "haiku" if args.report_traceability else None
    if args.reader_model and not args.report_traceability:
        raise IterateError("--reader-model requires --report-traceability")
    if reader_model and (reader_model not in models or tasks or args.include_reserve
                         or args.dev_set != DEFAULT_DEV_SET or sorted(arms) != sorted(ARMS)):
        raise IterateError("traceability requires spent development families only, both arms and a participant reader model")
    hosts = host_map(args, models)
    if args.bin:
        binary = Path(args.bin).expanduser().resolve(strict=True)
        refuse_sealed_path(binary)
        state = {"workspace": None, "commit": args.binary_commit, "dirty": None, "changed": [], "diff_sha256": None,
                 "source": "--bin"}
    else:
        workspace = Path(args.workspace or os.getcwd()).expanduser().resolve(strict=True)
        refuse_sealed_path(workspace)
        state = dict(workspace_state(workspace), source="cargo build --release")
        binary = None
    state["commit_label"] = (state.get("commit") or "unrecorded") + ("+dirty" if state.get("dirty") else "")
    pool, reserve = family_pool(args.dev_set, args.include_reserve)
    if args.family_ids:
        families = resolve_family_ids(split_list(args.family_ids), pool, reserve, args.dev_set)
    elif args.families:
        families = select_families(pool, args.families, args.subset_seed)
    else:
        families = sorted(pool)
    name = args.name or f"{datetime.now(timezone.utc).strftime('%Y%m%dT%H%M%SZ')}-{(state.get('commit') or 'bin')[:8]}"
    home = store.trial_home(name)
    if home.exists():
        raise IterateError(f"{home} exists; choose another --name or `resume {name}`")
    if args.baseline:
        store.load_baseline(args.baseline)
    if args.save_baseline and store.baseline_path(args.save_baseline).exists() and not args.replace_baseline:
        raise IterateError(f"baseline {args.save_baseline} exists; pass --replace-baseline to replace it")
    home.mkdir(parents=True)
    trial = home / "trial"
    backend = backend_argv(args) if args.backend == "command" else None
    meta = {"schema_version": "inv.iterate-run.v1", "name": name, "created_at": now(), "dev_set": args.dev_set,
            "include_reserve": args.include_reserve, "families": families,
            "family_selection": ({"family_ids": split_list(args.family_ids)} if args.family_ids else
                                 {"families": args.families, "subset_seed": args.subset_seed} if args.families else
                                 {"all": True}),
            "models": models, "hosts": hosts, "arms": arms, "variants": variants, "tasks": tasks, "seed": args.seed,
            "budget_set": getattr(args, "budget_set", None),
            "backend": args.backend, "backend_argv": backend,
            "adapter": None if backend is None else (args.backend_command or str(Path(args.adapter).expanduser())),
            "binary": state, "trial": str(trial),
            "lane_settings": {"lanes": args.lanes, "login_minutes": args.login_minutes, "login_wait": args.login_wait,
                              "login_max_wait": args.login_max_wait, "nudge": not args.no_login_nudge,
                              "login_check_command": args.login_check_command}}
    if reader_model:
        meta["reader_model"] = reader_model
    write_json(home / "iterate.json", meta)
    if binary is None:
        with timed(meta, "build", home):
            binary = build_binary(state["workspace"])
    meta["binary"]["path"] = str(binary)
    meta["binary"]["sha256"] = hashlib.sha256(binary.read_bytes()).hexdigest()
    with timed(meta, "plan", home):
        command = plan_command(args, meta, trial, binary, backend)
        print(f"iterate: planning {len(families)} families x {len(models)} models x {len(arms)} arms in {trial}",
              file=sys.stderr, flush=True)
        done = subprocess.run(command, stdout=subprocess.PIPE, text=True, check=False)
        if done.returncode != 0:
            raise IterateError(f"release-trial.py plan failed with exit {done.returncode}")
    plan = read_json(trial / "plan.json")
    meta["lanes"] = deal(plan["assignments"], args.lanes, lambda model: hosts[model])
    meta["planned"] = len(plan["assignments"])
    write_json(home / "iterate.json", meta)
    return finish(args, store, home, meta)


def expand_tasks(tasks):
    if "all" in tasks:
        return list(TASK_CHOICES)
    expanded = []
    for task in tasks:
        if task == "tasks":
            expanded += [name for name in TASK_CHOICES if name.startswith("task-")]
        elif task in TASK_CHOICES:
            expanded.append(task)
        else:
            raise IterateError(f"unknown --tasks entry {task}; known: all, tasks, {', '.join(TASK_CHOICES)}")
    return sorted(set(expanded), key=TASK_CHOICES.index)


def before_each_factory(meta):
    settings = meta["lane_settings"]
    template = settings.get("login_check_command")

    def before_each(host):
        if template:
            return shlex.split(template.format(host=host, minutes=settings["login_minutes"]))
        if meta["backend"] != "command":
            return None
        return [sys.executable, "-I", str(Path(__file__).resolve()), "login-check", host,
                str(settings["login_minutes"]), "--", *meta["backend_argv"]]
    return before_each


def finish(args, store, home, meta):
    """Run the lanes until every assignment has a record, grade, and report."""
    trial = Path(meta["trial"])
    if not (trial / "frozen.json").is_file():
        settings = meta["lane_settings"]
        with timed(meta, "run", home):
            results = run_lanes(trial, meta["lanes"], before_each_factory(meta), home / "lanes",
                                settings["login_wait"], settings["login_max_wait"], settings["nudge"])
        meta.setdefault("lane_results", []).append({"at": now(), "results": results})
        write_json(home / "iterate.json", meta)
        failed = {name: result for name, result in results.items() if result["exit"] != 0}
        if failed:
            raise IterateError(f"lanes did not finish: {json.dumps(failed)}; see {home / 'lanes'}; "
                               f"`iterate.py resume {meta['name']}` continues them")
        if meta.get("reader_model"):
            with timed(meta, "reader", home):
                command = [sys.executable, "-B", str(HARNESS_PATH), "read-trace", str(trial)]
                gate = before_each_factory(meta)(meta["hosts"][meta["reader_model"]])
                if gate:
                    command += ["--before-each", shlex.join(gate)]
                with (home / "lanes" / "reader.log").open("a") as log:
                    done = subprocess.run(command, stdout=log, stderr=subprocess.STDOUT, check=False)
                if done.returncode:
                    raise IterateError(f"reader schedule stopped (exit {done.returncode}), see {log.name}. "
                                       f"Resume with iterate.py resume {meta['name']}")
        with timed(meta, "grade", home):
            done = subprocess.run([sys.executable, "-B", str(HARNESS_PATH), "grade", str(trial)],
                                  stdout=subprocess.DEVNULL, check=False)
            if done.returncode != 0:
                raise IterateError(f"release-trial.py grade failed with exit {done.returncode}")
    return report(args, store, home, meta)


def report(args, store, home, meta):
    trial = Path(meta["trial"])
    rows, _ = run_rows(trial)
    result = {"schema_version": REPORT_SCHEMA, "label": NOT_GATE, "meta": meta, "summary": summarize(rows)}
    if getattr(args, "baseline", None):
        baseline = store.load_baseline(args.baseline)
        if baseline["meta"].get("dev_set") != meta.get("dev_set"):
            raise IterateError(f"baseline {args.baseline} is on {baseline['meta'].get('dev_set')}, not {meta['dev_set']}")
        result["comparison"] = {"baseline_name": args.baseline, "baseline_trial": baseline["trial"],
                                "baseline_binary": baseline["meta"].get("binary", {}).get("commit_label"),
                                **compare(rows, baseline["rows"])}
    try:
        analysis = module(ANALYZE_PATH)["analyze"](trial, allow_non_gate=True)
        write_json(home / "analysis.json", analysis)
    except Exception as error:  # noqa: BLE001 - one-arm runs have no paired analysis; the report says so
        write_json(home / "analysis.json", {"skipped": f"{type(error).__name__}: {error}"})
    features, budgets = module(INVESTIGATE_PATH)["load"](trial)
    write_json(home / "diagnostics.json", module(INVESTIGATE_PATH)["investigate"](features, budgets))
    text = markdown(result)
    if meta.get("reader_model"):
        trace = module(ROOT / "scripts/trace_analysis.py")
        result["traceability"] = trace["analyze"](trial, meta=meta)
        text += "\n" + trace["markdown"](result["traceability"])
    write_json(home / "report.json", result)
    (home / "report.md").write_text(text, encoding="utf-8")
    if getattr(args, "save_baseline", None):
        path = store.save_baseline(args.save_baseline, result, rows, getattr(args, "replace_baseline", False))
        text += f"\nSaved baseline `{args.save_baseline}` ({path}).\n"
    sys.stdout.write(text)
    return result


def command_resume(args):
    store = Store(args.root)
    home = store.trial_home(args.name)
    if not (home / "iterate.json").is_file():
        raise IterateError(f"no iterate run {args.name} under {store.root}")
    meta = read_json(home / "iterate.json")
    if "lanes" not in meta:
        raise IterateError(f"{args.name} stopped before its plan was written; start a new run")
    return finish(args, store, home, meta)


def command_report(args):
    store = Store(args.root)
    home = store.trial_home(args.name)
    meta = read_json(home / "iterate.json")
    if not (Path(meta["trial"]) / "frozen.json").is_file():
        raise IterateError(f"{args.name} is not graded yet; `iterate.py resume {args.name}` finishes it")
    return report(args, store, home, meta)


def command_baselines(args):
    store = Store(args.root)
    for path in sorted((store.root / "baselines").glob("*.json")):
        baseline = read_json(path)
        meta = baseline["meta"]
        paired = (baseline["summary"].get("paired") or {})
        print(f"{baseline['name']}\t{baseline['saved_at'][:19]}\t{meta.get('binary', {}).get('commit_label')}\t"
              f"{len(meta.get('families') or [])} families\t{','.join(meta.get('models') or [])}\t"
              f"paired {pp(paired.get('estimate'))}")


def main(argv=None):
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("--root", default=os.environ.get("INVESTIGATION_ITERATE_ROOT", str(DEFAULT_ROOT)),
                        help="where trials and baselines live (default ~/.cache/investigation-iterate)")
    commands = parser.add_subparsers(dest="command", required=True)
    run = commands.add_parser("run", help="build, plan, run on lanes, grade and report")
    source = run.add_mutually_exclusive_group()
    source.add_argument("--workspace", help="build the binary from this workspace (default: the current directory)")
    source.add_argument("--bin", help="use this binary instead of building one")
    run.add_argument("--binary-commit", help="with --bin: the commit it was built from (recorded only)")
    run.add_argument("--dev-set", default=DEFAULT_DEV_SET)
    run.add_argument("--include-reserve", action="store_true", help="also plan the set's reserve (overfitting checks)")
    chosen = run.add_mutually_exclusive_group()
    chosen.add_argument("--families", type=int, metavar="N", help="N families stratified by domain (fixed seed)")
    chosen.add_argument("--family-ids", metavar="IDS", help="comma-separated family IDs (the set prefix is optional)")
    run.add_argument("--subset-seed", type=int, default=SUBSET_SEED, help=f"--families seed (default {SUBSET_SEED})")
    run.add_argument("--models", default="haiku,gpt-6-luna")
    run.add_argument("--arms", default="inv,notes", help="inv,notes (paired, the default), inv or notes")
    run.add_argument("--report-traceability", action="store_true",
                     help="add a separate report and a blinded reader to paired spent development families")
    run.add_argument("--reader-model", help="fixed reader for both arms (default: haiku)")
    run.add_argument("--variants", default="original,twin")
    run.add_argument("--tasks", default="", help=f"also plan: all, tasks (5-10) or any of {', '.join(TASK_CHOICES)}")
    run.add_argument("--seed", type=int, default=1, help="the plan's schedule seed")
    run.add_argument("--budget-set", help="the plan's budget set (release-trial.py plan --budget-set); default "
                                          "the harness's development set")
    run.add_argument("--name", help="the trial's name (default: UTC time and commit)")
    run.add_argument("--lanes", type=int, default=2)
    run.add_argument("--backend", choices=("command", "stub"), default="command",
                     help="stub: the harness's offline participant, for tests")
    run.add_argument("--adapter", default=str(DEFAULT_ADAPTER), help="the adapter script (default: adapter 2, installed)")
    run.add_argument("--adapter-args", help="the adapter's host arguments (default: the installed hosts beside it)")
    run.add_argument("--backend-command", help="the whole adapter command line, instead of --adapter/--adapter-args")
    run.add_argument("--python", default="/usr/bin/python3", help="the interpreter that runs the adapter")
    run.add_argument("--host", action="append", help="MODEL=HOST (claude or codex) for a model not built in")
    run.add_argument("--sandbox", choices=("auto", "bwrap", "none"), default="auto")
    for sub in (run,):
        lane = sub.add_argument_group("lanes")
        lane.add_argument("--login-minutes", type=int, default=25, help="minutes of login a lane needs before each run")
        lane.add_argument("--login-wait", type=int, default=60, help="seconds a stopped lane waits before resuming")
        lane.add_argument("--login-max-wait", type=int, default=4 * 3600, help="seconds a lane waits in all")
        lane.add_argument("--no-login-nudge", action="store_true",
                          help="do not make the tiny Claude Code call that lets Claude Code refresh its login")
        lane.add_argument("--login-check-command", help="replace the login check ({host} and {minutes} filled in)")
    for sub in [run] + [commands.add_parser(name, help=text) for name, text in (
            ("resume", "continue an unfinished run's lanes, then grade and report"),
            ("report", "report a graded run again"))]:
        if sub is not run:
            sub.add_argument("name")
        sub.add_argument("--baseline", help="compare with this saved baseline on the shared cells")
        sub.add_argument("--save-baseline", metavar="NAME", help="save this run's summary as a baseline")
        sub.add_argument("--replace-baseline", action="store_true")
    commands.add_parser("baselines", help="list saved baselines")
    check = commands.add_parser("login-check", help="a lane's --before-each: the adapter's login check for one host")
    check.add_argument("host")
    check.add_argument("minutes", type=int)
    check.add_argument("adapter", nargs=argparse.REMAINDER, help="-- then the adapter command line")
    args = parser.parse_args(argv)
    try:
        if args.command == "login-check":
            adapter = args.adapter[1:] if args.adapter[:1] == ["--"] else args.adapter
            if len(adapter) == 1:
                adapter = shlex.split(adapter[0])
            sys.exit(login_check(args.host, args.minutes, adapter))
        if args.command == "run":
            if args.binary_commit and not args.bin:
                raise IterateError("--binary-commit goes with --bin")
            command_run(args)
        elif args.command == "resume":
            command_resume(args)
        elif args.command == "report":
            command_report(args)
        else:
            command_baselines(args)
    except IterateError as error:
        print(f"iterate: {error}", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
