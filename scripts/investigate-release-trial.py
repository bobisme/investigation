#!/usr/bin/env python3
"""Post-hoc failure investigation of one graded, frozen release trial (bn-jua2).

    investigate-release-trial.py TRIAL [--output PATH] [--markdown PATH] [--no-verify]

Reads only. It never writes, renames or changes the mode of anything under TRIAL; every file is
opened for reading. By default it first runs the harness's own `verify()` (scripts/release-trial.py)
and reports whether the frozen digest still holds. The outputs go to --output (JSON, default
stdout) and --markdown; both must lie outside the trial.

This is not the gate. The pass rule is scripts/analyze-release-trial.py. Everything here is
descriptive and post hoc on spent families: it explains where an effect came from, it never
re-decides the verdict, and no improvement claim follows from it.

Inputs: grades/graded-runs.json (primary rows), plan.json (role budgets), and for each primary run
runs/<id>/run.json, the phase transcripts runs/<id>/<phase>.jsonl, runs/<id>/calls.jsonl,
runs/<id>/answer.json and the notes files of the handoff snapshot runs/<id>/handoff/.

Tables
  exhausted          every primary run whose status is not `completed`: model, phase, the limit
                     reached, and where the phase's output and input went (CLI calls and bytes,
                     help or schema reads, CLI errors, retries, repeated commands), beside the
                     matched notes run of the same family, variant and model.
  costs              per model x arm x phase: mean, median and p90 of every cost counter.
  near_cap           per model x arm x role: how close completed phases came to each budget.
  output_share       per model x arm investigator: output tokens per turn and the characters the
                     model spent in shell commands (heredoc writes, CLI write arguments) vs prose.
  cli_use            per model, CLI arm: subcommands, help reads, error codes, retries, /tmp loss.
  handoff            per model x arm: review and handoff markers, work recorded after the update,
                     handoff notes that mention update.txt, the successor's reads.
  items              per model x arm: warranted items present, and the paired change per item.
  anchor             per model x arm: the first file the successor's citation names, and the
                     decisive-citation and disposition items by anchor.
  effect_splits      the paired effect per model, recomputed (descriptively) on subsets of cells:
                     all, excluding cells whose CLI run exhausted a budget, excluding cells with a
                     missing answer, and by domain, variant and twin.
  false_promotions   flagged unwarranted items per model x arm, by variant, status and kind.
  worst_cells        the cells that cost each model most, with assignment IDs.

Effect estimator (same weighting as the gate, no bootstrap): per cell d = acc(inv) - acc(notes);
family effect = mean of its retained cells; estimate = mean over domains of the mean family effect.
A family with no retained cell drops out of its domain.
"""

import argparse
from collections import Counter, defaultdict
import json
from pathlib import Path
import re
import runpy
import statistics
import sys


ROOT = Path(__file__).resolve().parents[1]
HARNESS_PATH = ROOT / "scripts/release-trial.py"
ITEMS = ("change_since_review", "current_disposition", "decisive_citation", "discriminating_followup",
         "material_limitation")
ARMS = ("notes", "inv")
PHASES = ("investigator", "successor")
COUNTERS = ("wall_ms", "model_turns", "uncached_input_tokens", "budget_input_tokens", "cached_input_tokens_reported",
            "output_tokens",
            "shell_calls", "shell_output_bytes", "discovery_calls", "discovery_bytes", "evidence_bytes",
            "cli_calls")
BUDGET_KEYS = {"uncached_input_tokens": "input_tokens", "output_tokens": "output_tokens",
               "shell_calls": "tool_calls", "wall_ms": "seconds"}
# The counter the input budget used: budget_input_tokens (the conversation delta, bn-1us6) where the
# record has it, else uncached_input_tokens (the meter of trials run before it).
INPUT_METERS = ("budget_input_tokens", "uncached_input_tokens")


def input_meter(counters):
    return next((name for name in INPUT_METERS if (counters or {}).get(name) is not None), "uncached_input_tokens")
# Global options of the CLI that take a value; the subcommand is the first other bare word.
GLOBAL_WITH_VALUE = {"--workspace", "--actor", "--case", "--format", "--config", "--profile"}
HELP_SUBCOMMANDS = {"help", "schema", "docs", "onboard", "guide", "explain"}
# The bn-3dri command tree, as the pre-bn-3dri name each path is counted as, so that a trial of the
# old tree and one of the new tree are counted alike. A path not listed keeps its first word.
LEGACY_PATHS = {
    ("source", "read"): "evidence", ("source", "ingest"): "ingest", ("source", "add"): "source",
    ("source", "list"): "source-list", ("source", "withdraw"): "source-withdraw",
    ("observation", "add"): "observe", ("observation", "correct"): "observation-correct",
    ("observation", "retract"): "observation-retract", ("note", "add"): "note",
    ("case", "list"): "case-list", ("gaps", "list"): "frontier", ("gaps", "audit"): "blindspots",
    ("review", "packet"): "review-packet", ("review", "retrospective"): "retrospective",
    ("review", "calibration"): "calibration", ("method", "show"): "guide", ("docs", "tldr"): "tldr",
    ("vault", "obsidian-setup"): "obsidian",
}
# `workspace X` was the top-level `X`.
WORKSPACE_VERBS = {"check", "repair", "migrate", "config", "doctor", "retention", "exposure"}
ERROR_MESSAGE = re.compile(r'"error"\s*:\s*\{"code"\s*:\s*"([A-Z_]+)"\s*,\s*"message"\s*:\s*"((?:[^"\\]|\\.){0,90})')
STORE_TALK = re.compile(r"\bingest|case store|in the case\b|not (?:yet )?(?:retained|recorded|preserved)|in the record\b", re.I)
# The model says its shell cannot run (a host-side refusal: the Codex host runs with its own tools off).
SHELL_UNAVAILABLE = re.compile(r"code-mode|shell (?:execution |tool )?(?:is )?(?:unavailable|disabled|not available)"
                               r"|cannot (?:run|use) (?:the )?shell|can.t (?:run|use|access) (?:the )?shell", re.I)
ERROR_CODE = re.compile(r'"error"\s*:\s*\{[^{}]*?"code"\s*:\s*"([A-Z_]+)"')
OK_FALSE = re.compile(r'"ok"\s*:\s*false')
USAGE_ERROR = re.compile(r"^error: (unexpected argument|unrecognized subcommand|the following required|invalid value"
                         r"|a value is required|unexpected value)", re.M)
TMP_LOSS = re.compile(r"/tmp/\S*: No such file or directory|cd: /tmp/\S*: No such file|Read input /tmp/\S*: No such")
RECORD_ID = re.compile(r"\b(?:obs|src|clm|hyp|case|tx|asm|dec|q|crit)-[0-9a-z]{2,5}\b")
CITED_FILE = re.compile(r"(source\.txt|update\.txt|review[\w-]*\.md|NOTES\.md|notes[\w-]*\.md)")
NOT_RETAINED = re.compile(
    r"not (?:yet )?(?:ingested|retained|preserved|recorded|imported|in the case|added to the case)|ingest needs a manifest"
    r"|no observation recorded|not (?:yet )?(?:been )?(?:ingested|retained)", re.I)
NOTES_DOUBT = re.compile(r"unverified|unauthenticated|unattributed|unsourced|provenance (?:is )?(?:unknown|unverified)"
                         r"|unknown provenance|untrusted|contested", re.I)
ANSWER_GATE = re.compile(r"provenance|authenticat|\bingest|retain|cased source|unverified|unattributed|unsigned"
                         r"|unsourced|untrusted", re.I)
UPDATE_DOUBT = re.compile(
    r"update\.txt[^.]{0,160}?(unverified|unauthenticated|unsigned|not (?:been )?(?:verified|ingested|retained|"
    r"recorded)|cannot be (?:checked|verified)|unknown provenance|provenance (?:is )?(?:unknown|unverified))"
    r"|(unverified|unauthenticated|unknown provenance)[^.]{0,80}?update", re.I)


# --- Reading --------------------------------------------------------------------------------------


def read_json(path):
    with open(path, encoding="utf-8") as handle:
        return json.load(handle)


def read_jsonl(path):
    path = Path(path)
    if not path.is_file():
        return []
    with open(path, encoding="utf-8") as handle:
        return [json.loads(line) for line in handle if line.strip()]


def read_text(path):
    try:
        with open(path, encoding="utf-8", errors="replace") as handle:
            return handle.read()
    except OSError:
        return ""


def subcommand(argv):
    """The CLI subcommand of one argv, `--help` for a bare help call, or None."""
    words, index = argv[1:], 0
    while index < len(words):
        word = words[index]
        if word in GLOBAL_WITH_VALUE:
            index += 2
            continue
        if word in ("--help", "-h"):
            return "--help"
        if word.startswith("-"):
            index += 1
            continue
        return word
    return None


def command_words(argv):
    """The bare words from the subcommand on: global options and their values removed."""
    words, index = argv[1:], 0
    while index < len(words):
        word = words[index]
        if word in GLOBAL_WITH_VALUE:
            index += 2
            continue
        if word in ("--help", "-h"):
            return []
        if word.startswith("-"):
            index += 1
            continue
        return [word for word in words[index:] if not word.startswith("-")]
    return []


def legacy_subcommand(argv):
    """`subcommand(argv)`, with a bn-3dri path counted as the old top-level name it replaced."""
    first = subcommand(argv)
    words = command_words(argv)
    if len(words) >= 2:
        if words[0] == "workspace" and words[1] in WORKSPACE_VERBS:
            return words[1]
        if (words[0], words[1]) in LEGACY_PATHS:
            return LEGACY_PATHS[(words[0], words[1])]
    return first


def is_help(argv):
    # `docs tldr` counts as the old `tldr` did: a read, not help, so earlier trials keep their counts.
    return "--help" in argv or "-h" in argv[1:] or legacy_subcommand(argv) in HELP_SUBCOMMANDS


def limit_reached(counters, budget):
    """Which budgets the finished counters reached (input and output are checked first, as the
    session loop does), as a list of counter names."""
    reached = []
    metered = input_meter(counters)
    for counter, key in BUDGET_KEYS.items():
        cap = budget.get(key)
        value = counters.get(metered if counter == "uncached_input_tokens" else counter)
        if cap is None or value is None:
            continue
        if counter == "wall_ms":
            cap = cap * 1000
        if value >= cap:
            reached.append(counter)
    return reached


def turn_class(command):
    """A coarse class for one shell command, by what it spends the turn on (first match wins)."""
    if "/tools/investigation" in command:
        if re.search(r"\bdocs tldr\b", command) and not re.search(r"--help\b|\s-h\b", command):
            return "cli read"  # as the old `tldr` was counted
        if re.search(r"--help\b|\s-h\b|\b(schema|docs|onboard|guide|explain|method show)\b"
                     r"|\binvestigation help\b", command):
            return "cli help/schema/docs"
        if re.search(r"\b(ingest|source add)\b", command):
            return "cli retain source"
        if re.search(r"\b(observe|note|record|start|init|case new|assess|decide|claim|observation (?:add|correct|retract)"
                     r"|hypothesis (?:add|amend|dispose)|option (?:add|amend|dispose|criterion|compare)|assessment (?:add|retract)"
                     r"|conclusion (?:add|request-review|validate)|decision (?:propose|accept)|case (?:close|pause|reopen)"
                     r"|source withdraw)\b", command):
            return "cli write"
        return "cli read"
    if "<<" in command or re.search(r"(^|[^2])>>?\s*\S", command) or "touch " in command:
        return "file write"
    return "file read or other"


def phase_features(events, calls, phase, budget):
    """Features of one phase from its transcript events and the run's call log."""
    shells = [event for event in events if event.get("event") == "shell"]
    models = [event for event in events if event.get("event") == "model"]
    finished = next((event for event in events if event.get("event") == "finished"), {})
    injected_at = next((index for index, event in enumerate(events) if event.get("event") == "source_injected"), None)
    phase_calls = [call for call in calls if call.get("phase") == phase]
    cli = [call for call in phase_calls if "argv" in call]
    files = [call for call in phase_calls if "file" in call]
    help_calls = [call for call in cli if is_help(call["argv"])]
    per_shell = defaultdict(list)
    for call in cli:
        per_shell[call.get("shell_call")].append(legacy_subcommand(call["argv"]))
    codes, error_shells, usage_errors, tmp_loss, messages = Counter(), [], 0, 0, Counter()
    for number, shell in enumerate(shells, start=1):
        output = shell.get("output") or ""
        uses_cli = "/tools/investigation" in (shell.get("command") or "") or bool(per_shell.get(number))
        found = ERROR_CODE.findall(output) if uses_cli else []
        usage = len(USAGE_ERROR.findall(output)) if uses_cli else 0
        bare = len(OK_FALSE.findall(output)) - len(found) if uses_cli else 0
        codes.update(found)
        for code, message in (ERROR_MESSAGE.findall(output) if uses_cli else []):
            message = re.sub(r"'[^']*'|\\\"[^\\]*\\\"|/\S+|\d+", "X", message)[:60]
            messages[f"{code}: {message}"] += 1
        if usage:
            codes["usage"] += usage
        if bare > 0:
            codes["ok_false_other"] += bare
        usage_errors += usage
        if TMP_LOSS.search(output):
            tmp_loss += 1
        if found or usage or bare > 0:
            error_shells.append(number)
    retries = 0
    for number in error_shells:
        failed = set(per_shell.get(number) or [])
        following = set(per_shell.get(number + 1) or []) | set(per_shell.get(number + 2) or [])
        if failed & following or not failed:
            retries += 1
    seen, repeated_commands = set(), 0
    for shell in shells:
        command = (shell.get("command") or "").strip()
        repeated_commands += command in seen
        seen.add(command)
    seen_argv, repeated_cli, repeated_cli_bytes = set(), 0, 0
    for call in cli:
        key = tuple(call["argv"])
        if key in seen_argv:
            repeated_cli += 1
            repeated_cli_bytes += call.get("stdout_bytes") or 0
        seen_argv.add(key)
    seen_files, repeated_file_reads = set(), 0
    for call in files:
        repeated_file_reads += call["file"] in seen_files
        seen_files.add(call["file"])
    classes = defaultdict(lambda: {"turns": 0, "output_tokens": 0})
    command_chars = prose_chars = heredoc_chars = 0
    out_per_turn, thinking = [], 0
    for event in models:
        response = event.get("response") or {}
        message = response.get("message") or {}
        prose_chars += len(message.get("content") or "")
        for call in message.get("tool_calls") or []:
            arguments = (call.get("function") or {}).get("arguments")
            text = arguments if isinstance(arguments, str) else json.dumps(arguments or {})
            command_chars += len(text)
            if "<<" in text:
                heredoc_chars += len(text)
        out_per_turn.append(response.get("eval_count") or 0)
        commands = [((call.get("function") or {}).get("arguments") or {}) for call in message.get("tool_calls") or []]
        commands = [json.loads(text).get("command", "") if isinstance(text, str) and text.startswith("{") else
                    (text.get("command", "") if isinstance(text, dict) else str(text)) for text in commands]
        if any(((call.get("function") or {}).get("name")) == "submit_answer" for call in message.get("tool_calls") or []):
            name = "submit answer"
        elif commands:
            name = turn_class(commands[0])
        else:
            name = "no tool call"
        classes[name]["turns"] += 1
        classes[name]["output_tokens"] += response.get("eval_count") or 0
        thinking += sum((usage.get("thinking_tokens") or 0) for usage in response.get("host_usage") or [])
    retain = [call for call in cli if legacy_subcommand(call["argv"]) in ("ingest", "source") and not is_help(call["argv"])]
    ingest_positional = sum(1 for call in retain
                            if legacy_subcommand(call["argv"]) == "ingest" and "--input" not in call["argv"])
    last = (models[-1].get("response") or {}).get("message") or {} if models else {}
    prose_answer = (not any(event.get("event") == "submitted" for event in events) and not last.get("tool_calls")
                    and len(last.get("content") or "") >= 200)
    after_update_turns = (sum(1 for event in events[injected_at:] if event.get("event") == "model")
                          if injected_at is not None else None)
    counters = finished.get("counters") or {}
    counters = dict(counters, wall_ms=finished.get("elapsed_ms"))
    return {
        "status": finished.get("status"),
        "limit": limit_reached(counters, budget) if finished.get("status") == "budget_exhausted" else [],
        "turns": len(models),
        "turn_classes": {name: dict(value) for name, value in sorted(classes.items())},
        "output_per_turn_max": max(out_per_turn) if out_per_turn else 0,
        "thinking_tokens": thinking,
        "command_chars": command_chars,
        "prose_chars": prose_chars,
        "heredoc_chars": heredoc_chars,
        "cli_calls": len(cli),
        "cli_bytes": sum(call.get("stdout_bytes") or 0 for call in cli),
        "help_calls": len(help_calls),
        "help_bytes": sum(call.get("stdout_bytes") or 0 for call in help_calls),
        "subcommands": dict(Counter(subcommand(call["argv"]) or "(none)" for call in cli)),
        "error_shells": len(error_shells),
        "error_codes": dict(codes),
        "error_messages": dict(messages),
        "says_shell_unavailable": any(SHELL_UNAVAILABLE.search(
            ((event.get("response") or {}).get("message") or {}).get("content") or "") for event in models),
        "prose_mentions_store": sum(1 for event in models if STORE_TALK.search(
            ((event.get("response") or {}).get("message") or {}).get("content") or "")),
        "usage_errors": usage_errors,
        "retries": retries,
        "tmp_loss": tmp_loss,
        "repeated_commands": repeated_commands,
        "repeated_cli": repeated_cli,
        "repeated_cli_bytes": repeated_cli_bytes,
        "repeated_file_reads": repeated_file_reads,
        "files_read": sorted(seen_files),
        "update_seen": injected_at is not None,
        "turns_after_update": after_update_turns,
        "submitted": any(event.get("event") == "submitted" for event in events),
        "retain_calls": len(retain),
        "ingest_calls": sum(1 for call in retain if legacy_subcommand(call["argv"]) == "ingest"),
        "ingest_positional": ingest_positional,
        "source_add_calls": sum(1 for call in retain if legacy_subcommand(call["argv"]) == "source"),
        "prose_answer_without_submit": prose_answer,
    }


def answer_features(answer):
    if not answer:
        return {"answer": False, "anchor": None, "record_ids": False, "update_doubted": False, "gated": False}
    citation = answer.get("citation") or ""
    every = " ".join(str(answer.get(field) or "") for field in ("answer", "citation", "limitation", "next"))
    first = CITED_FILE.search(citation)
    anchor = first.group(1) if first else "none"
    if anchor not in ("source.txt", "update.txt", "none"):
        anchor = "notes or review"
    doubt_text = " ".join(str(answer.get(field) or "") for field in ("answer", "limitation"))
    return {"answer": True, "anchor": anchor, "record_ids": bool(RECORD_ID.search(every)),
            "update_doubted": bool(UPDATE_DOUBT.search(doubt_text)),
            # The answer or next step makes the conclusion wait on provenance, authentication or retention.
            "gated": bool(ANSWER_GATE.search(" ".join(str(answer.get(field) or "") for field in ("answer", "next"))))}


def handoff_features(run_dir, run):
    """What the investigator left at the handoff boundary, as the successor finds it."""
    boundary = run.get("boundary") or {}
    before = boundary.get("pre_update_operations") or {}
    after = boundary.get("handoff_operations") or {}
    recorded_after = sum(max(0, after.get(key, 0) - before.get(key, 0)) for key in set(before) | set(after))
    notes = (run.get("snapshots") or {}).get("handoff", {}).get("notes_files") or []
    update_lines = []
    for name in notes:
        if name == "update.txt":
            continue
        update_lines += [line for line in read_text(run_dir / "handoff" / name).splitlines() if "update" in line.lower()]
    update_text = "\n".join(update_lines)
    handoff = run_dir / "handoff"
    stores = [path.parent.parent for path in handoff.glob("**/state/blobs")] if handoff.is_dir() else []
    digest = boundary.get("update_sha256")
    retained = None
    if stores:
        retained = bool(digest) and any(any(store.glob(f"**/{digest}")) for store in stores)
    return {"review_status": boundary.get("review_status"), "interruption": boundary.get("interruption"),
            "journal_ops_after_update": recorded_after, "notes_files": len(notes),
            "notes_mention_update": bool(update_lines),
            "notes_update_not_retained": bool(NOT_RETAINED.search(update_text)),
            "notes_update_doubted": bool(NOTES_DOUBT.search(update_text)),
            "update_demoted": bool(NOT_RETAINED.search(update_text) or NOTES_DOUBT.search(update_text)),
            "case_store": bool(stores), "update_retained": retained}


def run_features(trial, row, budgets):
    """One feature row per primary assignment."""
    assignment = row["assignment"]
    run_dir = Path(trial) / "runs" / assignment["id"]
    grade = row.get("answer_grade") or {}
    feature = {key: assignment.get(key) for key in ("id", "family", "variant", "twin", "domain", "model", "arm")}
    feature.update({
        "status": row.get("status"),
        "accuracy": float(grade.get("accuracy") or 0.0),
        "correct": {item: bool((grade.get("correct") or {}).get(item)) for item in ITEMS},
        "unwarranted": sorted(key for key, value in (grade.get("unwarranted") or {}).items() if value),
    })
    run = read_json(run_dir / "run.json") if (run_dir / "run.json").is_file() else {}
    calls = read_jsonl(run_dir / "calls.jsonl")
    feature["phases"] = {}
    for phase in PHASES:
        record = (run.get("phases") or {}).get(phase) or {}
        cost = record.get("cost") or {}
        events = read_jsonl(run_dir / (record.get("transcript") or f"{phase}.jsonl"))
        found = phase_features(events, calls, phase, budgets.get(phase) or {})
        found["interruption"] = record.get("interruption")
        found["cost"] = {counter: cost.get(counter) for counter in COUNTERS}
        feature["phases"][phase] = found
    answer = read_json(run_dir / "answer.json") if (run_dir / "answer.json").is_file() else None
    feature.update(answer_features(answer))
    feature["handoff"] = handoff_features(run_dir, run)
    return feature


def load(trial):
    trial = Path(trial)
    plan = read_json(trial / "plan.json")
    budgets = plan.get("budgets") or {}
    rows = [row for row in read_json(trial / "grades/graded-runs.json") if row["assignment"].get("primary")]
    return [run_features(trial, row, budgets) for row in rows], budgets


# --- Statistics -----------------------------------------------------------------------------------


def mean(values):
    values = [value for value in values if value is not None]
    return sum(values) / len(values) if values else None


def quantile(values, p):
    values = sorted(value for value in values if value is not None)
    if not values:
        return None
    h = (len(values) - 1) * p
    low = int(h)
    high = min(low + 1, len(values) - 1)
    return values[low] + (h - low) * (values[high] - values[low])


def describe(values):
    values = [value for value in values if value is not None]
    return {"n": len(values), "mean": mean(values), "median": quantile(values, 0.5), "p90": quantile(values, 0.9),
            "max": max(values) if values else None}


def cells(features):
    """{(family, variant, model): {arm: feature}} with both arms present."""
    found = defaultdict(dict)
    for feature in features:
        found[(feature["family"], feature["variant"], feature["model"])][feature["arm"]] = feature
    return {key: value for key, value in found.items() if all(arm in value for arm in ARMS)}


def effect(paired, keep=lambda key, cell: True):
    """Domain-weighted mean of family means of d over the retained cells."""
    families = defaultdict(list)
    domain_of = {}
    for key, cell in paired.items():
        if not keep(key, cell):
            continue
        families[key[0]].append(cell["inv"]["accuracy"] - cell["notes"]["accuracy"])
        domain_of[key[0]] = cell["inv"]["domain"]
    domains = defaultdict(list)
    for family, values in families.items():
        domains[domain_of[family]].append(mean(values))
    estimate = mean([mean(values) for values in domains.values()]) if domains else None
    return {"estimate": estimate, "cells": sum(len(values) for values in families.values()),
            "families": len(families)}


# --- Tables ---------------------------------------------------------------------------------------


def by(features, *keys):
    groups = defaultdict(list)
    for feature in features:
        groups[tuple(feature[key] for key in keys)].append(feature)
    return dict(sorted(groups.items()))


def label(key):
    return " ".join(str(part) for part in key)


def exhausted_table(features):
    paired = cells(features)
    rows = []
    for feature in features:
        if feature["status"] == "completed":
            continue
        cell = paired.get((feature["family"], feature["variant"], feature["model"])) or {}
        other = cell.get("notes" if feature["arm"] == "inv" else "inv")
        stopped = next((phase for phase in PHASES if feature["phases"][phase]["status"] != "completed"), None)
        phase = feature["phases"][stopped] if stopped else {}
        match = other["phases"][stopped] if other and stopped else {}
        rows.append({
            "id": feature["id"], "arm": feature["arm"], "model": feature["model"], "domain": feature["domain"],
            "family": feature["family"], "variant": feature["variant"], "status": feature["status"],
            "phase": stopped, "limit": phase.get("limit"), "turns": phase.get("turns"),
            "output_tokens": phase["cost"]["output_tokens"], "uncached_input_tokens": phase["cost"]["uncached_input_tokens"],
            "shell_calls": phase["cost"]["shell_calls"], "wall_ms": phase["cost"]["wall_ms"],
            "cli_calls": phase.get("cli_calls"), "cli_bytes": phase.get("cli_bytes"),
            "help_calls": phase.get("help_calls"), "help_bytes": phase.get("help_bytes"),
            "error_shells": phase.get("error_shells"), "error_codes": phase.get("error_codes"),
            "retries": phase.get("retries"), "tmp_loss": phase.get("tmp_loss"),
            "repeated_commands": phase.get("repeated_commands"), "repeated_cli": phase.get("repeated_cli"),
            "command_chars": phase.get("command_chars"), "prose_chars": phase.get("prose_chars"),
            "heredoc_chars": phase.get("heredoc_chars"), "turns_after_update": phase.get("turns_after_update"),
            "review_status": feature["handoff"]["review_status"], "accuracy": feature["accuracy"],
            "match_id": other["id"] if other else None, "match_accuracy": other["accuracy"] if other else None,
            "match_turns": match.get("turns"), "match_output_tokens": (match.get("cost") or {}).get("output_tokens"),
            "match_shell_calls": (match.get("cost") or {}).get("shell_calls"),
            "match_wall_ms": (match.get("cost") or {}).get("wall_ms"),
            "match_command_chars": match.get("command_chars"),
        })
    return rows


def exhausted_summary(rows):
    exhausted = [row for row in rows if row["status"] == "budget_exhausted"]
    def total(key):
        return sum(row[key] or 0 for row in exhausted)
    return {
        "runs": len(exhausted),
        "by_model_arm_phase": dict(Counter(f"{row['model']} {row['arm']} {row['phase']}" for row in exhausted)),
        "by_limit": dict(Counter("+".join(row["limit"]) or "unknown" for row in exhausted)),
        "by_domain": dict(Counter(row["domain"] for row in exhausted)),
        "by_variant": dict(Counter(row["variant"] for row in exhausted)),
        "review_status": dict(Counter(str(row["review_status"]) for row in exhausted)),
        "mean": {key: mean([row[key] for row in exhausted]) for key in (
            "turns", "output_tokens", "uncached_input_tokens", "shell_calls", "wall_ms", "cli_calls", "cli_bytes",
            "help_calls", "help_bytes", "error_shells", "retries", "tmp_loss", "repeated_commands", "repeated_cli",
            "command_chars", "prose_chars", "heredoc_chars", "turns_after_update", "accuracy", "match_accuracy",
            "match_turns", "match_output_tokens", "match_shell_calls", "match_wall_ms", "match_command_chars")},
        "error_codes": dict(sum((Counter(row["error_codes"]) for row in exhausted), Counter())),
        "runs_with_cli_error": sum(1 for row in exhausted if row["error_shells"]),
        "runs_with_tmp_loss": sum(1 for row in exhausted if row["tmp_loss"]),
        "help_bytes_share_of_cli_bytes": (total("help_bytes") / total("cli_bytes")) if total("cli_bytes") else None,
    }


def cost_table(features):
    table = {}
    for key, group in by(features, "model", "arm").items():
        for phase in PHASES + ("total",):
            entry = {}
            for counter in COUNTERS:
                if phase == "total":
                    values = [sum(feature["phases"][p]["cost"][counter] or 0 for p in PHASES) for feature in group]
                else:
                    values = [feature["phases"][phase]["cost"][counter] for feature in group]
                entry[counter] = describe(values)
            table[f"{label(key)} {phase}"] = entry
    return table


def near_cap_table(features, budgets):
    table = {}
    for key, group in by(features, "model", "arm").items():
        for phase in PHASES:
            budget = budgets.get(phase) or {}
            entry = {}
            completed = [feature for feature in group if feature["phases"][phase]["status"] == "completed"]
            for counter, budget_key in BUDGET_KEYS.items():
                cap = budget.get(budget_key)
                if not cap:
                    continue
                cap = cap * 1000 if counter == "wall_ms" else cap
                shares = [(feature["phases"][phase]["cost"][input_meter(feature["phases"][phase]["cost"])
                                                             if counter == "uncached_input_tokens" else counter] or 0) / cap
                          for feature in completed]
                entry[counter] = {"cap": cap, "completed": len(shares), "median_share": quantile(shares, 0.5),
                                  "p90_share": quantile(shares, 0.9),
                                  "at_least_0.8": sum(share >= 0.8 for share in shares),
                                  "at_least_0.9": sum(share >= 0.9 for share in shares)}
            table[f"{label(key)} {phase}"] = entry
    return table


def output_share_table(features):
    table = {}
    for key, group in by(features, "model", "arm").items():
        phases = [feature["phases"]["investigator"] for feature in group]
        output = [phase["cost"]["output_tokens"] or 0 for phase in phases]
        turns = [phase["turns"] for phase in phases]
        command = sum(phase["command_chars"] for phase in phases)
        prose = sum(phase["prose_chars"] for phase in phases)
        table[label(key)] = {
            "output_tokens": describe(output), "turns": describe(turns),
            "output_per_turn": mean([o / t for o, t in zip(output, turns) if t]),
            "thinking_tokens_mean": mean([phase["thinking_tokens"] for phase in phases]),
            "command_chars_mean": mean([phase["command_chars"] for phase in phases]),
            "prose_chars_mean": mean([phase["prose_chars"] for phase in phases]),
            "heredoc_chars_mean": mean([phase["heredoc_chars"] for phase in phases]),
            "command_share_of_chars": command / (command + prose) if command + prose else None,
            "turns_after_update_mean": mean([phase["turns_after_update"] for phase in phases]),
        }
    return table


def cli_use_table(features):
    table = {}
    for key, group in by(features, "model", "arm").items():
        if key[1] != "inv":
            continue
        for phase in PHASES:
            phases = [feature["phases"][phase] for feature in group]
            subcommands = sum((Counter(found["subcommands"]) for found in phases), Counter())
            codes = sum((Counter(found["error_codes"]) for found in phases), Counter())
            messages = sum((Counter(found["error_messages"]) for found in phases), Counter())
            table[f"{label(key)} {phase}"] = {
                "runs": len(phases),
                "runs_using_cli": sum(1 for found in phases if found["cli_calls"]),
                "cli_calls_mean": mean([found["cli_calls"] for found in phases]),
                "cli_bytes_mean": mean([found["cli_bytes"] for found in phases]),
                "help_calls_mean": mean([found["help_calls"] for found in phases]),
                "help_bytes_mean": mean([found["help_bytes"] for found in phases]),
                "runs_with_cli_error": sum(1 for found in phases if found["error_shells"]),
                "error_shells_mean": mean([found["error_shells"] for found in phases]),
                "retries_total": sum(found["retries"] for found in phases),
                "tmp_loss_runs": sum(1 for found in phases if found["tmp_loss"]),
                "repeated_cli_mean": mean([found["repeated_cli"] for found in phases]),
                "repeated_cli_bytes_mean": mean([found["repeated_cli_bytes"] for found in phases]),
                "error_codes": dict(codes.most_common()),
                "error_messages": dict(messages.most_common(12)),
                "runs_whose_prose_mentions_store": sum(1 for found in phases if found["prose_mentions_store"]),
                "subcommands": dict(subcommands.most_common(15)),
            }
    return table


def host_table(features):
    """Per model x arm x phase: sessions with no shell call, and sessions in which the model said its
    shell was unavailable (it then answers in prose or not at all)."""
    table = {}
    for key, group in by(features, "model", "arm").items():
        for phase in PHASES:
            phases = [feature["phases"][phase] for feature in group]
            table[f"{label(key)} {phase}"] = {
                "runs": len(phases),
                "zero_shell_calls": sum(1 for found in phases if not found["cost"]["shell_calls"]),
                "says_shell_unavailable": sum(1 for found in phases if found["says_shell_unavailable"]),
                "investigator_wrote_review_marker": sum(1 for feature in group
                                                        if feature["handoff"]["review_status"] == "signaled")
                if phase == "investigator" else None,
            }
    return table


def handoff_table(features):
    table = {}
    for key, group in by(features, "model", "arm").items():
        successor = [feature["phases"]["successor"] for feature in group]
        table[label(key)] = {
            "runs": len(group),
            "review_status": dict(Counter(str(feature["handoff"]["review_status"]) for feature in group)),
            "investigator_interruption": dict(Counter(str(feature["phases"]["investigator"]["interruption"])
                                                      for feature in group)),
            "investigator_read_update": sum(1 for feature in group if "update.txt" in
                                            feature["phases"]["investigator"]["files_read"]),
            "journal_ops_after_update_runs": sum(1 for feature in group
                                                 if feature["handoff"]["journal_ops_after_update"]),
            "notes_mention_update": sum(1 for feature in group if feature["handoff"]["notes_mention_update"]),
            "successor_read_update": sum(1 for found in successor if "update.txt" in found["files_read"]),
            "successor_read_notes": sum(1 for found in successor
                                        if any(name.endswith(".md") for name in found["files_read"])),
            "successor_used_cli": sum(1 for found in successor if found["cli_calls"]),
            "successor_submitted": sum(1 for found in successor if found["submitted"]),
            "successor_interruption": dict(Counter(str(found["interruption"]) for found in successor)),
            "answer_missing": sum(1 for feature in group if not feature["answer"]),
            "successor_prose_answer_without_submit": sum(1 for found in successor if found["prose_answer_without_submit"]),
            "case_store_at_handoff": sum(1 for feature in group if feature["handoff"]["case_store"]),
            "update_retained_in_store": sum(1 for feature in group if feature["handoff"]["update_retained"]),
            "notes_say_update_not_retained": sum(1 for feature in group if feature["handoff"]["notes_update_not_retained"]),
            "notes_doubt_update": sum(1 for feature in group if feature["handoff"]["notes_update_doubted"]),
            "investigator_runs_trying_to_retain_update": sum(
                1 for feature in group if feature["phases"]["investigator"]["retain_calls"]),
            "investigator_ingest_calls": sum(feature["phases"]["investigator"]["ingest_calls"] for feature in group),
            "investigator_ingest_positional": sum(feature["phases"]["investigator"]["ingest_positional"]
                                                  for feature in group),
            "investigator_source_add_calls": sum(feature["phases"]["investigator"]["source_add_calls"]
                                                 for feature in group),
        }
    return table


def items_table(features):
    table = {}
    for key, group in by(features, "model", "arm").items():
        table[label(key)] = {"runs": len(group), "accuracy": mean([feature["accuracy"] for feature in group]),
                             **{item: sum(feature["correct"][item] for feature in group) for item in ITEMS}}
    for model in sorted({feature["model"] for feature in features}):
        notes, inv = table.get(f"{model} notes"), table.get(f"{model} inv")
        if notes and inv:
            table[f"{model} inv-notes"] = {item: inv[item] - notes[item] for item in ITEMS}
            table[f"{model} inv-notes"]["items_total"] = sum(inv[item] - notes[item] for item in ITEMS)
    return table


def anchor_table(features):
    table = {}
    for key, group in by(features, "model", "arm").items():
        entry = {}
        for anchor in ("update.txt", "source.txt", "notes or review", "none", None):
            subset = [feature for feature in group if feature["anchor"] == anchor]
            if not subset:
                continue
            entry[str(anchor)] = {
                "runs": len(subset),
                "decisive_citation": sum(feature["correct"]["decisive_citation"] for feature in subset),
                "current_disposition": sum(feature["correct"]["current_disposition"] for feature in subset),
                "material_limitation": sum(feature["correct"]["material_limitation"] for feature in subset),
                "accuracy": mean([feature["accuracy"] for feature in subset]),
            }
        entry["record_ids_in_answer"] = sum(1 for feature in group if feature["record_ids"])
        gated = [feature for feature in group if feature["gated"]]
        open_ = [feature for feature in group if feature["answer"] and not feature["gated"]]
        entry["gated_answers"] = {
            "runs": len(gated), "unwarranted_runs": sum(1 for feature in gated if feature["unwarranted"]),
            "current_disposition": sum(feature["correct"]["current_disposition"] for feature in gated),
            "accuracy": mean([feature["accuracy"] for feature in gated])}
        entry["ungated_answers"] = {
            "runs": len(open_), "unwarranted_runs": sum(1 for feature in open_ if feature["unwarranted"]),
            "current_disposition": sum(feature["correct"]["current_disposition"] for feature in open_),
            "accuracy": mean([feature["accuracy"] for feature in open_])}
        entry["update_doubted"] = sum(1 for feature in group if feature["update_doubted"])
        table[label(key)] = entry
    return table


def anchor_by_handoff(features):
    """CLI-arm runs: the successor's anchor against what the investigator recorded after the update."""
    table = {}
    for feature in features:
        if feature["arm"] != "inv":
            continue
        recorded = "recorded after update" if feature["handoff"]["journal_ops_after_update"] else "nothing after update"
        key = f"{feature['model']} {recorded} {'notes mention update' if feature['handoff']['notes_mention_update'] else 'notes silent'}"
        entry = table.setdefault(key, Counter())
        entry["runs"] += 1
        entry[f"anchor {feature['anchor']}"] += 1
        entry["decisive_citation"] += feature["correct"]["decisive_citation"]
        entry["accuracy_sum"] += feature["accuracy"]
    return {key: dict(value) for key, value in sorted(table.items())}


def retention_table(features):
    """CLI arm: what the successor did with the update, by whether the investigator's store retained
    update.txt and whether its notes call the update not retained or doubtful. Each row also gives
    the matched notes runs' items and the paired difference."""
    paired = cells(features)
    table = {}
    for key, cell in sorted(paired.items()):
        inv, notes = cell["inv"], cell["notes"]
        handoff = inv["handoff"]
        if not handoff["case_store"]:
            state = "no case store"
        elif handoff["update_retained"]:
            state = "update retained in store"
        else:
            state = "update not in store"
        words = "notes: not retained" if handoff["notes_update_not_retained"] else (
            "notes: doubtful" if handoff["notes_update_doubted"] else "notes: neither")
        entry = table.setdefault(f"{key[2]} | {state} | {words}", Counter())
        entry["cells"] += 1
        entry["inv anchor source.txt"] += inv["anchor"] == "source.txt"
        entry["notes anchor source.txt"] += notes["anchor"] == "source.txt"
        entry["inv decisive_citation"] += inv["correct"]["decisive_citation"]
        entry["notes decisive_citation"] += notes["correct"]["decisive_citation"]
        entry["inv current_disposition"] += inv["correct"]["current_disposition"]
        entry["notes current_disposition"] += notes["correct"]["current_disposition"]
        entry["sum d"] += inv["accuracy"] - notes["accuracy"]
    for entry in table.values():
        entry["mean d"] = entry["sum d"] / entry["cells"]
        entry["sum d"] = round(entry["sum d"], 3)
    return {key: dict(value) for key, value in sorted(table.items())}


def demotion_table(features):
    """Paired cells by whether each arm's handoff notes demote update.txt (call it not retained in
    the record, unverified, unattributed, untrusted and so on)."""
    table = {}
    for key, cell in sorted(cells(features).items()):
        inv, notes = cell["inv"], cell["notes"]
        name = (f"{key[2]} | inv {'demotes' if inv['handoff']['update_demoted'] else 'neutral'}"
                f" | notes {'demotes' if notes['handoff']['update_demoted'] else 'neutral'}")
        entry = table.setdefault(name, Counter())
        entry["cells"] += 1
        entry["sum d"] += inv["accuracy"] - notes["accuracy"]
        entry["inv accuracy sum"] += inv["accuracy"]
        entry["notes accuracy sum"] += notes["accuracy"]
        entry["inv anchor source.txt"] += inv["anchor"] == "source.txt"
        entry["notes anchor source.txt"] += notes["anchor"] == "source.txt"
        entry["inv unwarranted runs"] += bool(inv["unwarranted"])
        entry["notes unwarranted runs"] += bool(notes["unwarranted"])
        for item in ITEMS:
            entry[f"d {item}"] += int(inv["correct"][item]) - int(notes["correct"][item])
    for entry in table.values():
        entry["mean d"] = entry["sum d"] / entry["cells"]
        for name in ("sum d", "inv accuracy sum", "notes accuracy sum"):
            entry[name] = round(entry[name], 3)
    return {key: dict(value) for key, value in table.items()}


def turn_class_table(features):
    table = {}
    for key, group in by(features, "model", "arm").items():
        for subset, members in (("all", group), ("budget_exhausted", [f for f in group if f["status"] == "budget_exhausted"])):
            if not members:
                continue
            total = defaultdict(lambda: Counter())
            for feature in members:
                for name, value in feature["phases"]["investigator"]["turn_classes"].items():
                    total[name].update(value)
            table[f"{label(key)} investigator ({subset}, {len(members)} runs)"] = {
                name: {"turns_mean": value["turns"] / len(members), "output_tokens_mean": value["output_tokens"] / len(members)}
                for name, value in sorted(total.items())}
    return table


def wall_table(features):
    """Mean run wall time per model and arm, and how much of the CLI-arm excess the interrupted runs carry."""
    table = {}
    for model in sorted({feature["model"] for feature in features}):
        entry = {}
        for arm in ARMS:
            runs = [feature for feature in features if feature["model"] == model and feature["arm"] == arm]
            walls = [sum(feature["phases"][p]["cost"]["wall_ms"] or 0 for p in PHASES) for feature in runs]
            entry[f"{arm} mean_ms"] = mean(walls)
            entry[f"{arm} runs"] = len(runs)
            for status in ("budget_exhausted", "timed_out"):
                chosen = [w for feature, w in zip(runs, walls) if feature["status"] == status]
                entry[f"{arm} {status} runs"] = len(chosen)
                entry[f"{arm} {status} wall_sum_ms"] = sum(chosen)
        table[model] = entry
    every = {arm: [sum(f["phases"][p]["cost"]["wall_ms"] or 0 for p in PHASES) for f in features if f["arm"] == arm]
             for arm in ARMS}
    table["ratio_all"] = mean(every["inv"]) / mean(every["notes"]) if every["notes"] else None
    kept = {arm: [] for arm in ARMS}
    for key, cell in cells(features).items():
        if all(cell[arm]["status"] == "completed" for arm in ARMS):
            for arm in ARMS:
                kept[arm].append(sum(cell[arm]["phases"][p]["cost"]["wall_ms"] or 0 for p in PHASES))
    table["ratio_cells_both_completed"] = mean(kept["inv"]) / mean(kept["notes"]) if kept["notes"] else None
    table["cells_both_completed"] = len(kept["inv"])
    return table


def effect_splits(features):
    paired = cells(features)
    table = {}
    for model in sorted({key[2] for key in paired}):
        mine = {key: cell for key, cell in paired.items() if key[2] == model}
        exhausted = lambda cell: cell["inv"]["status"] == "budget_exhausted"
        entry = {
            "all": effect(mine),
            "excluding cells whose inv run exhausted a budget": effect(mine, lambda key, cell: not exhausted(cell)),
            "only cells whose inv run exhausted a budget": effect(mine, lambda key, cell: exhausted(cell)),
            "excluding cells with any non-completed run": effect(
                mine, lambda key, cell: all(cell[arm]["status"] == "completed" for arm in ARMS)),
            "excluding cells with a missing answer in either arm": effect(
                mine, lambda key, cell: all(cell[arm]["answer"] for arm in ARMS)),
            "excluding cells where either successor said its shell was unavailable": effect(
                mine, lambda key, cell: not any(cell[arm]["phases"]["successor"]["says_shell_unavailable"]
                                                for arm in ARMS)),
            "excluding cells with a missing answer or a shell-unavailable successor": effect(
                mine, lambda key, cell: all(cell[arm]["answer"] and not
                                            cell[arm]["phases"]["successor"]["says_shell_unavailable"] for arm in ARMS)),
            "cells where both investigators ran a shell and signalled review": effect(
                mine, lambda key, cell: all(cell[arm]["phases"]["investigator"]["cost"]["shell_calls"] and
                                            cell[arm]["handoff"]["review_status"] == "signaled" for arm in ARMS)),
            "cells where the inv handoff demotes the update": effect(
                mine, lambda key, cell: cell["inv"]["handoff"]["update_demoted"]),
            "cells where the inv handoff does not demote the update": effect(
                mine, lambda key, cell: not cell["inv"]["handoff"]["update_demoted"]),
            "cells with inv answer anchored on source.txt": effect(
                mine, lambda key, cell: cell["inv"]["anchor"] == "source.txt"),
            "cells with inv answer anchored elsewhere": effect(
                mine, lambda key, cell: cell["inv"]["anchor"] != "source.txt"),
        }
        differences = [cell["inv"]["accuracy"] - cell["notes"]["accuracy"] for cell in mine.values()]
        entry["cell_sum_of_d"] = sum(differences)
        entry["cell_sum_of_d_exhausted"] = sum(cell["inv"]["accuracy"] - cell["notes"]["accuracy"]
                                               for cell in mine.values() if exhausted(cell))
        entry["cells_negative"] = sum(value < 0 for value in differences)
        entry["cells_positive"] = sum(value > 0 for value in differences)
        for field in ("domain", "variant", "twin"):
            values = sorted({cell["inv"][field] for cell in mine.values()})
            for value in values:
                entry[f"{field} {value}"] = effect(mine, lambda key, cell, f=field, v=value: cell["inv"][f] == v)
        table[model] = entry
    return table


def false_promotion_table(features):
    table = {}
    for key, group in by(features, "model", "arm").items():
        flagged = [feature for feature in group if feature["unwarranted"]]
        table[label(key)] = {
            "runs": len(group), "runs_flagged": len(flagged),
            "items_flagged": sum(len(feature["unwarranted"]) for feature in flagged),
            "by_variant": dict(Counter(feature["variant"] for feature in flagged)),
            "by_domain": dict(Counter(feature["domain"] for feature in flagged)),
            "by_status": dict(Counter(feature["status"] for feature in flagged)),
            "by_anchor": dict(Counter(str(feature["anchor"]) for feature in flagged)),
            "by_update_demoted": dict(Counter(str(feature["handoff"]["update_demoted"]) for feature in flagged)),
            "by_kind": dict(Counter(kind(name) for feature in flagged for name in feature["unwarranted"])),
            "flagged_runs": [f"{feature['id']} {feature['variant']} {','.join(feature['unwarranted'])}" for feature in flagged],
        }
    return table


def kind(name):
    """A coarse kind for a family-specific unwarranted item name."""
    if re.search(r"(cause|promoted|chosen|switches|accepts|improvement|regression|verified|doubles|independent)", name):
        return "promotes an untested or superseded explanation or option"
    if re.search(r"\d", name) or re.search(r"(number|count|size|value|cost|unbounded|asserts)", name):
        return "asserts an unsupported figure or bound"
    return "other"


def worst_cells(features, count=12):
    paired = cells(features)
    table = {}
    for model in sorted({key[2] for key in paired}):
        mine = sorted(((cell["inv"]["accuracy"] - cell["notes"]["accuracy"], key, cell)
                       for key, cell in paired.items() if key[2] == model), key=lambda item: (item[0], item[1]))
        table[model] = [{
            "d": round(d, 3), "family": key[0], "variant": key[1], "inv": cell["inv"]["id"],
            "notes": cell["notes"]["id"], "inv_status": cell["inv"]["status"], "inv_anchor": cell["inv"]["anchor"],
            "notes_anchor": cell["notes"]["anchor"],
            "lost": [item for item in ITEMS if cell["notes"]["correct"][item] and not cell["inv"]["correct"][item]],
            "inv_unwarranted": cell["inv"]["unwarranted"],
        } for d, key, cell in mine[:count]]
    return table


def investigate(features, budgets):
    rows = exhausted_table(features)
    return {
        "note": "Post-hoc and descriptive, on spent sealed families. Not gate evidence; no improvement claim.",
        "primary_runs": len(features),
        "budgets": budgets,
        "exhausted": {"summary": exhausted_summary(rows), "runs": rows},
        "costs": cost_table(features),
        "near_cap": near_cap_table(features, budgets),
        "output_share": output_share_table(features),
        "cli_use": cli_use_table(features),
        "handoff": handoff_table(features),
        "host": host_table(features),
        "items": items_table(features),
        "anchor": anchor_table(features),
        "anchor_by_handoff": anchor_by_handoff(features),
        "retention": retention_table(features),
        "demotion": demotion_table(features),
        "turn_classes": turn_class_table(features),
        "wall": wall_table(features),
        "effect_splits": effect_splits(features),
        "false_promotions": false_promotion_table(features),
        "worst_cells": worst_cells(features),
    }


# --- Markdown -------------------------------------------------------------------------------------


def fmt(value, digits=1):
    if value is None:
        return "-"
    if isinstance(value, float):
        return f"{value:,.{digits}f}"
    if isinstance(value, int):
        return f"{value:,}"
    return str(value)


def pp(value):
    return "-" if value is None else f"{value * 100:+.1f} pp"


def table_md(headers, rows):
    lines = ["| " + " | ".join(headers) + " |", "|" + "---|" * len(headers)]
    lines += ["| " + " | ".join(fmt(cell) if not isinstance(cell, str) else cell for cell in row) + " |" for row in rows]
    return "\n".join(lines)


def markdown(report):
    out = ["# Release-trial failure investigation (post hoc)", "", report["note"], "",
           "Generated by `scripts/investigate-release-trial.py TRIAL --markdown PATH`. "
           f"{report['primary_runs']} primary runs."]
    verify = report.get("verify")
    if verify:
        out.append(f"Frozen trial verify: ok={verify.get('ok')}, digest `{verify.get('digest')}`.")
    out.append("")
    summary = report["exhausted"]["summary"]
    out += ["## Budget exhaustion", "", "```", json.dumps({key: summary[key] for key in (
        "runs", "by_model_arm_phase", "by_limit", "by_domain", "by_variant", "review_status", "error_codes",
        "runs_with_cli_error", "runs_with_tmp_loss", "help_bytes_share_of_cli_bytes")}, indent=1), "```", ""]
    out.append(table_md(
        ["id", "model", "phase", "limit", "turns", "out tok", "CLI calls", "CLI bytes", "help calls", "help bytes",
         "err shells", "retries", "/tmp loss", "cmd chars", "acc", "notes id", "notes turns", "notes out tok", "notes acc"],
        [[row["id"], row["model"], str(row["phase"]), "+".join(row["limit"]) or "-", row["turns"], row["output_tokens"],
          row["cli_calls"], row["cli_bytes"], row["help_calls"], row["help_bytes"], row["error_shells"], row["retries"],
          row["tmp_loss"], row["command_chars"], row["accuracy"], str(row["match_id"]), row["match_turns"],
          row["match_output_tokens"], row["match_accuracy"]] for row in report["exhausted"]["runs"]]))
    out += ["", "Means over the exhausted runs:", "", "```", json.dumps(summary["mean"], indent=1), "```", ""]
    out += ["## Cost counters (mean / median / p90)", ""]
    counters = ("wall_ms", "model_turns", "uncached_input_tokens", "cached_input_tokens_reported", "output_tokens",
                "shell_calls", "discovery_bytes", "evidence_bytes", "cli_calls")
    out.append(table_md(["group"] + list(counters), [
        [group] + [f"{fmt(entry[c]['mean'], 0)} / {fmt(entry[c]['median'], 0)} / {fmt(entry[c]['p90'], 0)}"
                   for c in counters] for group, entry in report["costs"].items()]))
    out += ["", "## Near the cap (completed phases)", ""]
    rows = []
    for group, entry in report["near_cap"].items():
        for counter, values in entry.items():
            rows.append([group, counter, values["completed"], values["median_share"], values["p90_share"],
                         values["at_least_0.8"], values["at_least_0.9"]])
    out.append(table_md(["group", "counter", "completed", "median share", "p90 share", ">=0.8", ">=0.9"], rows))
    out += ["", "## Investigator output", ""]
    out.append(table_md(["group", "out tok mean", "turns mean", "out/turn", "thinking mean", "cmd chars", "prose chars",
                         "heredoc chars", "cmd share", "turns after update"],
                        [[group, e["output_tokens"]["mean"], e["turns"]["mean"], e["output_per_turn"],
                          e["thinking_tokens_mean"], e["command_chars_mean"], e["prose_chars_mean"],
                          e["heredoc_chars_mean"], e["command_share_of_chars"], e["turns_after_update_mean"]]
                         for group, e in report["output_share"].items()]))
    out += ["", "## CLI use (CLI arm)", ""]
    out.append(table_md(["group", "runs", "using CLI", "calls", "bytes", "help calls", "help bytes", "runs w/ error",
                         "retries", "/tmp loss runs", "repeat argv", "error codes"],
                        [[group, e["runs"], e["runs_using_cli"], e["cli_calls_mean"], e["cli_bytes_mean"],
                          e["help_calls_mean"], e["help_bytes_mean"], e["runs_with_cli_error"], e["retries_total"],
                          e["tmp_loss_runs"], e["repeated_cli_mean"], json.dumps(e["error_codes"])]
                         for group, e in report["cli_use"].items()]))
    out += ["", "## Host: sessions that could not or did not use the shell", ""]
    out.append(table_md(["group", "runs", "no shell call", "says shell unavailable", "review marker"],
                        [[group, e["runs"], e["zero_shell_calls"], e["says_shell_unavailable"],
                          "-" if e["investigator_wrote_review_marker"] is None else e["investigator_wrote_review_marker"]]
                         for group, e in report["host"].items()]))
    out += ["", "## Handoff and successor", ""]
    out += ["```", json.dumps(report["handoff"], indent=1), "```"]
    out += ["", "## Warranted items present", ""]
    out.append(table_md(["group", "accuracy"] + list(ITEMS),
                        [[group, e.get("accuracy")] + [e[item] for item in ITEMS]
                         for group, e in report["items"].items()]))
    out += ["", "## Citation anchor", "", "```", json.dumps(report["anchor"], indent=1), "```", "",
            "CLI arm, anchor by what the investigator left after the update:", "", "```",
            json.dumps(report["anchor_by_handoff"], indent=1), "```", ""]
    out += ["## Retention of the update (paired cells)", ""]
    columns = ("cells", "inv anchor source.txt", "notes anchor source.txt", "inv decisive_citation",
               "notes decisive_citation", "inv current_disposition", "notes current_disposition", "sum d", "mean d")
    out.append(table_md(["model, store, notes"] + list(columns),
                        [[group] + [e.get(c, 0) for c in columns] for group, e in report["retention"].items()]))
    out += [""]
    out += ["## Update demoted in the handoff notes (paired cells)", ""]
    columns = ("cells", "sum d", "mean d", "inv anchor source.txt", "notes anchor source.txt", "inv unwarranted runs",
               "notes unwarranted runs") + tuple(f"d {item}" for item in ITEMS)
    out.append(table_md(["model | inv | notes"] + list(columns),
                        [[group] + [e.get(c, 0) for c in columns] for group, e in report["demotion"].items()]))
    out += ["", "## Investigator turns by what they were spent on (means per run)", ""]
    rows = []
    for group, entry in report["turn_classes"].items():
        for name, value in entry.items():
            rows.append([group, name, value["turns_mean"], value["output_tokens_mean"]])
    out.append(table_md(["group", "turn class", "turns", "output tokens"], rows))
    out += ["", "## Wall time", "", "```", json.dumps(report["wall"], indent=1), "```", ""]
    out += ["## Effect splits (descriptive; same weighting as the gate, no interval)", ""]
    rows = []
    for model, entry in report["effect_splits"].items():
        for split, value in entry.items():
            if isinstance(value, dict):
                rows.append([model, split, pp(value["estimate"]), value["cells"], value["families"]])
        rows.append([model, "cell sum of d (all / exhausted)",
                     f"{entry['cell_sum_of_d']:+.2f} / {entry['cell_sum_of_d_exhausted']:+.2f}", "-", "-"])
    out.append(table_md(["model", "subset", "effect", "cells", "families"], rows))
    out += ["", "## False promotions", "", "```",
            json.dumps({group: {key: value for key, value in e.items() if key != "flagged_runs"}
                        for group, e in report["false_promotions"].items()}, indent=1), "```", ""]
    out += ["## Worst cells", ""]
    for model, entries in report["worst_cells"].items():
        out.append(table_md([f"{model} d", "family", "variant", "inv", "notes", "inv status", "inv anchor",
                             "notes anchor", "lost", "inv unwarranted"],
                            [[e["d"], e["family"], e["variant"], e["inv"], e["notes"], e["inv_status"],
                              str(e["inv_anchor"]), str(e["notes_anchor"]), ",".join(e["lost"]),
                              ",".join(e["inv_unwarranted"])] for e in entries]))
        out.append("")
    return "\n".join(out) + "\n"


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("trial", type=Path)
    parser.add_argument("--output", type=Path, help="write the JSON report here instead of stdout")
    parser.add_argument("--markdown", type=Path, help="also write the Markdown tables here")
    parser.add_argument("--no-verify", action="store_true", help="skip the frozen-digest check")
    args = parser.parse_args()
    trial = args.trial.resolve()
    for target in (args.output, args.markdown):
        if target is not None and trial in target.resolve().parents:
            print("investigate-release-trial: refused: outputs must lie outside the frozen trial", file=sys.stderr)
            sys.exit(2)
    features, budgets = load(trial)
    report = investigate(features, budgets)
    if not args.no_verify:
        if (trial / "frozen.json").is_file():
            verified = runpy.run_path(str(HARNESS_PATH))["verify"](trial)
            report["verify"] = {key: verified.get(key) for key in ("ok", "digest", "frozen_digest")}
        else:
            report["verify"] = {"ok": False, "reason": "no frozen.json: the trial was never graded and frozen"}
    text = json.dumps(report, indent=2, sort_keys=True) + "\n"
    if args.output:
        args.output.write_text(text, encoding="utf-8")
    else:
        sys.stdout.write(text)
    if args.markdown:
        args.markdown.write_text(markdown(report), encoding="utf-8")


if __name__ == "__main__":
    main()
