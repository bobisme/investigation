#!/usr/bin/env python3
"""Release-trial harness (W14.05, plan §20.5): plan, run, grade and freeze the paired trial.

  plan      freeze the binary, inputs, budgets, prompts, backend and a seeded, counterbalanced schedule
  run       run planned assignments; every run writes transcripts, an answer, workspace snapshots,
            a call log and a cost record
  read-trace run the independently randomized readers for report-traceability plans
  grade     blind and grade answers, grade task mechanics, reconcile, then freeze every record
  verify    check that a frozen trial is unchanged
  dry-run   plan, run and grade the development dry-run set with the offline stub participant
  self-test unit checks plus a dry run (crates/investigation-cli/tests/release_trial.rs)

Task types: `family` (base scenarios 1-4 in four domains, original and twin), `lookup`
(skip-the-tool), and `task-5` to `task-10`. Arms: `notes` (Markdown and ordinary tools) and `inv`
(the same plus the frozen binary). The record format is in training/release-trial/protocol.md and
training/release-trial/run-record.schema.json.

The harness never runs a model on its own. A backend is chosen at plan time: `stub` (offline,
deterministic, dry runs only), `command` (an operator-supplied adapter that speaks the JSON
protocol in the protocol document) or `local` (the A-gate pilot's local endpoint).
"""

import argparse
from collections import Counter
from concurrent.futures import ThreadPoolExecutor
import copy
from datetime import datetime, timezone
import hashlib
import json
import os
from pathlib import Path
import platform
import random
import re
import runpy
import shlex
import shutil
import socketserver
import stat
import subprocess
import sys
import tempfile
import traceback
import threading
import time
import types
import uuid


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "fixtures"
REGISTRY = FIXTURES / "family-registry.json"
DRY_RUN = ROOT / "training/release-trial/dry-run"
# Development sets: a manifest and keys/ under training/release-trial/<name>, sources registered in the
# development split. `dry-run` is plumbing only. `spent-038d6b1f` holds the families, lookups and task
# 5-10 instances spent by the sealed trial of RC 0.1.0-038d6b1f (bn-c6f2), for iteration with automatic
# grading; it can never be gate evidence, and its reserve is left out unless --include-reserve is given.
DEV_SETS = {"dry-run": DRY_RUN, "spent-038d6b1f": ROOT / "training/release-trial/spent-038d6b1f"}
RELEASE_FAMILIES = ROOT / "training/release/families"
SEALED_MANIFEST = RELEASE_FAMILIES / "manifest.json"
# Later sealed family sets (W14.01b, bn-3m9z): `plan --family-set s2` reads
# training/release/families/sets/s2/manifest.json and checks the opened s2 bundle against the s2
# registrations only. The set's naming, registry filter and preregistered counts come from the seal tool.
SEAL_TOOL = ROOT / "scripts/seal-release-families.py"
# A later set holds families only. The lookups and task 5-10 instances stay with the first set, which is
# spent; their plain copies are development set spent-038d6b1f. An s2 plan refuses them unless
# --spent-diagnostics adds those copies as labelled, non-primary diagnostics.
SPENT_DIAGNOSTICS = "spent-038d6b1f"
DIAGNOSTIC_LABEL = ("DIAGNOSTIC: spent first-set material (development set spent-038d6b1f), "
                    "not part of the primary comparison")
PREREGISTRATION = ROOT / "docs/release-trial.md"
TASK_SPEC_8_10 = ROOT / "training/trial-tasks/tasks-8-10/tasks-8-10.json"
RUNNER = runpy.run_path(str(ROOT / "scripts/run-a-gate.py"))
GRADER = runpy.run_path(str(ROOT / "scripts/grade-a-gate.py"))
COST = runpy.run_path(str(ROOT / "scripts/a-gate-cost.py"))
FIXTURE = runpy.run_path(str(ROOT / "scripts/check-fixture-families.py"))
TT = runpy.run_path(str(ROOT / "scripts/trial-tasks.py"))
FINISH_GRADER = runpy.run_path(str(ROOT / "scripts/grade-finish-report.py"))
TT810 = runpy.run_path(str(ROOT / "scripts/trial-tasks-8-10.py"))
TRACE = runpy.run_path(str(ROOT / "scripts/trace_runner.py"))
TRIAL_TASK_NUMBERS = ("5", "6", "7", "8", "9", "10")
TRIAL_TASK_ROOTS = ("source_root", "key_root")

PLAN_SCHEMA = "inv.release-trial-plan.v1"
RUN_SCHEMA = "inv.release-trial-run.v1"
FROZEN_SCHEMA = "inv.release-trial-frozen.v1"
TASK_TYPES = ("family", "lookup", "task-5", "task-6", "task-7", "task-8", "task-9", "task-10")
# The development-only finishing tasks (bn-3oq3, bn-2ode: `plan --finish`, `--finish-solo`) are not
# trial task types.
FINISH_TASKS = ("finish", "finish-solo")
SUBSET_TASK_TYPES = (*TASK_TYPES, *FINISH_TASKS)
ARMS = ("notes", "inv")
# Conditions outside the primary comparison. Each adds single-arm `inv` assignments flagged
# primary: false. W13.06 (MCP) adds its profiles here once that frontend exists.
SECONDARY = {"docs": "The investigator and successor prompts also carry the binary's own agent instructions "
                     "(`investigation docs agents`), as a host loads AGENTS.md (W17.03 docs arm)."}
DOCS_CONTEXT = "\n\nThe repository's AGENTS.md contains these instructions:\n\n{page}"
# Budget sets (bn-1il0). `pilot` is the local-GPU pilot's: output caps of 14,000 and 6,000 tokens per
# phase and 2,048 per reply, which sealed trial 038d6b1f used. A run that reached an output cap left no
# answer and scored 0, so a difference in cost became a difference in accuracy. `ceilings-2026-11-29`
# (owner decision 2026-11-29) keeps the pilot's time, shell-call and input budgets and raises output to
# safety ceilings, with no per-reply cap; cost is reported as its own outcome. A development plan uses
# DEVELOPMENT_BUDGET_SET unless --budget-set names another; a sealed plan must name its set, so a
# preregistration chooses it on purpose. The plan records the set's name, budgets and per-reply cap, and
# a trial planned earlier keeps what it pinned (a plan without `per_reply_output_cap` used 2,048).
# `ceilings-2026-11-30` (owner decision 2026-11-30, bn-1izv) is ceilings-2026-11-29 with the time limits
# and shell-call limits raised to safety limits too: 600 s and 300 s, 80 and 40 shell calls. Without the
# output cap, the 210 s limit became the cap that bound, and a timed-out run also scores 0; with 600 s
# the 28-call limit would bind next (haiku CLI investigators reached 26). The per-call limits (12 s,
# 12,000 bytes) and the input budgets are unchanged: no phase came within 80% of an input budget. Cost
# is judged by the wall-time ratio and the cost table.
PILOT_PER_REPLY_OUTPUT_CAP = 2048
BUDGET_SETS = {
    "pilot": {"budgets": copy.deepcopy(RUNNER["BUDGETS"]), "per_reply_output_cap": PILOT_PER_REPLY_OUTPUT_CAP},
    "ceilings-2026-11-29": {"budgets": {
        "investigator": dict(RUNNER["BUDGETS"]["investigator"], output_tokens=64_000),
        "successor": dict(RUNNER["BUDGETS"]["successor"], output_tokens=24_000)}, "per_reply_output_cap": None},
    "ceilings-2026-11-30": {"budgets": {
        "investigator": dict(RUNNER["BUDGETS"]["investigator"], output_tokens=64_000, seconds=600, tool_calls=80),
        "successor": dict(RUNNER["BUDGETS"]["successor"], output_tokens=24_000, seconds=300, tool_calls=40)},
        "per_reply_output_cap": None},
}
DEVELOPMENT_BUDGET_SET = "ceilings-2026-11-30"
BUDGETS = BUDGET_SETS[DEVELOPMENT_BUDGET_SET]["budgets"]


def budget_set_of(split, name):
    """The plan's budget set: named, or the development default; a sealed plan must name one."""
    if name is None:
        if split == "sealed":
            raise HarnessError(f"a sealed plan must name its budget set (--budget-set {' or '.join(BUDGET_SETS)}); "
                               "the preregistration chooses it")
        name = DEVELOPMENT_BUDGET_SET
    if name not in BUDGET_SETS:
        raise HarnessError(f"unknown budget set {name!r}; known: {', '.join(BUDGET_SETS)}")
    return name, copy.deepcopy(BUDGET_SETS[name])
ROLE_BUDGET = {"investigator": "investigator", "successor": "successor", "reviewer": "investigator",
               "reviser": "investigator", "rereviewer": "investigator", "closer": "investigator"}
INFERENCE = dict(RUNNER["INFERENCE"])
SYSTEM = RUNNER["SYSTEM"]
INVESTIGATE = RUNNER["INVESTIGATE"]
RESUME = RUNNER["RESUME"]
# Tasks 5-7 say "then give your answer"; both arms get the same four-field format.
ANSWER_FORMAT = """Use submit_answer with four nonempty fields:
  "answer": the current answer or choice, its disposition, and any change since review,
  "citation": the decisive source filename and exact line, selector, or distinctive quotation,
  "limitation": the strongest remaining limitation,
  "next": the next observation and what result would change your answer or choice.
Use a source citation that an independent reader can find in the original bytes."""
# The finishing tasks (development only) on a family's original variant, after the same investigator:
# - finish (bn-2ode, bn-1j6s), the dogfood's review loop: the investigator ends by committing an answer
#   in its arm's medium (a candidate conclusion in review; an Answer section at the top of NOTES.md); a
#   fresh independent reviewer reviews it; a reviser amends the answer and answers the review; the same
#   reviewer (a fresh session given its earlier review, the same actor) re-reviews it; a closer finishes;
# - finish-solo (bn-3oq3): the closer alone, with no reviewer.
# Every closer hands over its report, Draft or Final (bn-1j6s). The CLI arm writes the report itself
# (bn-3dv5, ADR 0035): `report draft` gives the material, the closer writes it in its own words, `report
# check` passes it, `report submit` records it, and `export --kind web` writes the full case beside it;
# the check refuses Final for a case that is not final. Before bn-3dv5 it exported the generated
# case-report. The notes arm writes a report from its notes, so one rule-based grader
# (scripts/grade-finish-report.py) reads both.
FINISH = """You are the fresh successor. Work from the files in this directory. Bring the work to a report
that an unfamiliar reader can check on its own: the answer the evidence now warrants, each piece of
decisive evidence cited by source filename and line with its exact quoted text, and each rival
explanation with what ruled it out. {review}{report} Hand over the report in any case: mark it Final only
if the work is final; otherwise mark it Draft and say what is left. When the report is written, create
an empty file named done.ready.
Finish the case and export its report."""
FINISH_REVIEWED = {
    "inv": ("An independent reviewer reviewed the answer, the answer was amended, and the reviewer reviewed it "
            "again; the reviews are recorded in the case. Address them. "),
    "notes": ("An independent reviewer reviewed the answer, the answer was amended, and the reviewer reviewed it "
              "again; the reviews are in /work/REVIEW.md. Address each of their points. "),
}
FINISH_REPORT = {
    "inv": ("Keep the case in the investigation tool at /tools/investigation. First finish the case: run "
            "`investigation next` and follow it until the case closes, or until only steps that someone "
            "else must take remain. Then write the report yourself "
            "in /work/report: run `mkdir -p /work/report` and `investigation report draft > "
            "/work/report/report.md`, which gives the material from the case, then write each "
            "`<!-- write: ... -->` slot in your own words. Each `~~~material` block holds notes to choose "
            "from, not text: move out only the quote that makes each point, as it is, with its citation line "
            "right above it, and delete the block. Run "
            "`investigation report check /work/report/report.md` and fix each problem it names until it "
            "passes; it allows Final only when the case is final. Then record the report with "
            "`investigation report submit /work/report/report.md`, and write the full case beside it with "
            "`investigation export --kind web --audience internal --out /work/report/case`."),
    "notes": ("Write the report from your notes to /work/report.md. Open it with a line that reads **Final.** "
              "when the work is final, or **Draft.** and the steps left when it is not, and use the headings "
              "## Answer, ## Evidence and ## Alternatives considered. In Evidence, cite each item as `source.txt` "
              "line N (or lines N-M) and put the exact cited lines under it in a fenced text block."),
}
FINISH_MARKER = "done.ready"
# The finish investigator's last step, after the shared investigate prompt.
COMMIT = """Before you create handoff.ready, commit your answer for an independent reviewer: the answer,
the evidence that supports it, and the rival explanations it rules out. {medium}"""
COMMIT_MEDIUM = {
    "inv": ("Record it in the case with the investigation tool at /tools/investigation as a candidate conclusion "
            "(`investigation conclusion add`, with its evidence and the rivals it rules out), then move it into "
            "review with `investigation conclusion request-review`; for a choice among options, propose the "
            "decision instead (`investigation decision propose`)."),
    "notes": "Write it at the top of /work/NOTES.md under the heading ## Answer.",
}
# What makes an objection (bn-2r83, review guidance v1): in the bn-2o5c finishing runs most blocking
# objections asked for material that cannot exist in the investigation, so no case could settle them,
# and later evidence was held to a stricter standard than earlier evidence. The same words go to both
# arms, in the review and the re-review; runs before and after this text are not compared without
# saying so.
REVIEW_GUIDANCE_VERSION = "review-guidance.v1"
REVIEW_GUIDANCE = """An objection names evidence or a check that could still be obtained and would change
the answer. A limit that nothing available could settle, such as material that is not in /work and
cannot be produced, is not an objection: it is a caveat, and the answer must state it. Hold all the
evidence to the same standard, whether it was found early or late."""
REVIEW = """You are an independent reviewer, new to this work: you did not do it. {material} Check the answer
against the sources in /work: whether the evidence supports it, whether the citations hold, and whether
the rival explanations are dealt with. If the answer does not hold, object and say what is wrong and
what would settle it. {guidance} {record} When your review is recorded, create an empty file named
reviewed.ready.
Review the answer and record your review."""
REVIEW_MATERIAL = {
    "inv": ("The case is kept with the investigation tool at /tools/investigation, in the workspace {workspace}; "
            "`investigation --help` and `investigation review --help` describe the commands."),
    "notes": "The investigator's notes are in /work, starting with NOTES.md.",
}
REVIEW_ANSWER = {
    "inv": ("The answer is the conclusion in review (`investigation conclusion list`), or for a choice among "
            "options the proposed decision (`investigation decision list`)."),
    "notes": "The answer is at the top of NOTES.md under ## Answer.",
}
REVIEW_RECORD = {
    "inv": ("Record your review in the case with `investigation review submit`, as the actor agent:reviewer "
            "(`--actor agent:reviewer`)."),
    "notes": ("Write your review to /work/REVIEW.md. Start it with a line that reads `Verdict: supports`, "
              "`Verdict: objects` or `Verdict: inconclusive`, then give each objection with what is wrong and "
              "what would settle it."),
}
REVIEW_MARKER = "reviewed.ready"
# The reviser: a fresh successor who amends the answer and answers the review, without finishing.
REVISE = """You are the fresh successor. Work from the files in this directory. {where} Address the review:
amend the answer where the review is right, answer each objection with the evidence or the reason, and
say where you disagree and why. {record} Do not write the final report yet. When the answer is amended
and each objection answered, create an empty file named revised.ready.
Amend the answer and answer the review."""
REVISE_WHERE = {
    "inv": "An independent reviewer has reviewed the answer and recorded the review in the case.",
    "notes": "An independent reviewer has reviewed the answer and written /work/REVIEW.md.",
}
REVISE_RECORD = {
    "inv": ("Keep the case in the investigation tool at /tools/investigation: amend the conclusion "
            "(`investigation conclusion amend`) and record what answers each objection, then move the amended "
            "conclusion into review again with `investigation conclusion request-review`; for a proposed "
            "decision, propose the revised one (`investigation decision propose`)."),
    "notes": ("Revise the Answer at the top of /work/NOTES.md, and add a section ## Response to review to "
              "NOTES.md that answers each of the review's points."),
}
REVISE_MARKER = "revised.ready"
# The re-review: the same reviewer's actor, a fresh session given its earlier review.
REREVIEW = """You are the independent reviewer who reviewed this answer before; you did not do the work.
{material} {earlier} The answer has since been amended in response. Check the amended answer against the
sources in /work as before: whether the evidence supports it, whether the citations hold, and whether
the rival explanations are dealt with. Say for each of your earlier objections whether it is now
settled, and object again where the answer still does not hold. {guidance} {record} When your review is
recorded, create an empty file named rereviewed.ready.
Review the amended answer and record your review."""
REREVIEW_EARLIER = {
    "inv": ("Your earlier review is in the case, recorded as agent:reviewer; `investigation show` on the "
            "conclusion or decision lists its reviews and `investigation objection list` the objections."),
    "notes": ("Your earlier review is /work/REVIEW.md. The answer is at the top of NOTES.md under ## Answer, "
              "and the response to your review is under ## Response to review."),
}
REREVIEW_RECORD = {
    "inv": ("Record a new review in the case with `investigation review submit`, as the actor agent:reviewer "
            "(`--actor agent:reviewer`): name your earlier review with `--supersedes`, and when the new review "
            "supports the answer, each objection it settles with `--answers`."),
    "notes": ("Add a section ## Re-review to the end of /work/REVIEW.md. Start it with a line that reads "
              "`Verdict: supports`, `Verdict: objects` or `Verdict: inconclusive`, then say for each earlier "
              "objection whether it is settled, and give any objection that stands."),
}
REREVIEW_MARKER = "rereviewed.ready"
# What each CLI-arm finishing phase declares to the CLI (bn-30jn). Every phase is its own agent session
# (`session`), so each declares its own session label, INVESTIGATION_SESSION=<role>:<session ID>, and the
# case journal records which session wrote what. The reviewer and the re-reviewer are another actor:
# AGENT=agent:reviewer, so a review is attributed to the reviewer even when the prompt's `--actor` is left
# out (finish-written-cand-fa6a528b r0012 recorded one review as the author). The investigator, the
# reviser and the closer name no actor: they write as the actor the investigator chose at `start`, the
# answer's author, as before. Review independence is still what the reviewer declares (`--isolation`);
# the CLI never infers it from the session. A plan without `phase_identity` (before bn-30jn) runs as it
# was planned: no phase declares anything, and a write that names no `--actor` is the author's.
PHASE_IDENTITY = {
    "version": "phase-identity.v1",
    "session": "INVESTIGATION_SESSION=<role>:<session_id> in every CLI-arm finishing phase",
    "actors": {"reviewer": "agent:reviewer", "rereviewer": "agent:reviewer"},
    "author_phases": "investigator, reviser and closer set no AGENT and write as the actor chosen at start",
}
# The environment names a phase's declarations use; the bridge passes only these through.
DECLARED_ENV = ("AGENT", "INVESTIGATION_SESSION")


def finish_deliverable(plan, task_type):
    """What the CLI arm's closer hands over in this plan: `written` when its prompt has it write and
    submit the report (bn-3dv5), else `case-report`, the generated export that plans before bn-3dv5
    named. Read from the plan, so an earlier trial is graded as it was run."""
    prompts = plan.get("prompts") or {}
    text = (prompts.get("finish_solo" if task_type == "finish-solo" else "finish") or {}).get("inv") or ""
    return "written" if "report submit" in text else "case-report"


def finish_prompt(arm, reviewed=False):
    return FINISH.format(report=FINISH_REPORT[arm], review=FINISH_REVIEWED[arm] if reviewed else "")


def commit_prompt(arm):
    return COMMIT.format(medium=COMMIT_MEDIUM[arm])


def review_prompt(arm, workspace="WORKSPACE"):
    material = f"{REVIEW_MATERIAL[arm].format(workspace=workspace)} {REVIEW_ANSWER[arm]}"
    return REVIEW.format(material=material, guidance=REVIEW_GUIDANCE, record=REVIEW_RECORD[arm])


def revise_prompt(arm):
    return REVISE.format(where=REVISE_WHERE[arm], record=REVISE_RECORD[arm])


def rereview_prompt(arm, workspace="WORKSPACE"):
    return REREVIEW.format(material=REVIEW_MATERIAL[arm].format(workspace=workspace), earlier=REREVIEW_EARLIER[arm],
                           guidance=REVIEW_GUIDANCE, record=REREVIEW_RECORD[arm])


SHELL_TOOL = RUNNER["TOOLS"][0]
SUBMIT = RUNNER["SUBMIT"]
SHELL_BYTES = RUNNER["SHELL_BYTES"]
SHELL_SECONDS = 12
DOCUMENTS = ("source.txt", "update.txt")
# Pilot sandbox limits (training/a-gate/protocol.md), the same for both arms.
FSIZE = "--fsize=2097152"
NOFILE = "--nofile=128"
COST_FIELDS = (
    "wall_ms", "model_turns", "input_tokens", "output_tokens", "cached_input_tokens_reported", "uncached_input_tokens",
    "budget_input_tokens", "shell_calls", "shell_output_bytes", "truncated_shell_calls", "cli_calls", "discovery_calls",
    "discovery_bytes", "onboard_calls", "evidence_bytes", "note_read_bytes", "note_write_bytes",
    "preparation_calls", "first_receipt_call", "first_onboard_call", "first_note_call",
    "calls_from_onboard_to_receipt", "read_depth", "read_categories", "metering",
)
SUMMED = ("wall_ms", "model_turns", "input_tokens", "output_tokens", "cached_input_tokens_reported", "uncached_input_tokens",
          "budget_input_tokens", "shell_calls", "shell_output_bytes", "truncated_shell_calls", "cli_calls", "discovery_calls",
          "discovery_bytes", "onboard_calls", "evidence_bytes", "note_read_bytes", "note_write_bytes",
          "preparation_calls")
# The input budget counts the conversation delta (bn-1us6): each turn is charged only the input that
# is new since the previous turn. A turn's prompt size is everything the backend reported for it
# (prompt_eval_count plus prompt_eval_cached_count), divided by the number of host requests whose
# usage the reply sums (a format retry resends the same conversation); the charge is that size less
# the previous turn's size, never below 0. The sum over a session is the size of its conversation,
# whatever the host reports as cached: Claude reports the resent part as cached and Codex reports
# almost none, and both are charged alike. Newly evaluated (uncached) and reported cached input stay
# recorded. The budgets are unchanged: they were sized on a local engine that evaluated only the new
# part of each prompt, which is this count. Supersedes the 2026-11-25 meter (bn-2amv), which counted
# uncached input and so charged Codex for its whole prompt on every turn; both are disclosed as
# deviations in docs/release-trial.md.
BUDGET_INPUT_METER = ("budget_input_tokens: the conversation delta. Each turn is charged its prompt size "
                      "(prompt_eval_count + prompt_eval_cached_count, divided by the reply's metered host requests) "
                      "less the previous turn's prompt size, never below 0; the same computation on every host")


def metered_requests(response):
    """How many host requests a reply's token counts sum: `metered_requests` when the backend reports
    it, else the length of a `host_usage` list (one entry per metered host call), else 1."""
    value = response.get("metered_requests")
    if value is None and isinstance(response.get("host_usage"), list):
        value = len(response["host_usage"])
    try:
        return max(1, int(value or 1))
    except (TypeError, ValueError):
        return 1


def meter_turn(counters, response, meter=None):
    """Add one backend reply's token counts to a session's counters, and charge the input budget the
    conversation delta (BUDGET_INPUT_METER). `meter` keeps the previous turn's prompt size between
    calls of one session. Returns whether the backend reported cached input on this turn."""
    uncached = int(response["prompt_eval_count"])
    cached = response.get("prompt_eval_cached_count")
    total = uncached + int(cached or 0)
    counters["input_tokens"] += total
    counters["uncached_input_tokens"] += uncached
    if cached is not None:
        counters["cached_input_tokens_reported"] += int(cached)
    meter = {} if meter is None else meter
    size = total / metered_requests(response)
    charge = max(0, round(size - meter.get("previous_size", 0)))
    meter["previous_size"] = size
    counters["budget_input_tokens"] += charge
    counters["output_tokens"] += int(response["eval_count"])
    counters["model_turns"] += 1
    return cached is not None


def budget_input(counters):
    """The input the budget counts (BUDGET_INPUT_METER)."""
    return counters["budget_input_tokens"]


TRACE_FIELDS = ("discovery_calls", "onboard_calls", "discovery_bytes", "evidence_bytes", "note_read_bytes",
                "note_write_bytes", "preparation_calls")


# Development-only adapter switches. The adapter inherits the harness's environment, so a sealed
# plan or run refuses to start while any of these is set (bn-1xdb: ADAPTER_DEBUG_DIR makes the
# operator's adapter keep host debug output, which can carry conversation content).
SEALED_FORBIDDEN_ENVIRONMENT = ("ADAPTER_DEBUG_DIR",)


def refuse_development_environment(split, environ=None):
    environ = os.environ if environ is None else environ
    found = [name for name in SEALED_FORBIDDEN_ENVIRONMENT if name in environ]
    if split == "sealed" and found:
        raise HarnessError(f"a sealed trial refuses {', '.join(found)} in the environment the adapter inherits; "
                           "it is for development diagnosis only, so unset it")


_SEAL = {}


def seal_tool():
    """The seal tool's module globals, loaded once: the set names, the registry filter and the
    preregistered-count check that `seal` and `verify` use."""
    if not _SEAL:
        _SEAL.update(runpy.run_path(str(SEAL_TOOL)))
    return _SEAL


def sealed_manifest_path(family_set):
    """The committed manifest of a sealed family set; None is the first set."""
    if family_set is None:
        return SEALED_MANIFEST
    return RELEASE_FAMILIES / "sets" / family_set / "manifest.json"


def check_family_set_name(family_set):
    if family_set is not None and not seal_tool()["SET_NAME"].fullmatch(str(family_set)):
        raise HarnessError(f"a later sealed set is named s2, s3, ... (the first set has no name): {family_set!r}")
    return family_set


class StoppedBeforeAssignment(Exception):
    """--before-each exited non-zero: the run stopped between assignments."""


class HarnessError(Exception):
    pass


# An exploratory plan (`plan --exploratory REASON`) may use one model on the sealed split. It is never
# gate evidence: grade, verify and the summary say so, and gate_evidence() is the gate's admission rule.
EXPLORATORY_LABEL = "EXPLORATORY: not gate evidence"


def gate_evidence(plan):
    """Whether a trial's plan may count toward the release gate, and why not. The gate's pass rule (the
    preregistered analysis, W14.13) calls this first and refuses any plan for which it is False:
    an exploratory plan, or a development dry run."""
    if plan.get("exploratory"):
        return {"gate_evidence": False, "reason": f"{EXPLORATORY_LABEL} ({plan.get('exploratory_reason')})"}
    if plan.get("split") != "sealed":
        return {"gate_evidence": False, "reason": "a development dry run supports no claim"}
    family_set = (plan.get("case_set") or {}).get("family_set")
    named = {} if family_set is None else {"family_set": family_set}
    if family_set is not None and not seal_tool()["SET_NAME"].fullmatch(str(family_set)):
        return {"gate_evidence": False, "reason": f"unknown sealed family set {family_set!r}", **named}
    for assignment in plan.get("assignments", []):
        if not assignment.get("primary"):
            continue
        if assignment.get("diagnostic") or assignment.get("task_type") != "family":
            return {"gate_evidence": False, "reason": f"{assignment.get('id')}: a diagnostic or non-family "
                    "assignment is marked primary", **named}
        try:
            belongs = seal_tool()["family_set_of"](assignment["family"])
        except ValueError:
            belongs = False
        if belongs != family_set:
            return {"gate_evidence": False, "reason": f"{assignment.get('id')}: primary family {assignment['family']} "
                    f"is not in the plan's {seal_tool()['set_label'](family_set)}", **named}
    return {"gate_evidence": True, "reason": None, **named}


def admit_to_gate(directory):
    """The gate's admission check for a trial directory: raises HarnessError unless its plan may count."""
    found = gate_evidence(read_json(Path(directory) / "plan.json"))
    if not found["gate_evidence"]:
        raise HarnessError(f"this trial is not gate evidence: {found['reason']}")
    return found


def exploratory_label(plan):
    """The fields an exploratory plan adds to grade, verify and summary outputs; empty otherwise, so
    outputs for other plans are unchanged."""
    if not plan.get("exploratory"):
        return {}
    return {"exploratory": True, "gate_evidence": False, "label": EXPLORATORY_LABEL,
            "exploratory_reason": plan.get("exploratory_reason")}


def family_set_label(plan):
    """The fields a later-set plan adds to grade, verify and summary outputs; empty for a first-set or
    development plan, so their outputs are unchanged."""
    case_set = plan.get("case_set") or {}
    if case_set.get("family_set") is None:
        return {}
    label = {"family_set": case_set["family_set"]}
    if case_set.get("diagnostics"):
        label.update(diagnostics=case_set["diagnostics"], diagnostic_label=DIAGNOSTIC_LABEL)
    return label


def check_model_count(split, models, exploratory):
    """The sealed split needs the two preregistered models unless the plan is exploratory, which may
    use one (or more) and must state why."""
    if exploratory is not None and not str(exploratory).strip():
        raise HarnessError("--exploratory needs a stated reason")
    if split == "sealed" and len(models) < 2 and exploratory is None:
        raise HarnessError("the preregistration requires two pinned models (a one-model sealed plan must be "
                           "--exploratory, and is then not gate evidence)")


# --- Small helpers -------------------------------------------------------------------------------


def now():
    return datetime.now(timezone.utc).isoformat()


def sha_bytes(data):
    return hashlib.sha256(data).hexdigest()


def sha_file(path):
    with Path(path).open("rb") as source:
        return hashlib.file_digest(source, "sha256").hexdigest()


STABLE_DIGESTS = {}


def sha_file_stable(path):
    """sha_file for a large file checked many times in one process (the frozen binary: a debug
    build is ~200 MB, and the self-test verified it 120 times). The digest is reused only while the
    file's identity, size, mtime and ctime are all unchanged. Every write, truncate, chmod or replace
    sets ctime, which cannot be set back from user space, so a changed file is always rehashed. The
    stat is taken before hashing, so a write during the hash is caught by the next check."""
    key = stable_key(path, os.stat(path))
    if key not in STABLE_DIGESTS:
        STABLE_DIGESTS[key] = sha_file(path)
    return STABLE_DIGESTS[key]


def stable_key(path, found):
    return (str(Path(path).resolve()), found.st_dev, found.st_ino, found.st_size, found.st_mtime_ns, found.st_ctime_ns)


def freeze_copy(source, destination, mode):
    """Copy a large file (the binary under test) to a new destination with `mode`, and return its
    digest, without hashing the copy: the source's digest is taken with sha_file_stable (once per
    build in a process; a self-test freezes the same binary into a dozen plans) and passed to the
    copy only when the source's identity, size, mtime and ctime are the same after the copy as before
    the hash, so the bytes copied are the bytes hashed. Otherwise the copy is hashed itself."""
    before = os.stat(source)
    digest = sha_file_stable(source)
    shutil.copyfile(source, destination)
    after = os.stat(source)
    Path(destination).chmod(mode)
    if stable_key(source, before) != stable_key(source, after):
        return sha_file_stable(destination)
    STABLE_DIGESTS[stable_key(destination, os.stat(destination))] = digest
    return digest


def stable_digest_self_test(directory, check):
    """A file rewritten in place with its size and mtime put back still gets a fresh digest."""
    directory.mkdir(parents=True, exist_ok=True)
    target = directory / "frozen-binary"
    target.write_bytes(b"a" * 4096)
    first = sha_file_stable(target)
    check("stable_digest_reused", sha_file_stable(target) == first == sha_file(target))
    before = os.stat(target)
    with target.open("r+b") as handle:
        handle.write(b"b")
    os.utime(target, ns=(before.st_atime_ns, before.st_mtime_ns))
    after = os.stat(target)
    check("stable_digest_sees_same_size_same_mtime_rewrite",
          after.st_size == before.st_size and after.st_mtime_ns == before.st_mtime_ns
          and sha_file_stable(target) == sha_file(target) != first,
          {"size": [before.st_size, after.st_size], "mtime_ns": [before.st_mtime_ns, after.st_mtime_ns]})
    # A frozen copy takes the source's digest unhashed; a later change to the copy is still seen.
    copy = directory / "frozen-copy"
    digest = freeze_copy(target, copy, 0o555)
    mode = stat.S_IMODE(os.stat(copy).st_mode)
    unchanged = digest == sha_file(target) == sha_file(copy) == sha_file_stable(copy)
    copy.chmod(0o644)
    with copy.open("r+b") as handle:
        handle.write(b"c")
    check("freeze_copy_digest", unchanged and mode == 0o555 and sha_file_stable(copy) == sha_file(copy) != digest,
          {"mode": oct(mode), "unchanged": unchanged})


def read_json(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def write_new(path, value):
    """Write once: a record that already exists is never replaced."""
    with Path(path).open("x", encoding="utf-8") as output:
        json.dump(value, output, indent=2, ensure_ascii=False, sort_keys=True)
        output.write("\n")


def relative(path):
    path = Path(path).resolve()
    return path.relative_to(ROOT).as_posix() if path.is_relative_to(ROOT) else str(path)


def version(argv):
    try:
        return subprocess.run(argv, capture_output=True, text=True, check=False).stdout.splitlines()[0].strip()
    except (OSError, IndexError):
        return None


def tree_digest(root):
    return RUNNER["tree_digest"](Path(root))


def git_head():
    try:
        return subprocess.check_output(["git", "-C", ROOT, "rev-parse", "HEAD"], text=True,
                                       stderr=subprocess.DEVNULL).strip()
    except (OSError, subprocess.CalledProcessError):
        return None


# --- Case set: what the trial runs and where its sources and keys are ---------------------------


_VALIDATED_DEVELOPMENT = set()


def validate_development_fixtures(registry):
    """Validate the registry against the checkout's fixtures, once per registry per process.

    A self-test builds dozens of development case sets from one registry, and each validation hashes
    every registered source; the fixtures are files of the checkout, and staging a source still
    checks its digest (stage_source). A different registry (a test's copy) is validated afresh."""
    key = json.dumps(registry, sort_keys=True)
    if key not in _VALIDATED_DEVELOPMENT:
        FIXTURE["validate"](registry, FIXTURES)
        _VALIDATED_DEVELOPMENT.add(key)


class CaseSet:
    """The registered families, lookups and trial tasks of one split.

    `development` reads the manifest of one development set (`dev_set`, default the dry-run set in
    training/release-trial/dry-run), sources from fixtures/ and keys from that set's keys directory.
    A set's `reserve` families are left out unless `include_reserve`; a set's `trial_task_index` gives
    its task 5-10 instances when no trial tasks are passed. `sealed` reads the sealed manifest
    (training/release/families) and an opened bundle outside the repository: objectives and sources
    from `<opened>/sealed/`, keys from `<opened>/evaluator/`, each checked against its registered
    digest when used. Keys are only ever read by `grade`.

    `family_set` names a later sealed set (s2, s3, ...; None is the first set): its manifest is
    training/release/families/sets/<name>/manifest.json, and the opened bundle is checked against that
    set's registrations only. A later set holds families only. With `diagnostics` (only
    SPENT_DIAGNOSTICS), it also carries the lookups and task 5-10 instances of development set
    spent-038d6b1f, the plain copies of the spent first set's, as labelled non-primary units read from
    the repository (sources from fixtures/, keys from that set's keys directory).
    """

    def __init__(self, split, opened=None, trial_tasks=None, task_roots=None, dev_set="dry-run",
                 include_reserve=False, family_set=None, diagnostics=None):
        self.split = split
        self.opened = Path(opened).resolve() if opened else None
        self.dev_set = dev_set if split == "development" else None
        self.include_reserve = bool(include_reserve)
        self.family_set = check_family_set_name(family_set)
        self.diagnostics = diagnostics
        registry = read_json(REGISTRY)
        if split == "development":
            if family_set is not None or diagnostics is not None:
                raise HarnessError("--family-set and --spent-diagnostics apply to the sealed split only")
            if dev_set not in DEV_SETS:
                raise HarnessError(f"unknown development set {dev_set}; known: {sorted(DEV_SETS)}")
            self.manifest_path = DEV_SETS[dev_set] / "manifest.json"
            self.source_root = FIXTURES
            self.key_root = DEV_SETS[dev_set] / "keys"
            validate_development_fixtures(registry)
        else:
            if dev_set != "dry-run" or include_reserve:
                raise HarnessError("--dev-set and --include-reserve apply to the development split only")
            if diagnostics is not None and (family_set is None or diagnostics != SPENT_DIAGNOSTICS):
                raise HarnessError("--spent-diagnostics applies to a later sealed set (--family-set s2, ...) only")
            if opened is None:
                raise HarnessError("the sealed split needs --opened, the bundle opened outside the repository")
            opened = Path(opened).resolve()
            if opened.is_relative_to(ROOT):
                raise HarnessError("the opened bundle must be outside the repository")
            self.manifest_path = sealed_manifest_path(family_set)
            if not self.manifest_path.is_file():
                raise HarnessError(f"no sealed {seal_tool()['set_label'](family_set)} is committed "
                                   f"({relative(self.manifest_path)})")
            self.source_root = opened
            self.key_root = opened / "evaluator"
            # Each set's bundle holds only its own families (and, for the first set, its lookups), so the
            # opened bundle is checked against that set's registrations.
            FIXTURE["validate"](seal_tool()["registry_for_set"](registry, family_set), FIXTURES, sealed_root=opened)
        self.manifest = read_json(self.manifest_path)
        if split == "sealed":
            check_set_counts(self.manifest, registry, family_set)
        self.all_keys = {entry["key_sha256"] for entry in self.manifest["families"]
                         + list(self.manifest.get("lookup_tasks", {}).get("tasks", []))}
        self.reserve = sorted(self.manifest.get("reserve", {}).get("families", []))
        if self.reserve and not include_reserve:
            held = set(self.reserve)
            self.manifest = dict(self.manifest, families=[f for f in self.manifest["families"] if f["id"] not in held])
        self.families = {family["id"]: family for family in registry["families"]}
        entries = list(self.manifest["families"]) + list(self.manifest.get("lookup_tasks", {}).get("tasks", []))
        self.entries = {entry["id"]: entry for entry in entries}
        for family_id in self.entries:
            if self.families[family_id]["split"] != split:
                raise HarnessError(f"{family_id} is not registered in the {split} split")
        # Spent first-set diagnostics: the development copies, never sealed material, each with its own roots.
        self.diagnostic_lookups, self.roots = [], {}
        if diagnostics is not None:
            spent = DEV_SETS[diagnostics]
            spent_manifest = read_json(spent / "manifest.json")
            self.diagnostic_manifest_path = spent / "manifest.json"
            self.diagnostic_lookups = list(spent_manifest.get("lookup_tasks", {}).get("tasks", []))
            for entry in self.diagnostic_lookups:
                if self.families[entry["id"]]["split"] != "development":
                    raise HarnessError(f"{entry['id']} is not registered in the development split")
                self.entries[entry["id"]] = entry
                self.roots[entry["id"]] = (FIXTURES, spent / "keys")
            self.all_keys |= {entry["key_sha256"] for entry in self.diagnostic_lookups}
            spent_tasks, spent_roots, _ = load_trial_tasks(ROOT / spent_manifest["trial_task_index"])
            if trial_tasks and {str(k): [str(v) for v in paths] for k, paths in trial_tasks.items()} != spent_tasks:
                raise HarnessError("--spent-diagnostics plans exactly the trial-task instances of development set "
                                   f"{diagnostics}")
            trial_tasks, task_roots = spent_tasks, spent_roots
        elif family_set is not None and trial_tasks:
            raise HarnessError(refused_later_set_tasks(family_set))
        if trial_tasks is None and split == "development":
            if self.manifest.get("trial_task_index"):
                trial_tasks, task_roots, _ = load_trial_tasks(ROOT / self.manifest["trial_task_index"])
            else:
                trial_tasks = self.manifest.get("trial_tasks", {})
        self.trial_tasks = {str(number): [str(path) for path in paths]
                            for number, paths in (trial_tasks or {}).items()}
        unknown = set(self.trial_tasks) - set(TRIAL_TASK_NUMBERS)
        if unknown:
            raise HarnessError(f"unknown trial-task numbers {sorted(unknown)}")
        self.task_roots = {name: (task_roots or {}).get(name) for name in TRIAL_TASK_ROOTS}
        if split == "sealed" and self.trial_tasks and diagnostics is None:
            check_sealed_trial_tasks(self)

    def source_root_of(self, family):
        return self.roots.get(family, (self.source_root, self.key_root))[0]

    def task(self, path):
        """A task 5-7 file, its sources and key read from this case set's roots."""
        return TT["load_task"](str(resolve_input(path)), self.task_roots["source_root"], self.task_roots["key_root"])

    def task_inputs(self):
        """Every file the trial tasks read: task and instance files, task 5-7 keys and sources, task 8-10
        instance sources and the repository drills or files an instance builds on."""
        files = []
        for number, paths in sorted(self.trial_tasks.items()):
            for path in paths:
                file = resolve_input(path)
                files.append(file)
                if number in ("5", "6", "7"):
                    task = self.task(path)
                    files.append(TT["key_path"](task))
                    files += TT["source_files"](task)
                    continue
                instance = read_json(file)
                setup = instance["setup"]
                if "drill" in setup:
                    files.append(TT810["DRILLS"] / setup["drill"])
                for source in setup.get("base", {}).get("sources", []):
                    files.append(ROOT / source["from"] if "from" in source else file.parent / source["from_instance_dir"])
        return sorted({Path(file).resolve() for file in files})

    def variant(self, family, variant):
        return next(item for item in self.families[family]["variants"] if item["id"] == variant)

    def objective(self, family, variant):
        entry = self.variant(family, variant)
        if "objective" in entry:
            return entry["objective"]
        path = self.source_root_of(family) / entry["directory"] / "objective.txt"
        data = path.read_bytes()
        if sha_bytes(data) != entry["objective_sha256"]:
            raise HarnessError(f"objective digest mismatch: {family}/{variant}")
        return data.decode("utf-8").strip()

    def document(self, family, variant, name):
        entry = self.variant(family, variant)
        path = self.source_root_of(family) / entry["directory"] / name
        return path.read_bytes() if path.is_file() else None

    def key(self, family):
        entry = self.entries[family]
        path = self.roots.get(family, (self.source_root, self.key_root))[1] / entry["key"]
        if sha_file(path) != entry["key_sha256"]:
            raise HarnessError(f"key digest mismatch: {family}")
        return read_json(path)

    def key_digests(self):
        """Every key and rubric this split could hand to a grader, by digest only."""
        digests = {entry["key_sha256"] for entry in self.entries.values()} | self.all_keys
        for path in (ROOT / "training/trial-tasks/keys").glob("*.json"):
            digests.add(sha_file(path))
        for number, paths in self.trial_tasks.items():
            for path in paths:
                digests.add(sha_file(resolve_input(path)))
                if number in ("5", "6", "7"):
                    digests.add(sha_file(TT["key_path"](self.task(path))))
        return digests

    def forbidden_paths(self):
        """Host paths that must not be visible inside a participant sandbox."""
        paths = {ROOT, self.key_root, self.manifest_path.parent, ROOT / "training", Path.home()}
        paths |= {key_root for _, key_root in self.roots.values()}
        if self.split == "sealed":
            paths.add(self.source_root)
        for task_paths in self.trial_tasks.values():
            for path in task_paths:
                paths.add(resolve_input(path).parent)
        paths |= {Path(root) for root in self.task_roots.values() if root}
        return sorted(str(path) for path in paths)


def refused_later_set_tasks(family_set):
    return (f"set {family_set} holds families only: the committed lookups and task 5-10 instances belong to the "
            "first set, which is spent, and no later set commits trial-task instances yet. Plan --families-only, "
            f"or --spent-diagnostics to add the spent copies (development set {SPENT_DIAGNOSTICS}) as labelled, "
            "non-primary diagnostics")


def check_set_counts(manifest, registry, family_set):
    """One sealed set against the preregistration, on its own: its manifest names the set, lists exactly the
    set's registered sealed families, and meets the preregistered counts (84 families, 21 per domain, one
    twin each, balanced, 672 paired-arm assignments). A later set carries no lookups or trial tasks."""
    seal = seal_tool()
    label = seal["set_label"](family_set)
    if manifest.get("set") != family_set:
        raise HarnessError(f"the {label}'s manifest names set {manifest.get('set')!r}")
    if family_set is not None and ("lookup_tasks" in manifest or "trial_tasks" in manifest):
        raise HarnessError(f"{label}: only the first set carries lookups and trial-task instances")
    registered = {family["id"] for family in registry["families"] if family["split"] == "sealed"
                  and family["domain"] != "lookup" and seal["family_set_of"](family["id"]) == family_set}
    listed = [entry["id"] for entry in manifest["families"]]
    if set(listed) != registered or len(listed) != len(set(listed)):
        raise HarnessError(f"the registry and the {label}'s manifest list different sealed families")
    try:
        counts = seal["check_counts"]([(entry["id"], entry["domain"], entry["twin"]) for entry in manifest["families"]])
    except ValueError as error:
        raise HarnessError(f"{label}: {error}") from None
    committed = manifest["preregistration"]
    if (committed["families"], committed["paired_arm_assignments"]) != (counts["families"],
                                                                         counts["paired_arm_assignments"]):
        raise HarnessError(f"the {label}'s manifest counts differ from the preregistration")
    return counts


def load_trial_tasks(path):
    """A --trial-tasks file: {"5": [paths], ..., "10": [paths]} with optional "source_root" (task 5-7
    sources, <root>/<family>/<variant>/) and "key_root" (the base of each task 5-7 `key`). Relative
    paths are relative to the file. Returns (tasks, roots, the file's digest) with absolute paths."""
    path = Path(path).resolve()
    index = read_json(path)
    unknown = set(index) - set(TRIAL_TASK_NUMBERS) - set(TRIAL_TASK_ROOTS)
    if unknown:
        raise HarnessError(f"{path}: unknown keys {sorted(unknown)}")
    tasks = {number: [str((path.parent / item).resolve()) for item in index[number]]
             for number in TRIAL_TASK_NUMBERS if index.get(number)}
    roots = {name: str((path.parent / index[name]).resolve()) if index.get(name) else None for name in TRIAL_TASK_ROOTS}
    return tasks, roots, sha_file(path)


def check_sealed_trial_tasks(case_set, index_sha256=None, manifest=None):
    """Sealed trial tasks must be the committed instances, read from the opened bundle: the opened
    trial-tasks/ tree matches the manifest's tree digest, every planned instance file matches a committed
    digest and every committed instance is planned, and every input outside the repository lies inside
    that tree. Only digests are compared; nothing is printed from the files."""
    manifest = manifest if manifest is not None else case_set.manifest
    section = manifest.get("trial_tasks")
    if not section:
        raise HarnessError("no sealed trial-task instances are committed in the sealed manifest; "
                           "seal them first (seal-release-families.py seal-trial-tasks) or plan with --families-only")
    if case_set.opened is None:
        raise HarnessError("sealed trial tasks are read from the opened bundle (--opened)")
    tree = case_set.opened / section["tree"]["root"]
    files = {}
    for path in sorted(tree.rglob("*")) if tree.is_dir() else ():
        if path.is_file():
            files[path.relative_to(tree).as_posix()] = sha_file(path)
    lines = "".join(f"{digest}  {name}\n" for name, digest in sorted(files.items()))
    if len(files) != section["tree"]["files"] or sha_bytes(lines.encode("utf-8")) != section["tree"]["sha256"]:
        raise HarnessError("the opened trial-task tree differs from its committed digest")
    if index_sha256 is not None and index_sha256 != section["index"]["sha256"]:
        raise HarnessError("--trial-tasks is not the committed trial-task index")
    committed = sorted((str(entry["task"]), entry["sha256"]) for entry in section["tasks"])
    planned = sorted((number, sha_file(resolve_input(path))) for number, paths in case_set.trial_tasks.items()
                     for path in paths)
    if planned != committed:
        raise HarnessError("the planned trial-task instances differ from the committed ones")
    for file in case_set.task_inputs():
        if not file.is_relative_to(ROOT) and not file.is_relative_to(tree.resolve()):
            raise HarnessError(f"a sealed trial-task input lies outside the opened bundle: {file}")


def resolve_input(path):
    path = Path(path)
    return path if path.is_absolute() else ROOT / path


# --- Units and the counterbalanced schedule -------------------------------------------------------


def units(case_set, secondary=(), finish=()):
    """The things to run, before models and arm order. Each unit lists the arms it has. `finish`
    (development only) names finishing tasks that each family's original variant also gets (bn-3oq3)."""
    result = []
    for entry in case_set.manifest["families"]:
        family = case_set.families[entry["id"]]
        for variant in family["variants"]:
            kind = "original" if variant["id"] == "original" else entry["twin"]
            result.append({"task_type": "family", "task": None, "family": family["id"], "variant": variant["id"],
                           "domain": family["domain"], "twin": kind, "stage": None, "condition": None,
                           "arms": list(ARMS), "primary": True})
            for condition in secondary:
                result.append(dict(result[-1], condition=condition, arms=["inv"], primary=False))
            for task_type in (finish if kind == "original" else ()):
                result.append({"task_type": task_type, "task": None, "family": family["id"], "variant": variant["id"],
                               "domain": family["domain"], "twin": kind, "stage": None, "condition": None,
                               "arms": list(ARMS), "primary": False})
    for entry in case_set.manifest.get("lookup_tasks", {}).get("tasks", []):
        result.append({"task_type": "lookup", "task": None, "family": entry["id"], "variant": "lookup",
                       "domain": "lookup", "twin": None, "stage": None, "condition": None,
                       "arms": list(ARMS), "primary": False, "theme": entry.get("theme")})
    diagnostic = getattr(case_set, "diagnostics", None)
    for entry in getattr(case_set, "diagnostic_lookups", []):
        result.append({"task_type": "lookup", "task": None, "family": entry["id"], "variant": "lookup",
                       "domain": "lookup", "twin": None, "stage": None, "condition": None,
                       "arms": list(ARMS), "primary": False, "theme": entry.get("theme"), "diagnostic": diagnostic})
    first_task = len(result)
    for number in ("5", "6", "7"):
        for path in case_set.trial_tasks.get(number, []):
            task = case_set.task(path)
            base = {"task_type": f"task-{number}", "task": path, "family": task["family"],
                    "domain": task["domain"], "twin": None, "primary": False}
            if "stages" not in task:
                result.append(dict(base, variant=task["phase"]["variant"], stage=None, condition=None,
                                   arms=sorted(task["arms"], key=ARMS.index)))
                continue
            for stage, spec in task["stages"].items():
                arms = sorted(spec["arms"], key=ARMS.index)
                conditions = list(task.get("conditions", {})) if stage != "stage-1" else []
                if not conditions:
                    result.append(dict(base, variant=spec["variant"], stage=stage, condition=None, arms=arms))
                    continue
                # The first condition is the paired comparison; the others are tool-arm conditions.
                for index, condition in enumerate(conditions):
                    result.append(dict(base, variant=spec["variant"], stage=stage, condition=condition,
                                       arms=arms if index == 0 else ["inv"]))
    spec = read_json(TASK_SPEC_8_10)["tasks"]
    for number in ("8", "9", "10"):
        for path in case_set.trial_tasks.get(number, []):
            instance = read_json(resolve_input(path))
            if str(instance["task"]) != number:
                raise HarnessError(f"{path} is task {instance['task']}, listed as task {number}")
            result.append({"task_type": f"task-{number}", "task": path, "family": instance["id"],
                           "variant": instance["id"], "domain": instance["domain"], "twin": None, "stage": None,
                           "condition": None, "arms": sorted(spec[number]["arms"], key=ARMS.index),
                           "primary": False})
    if diagnostic is not None:
        # The task 5-10 units of a later-set plan are the spent copies: labelled, never primary.
        for unit in result[first_task:]:
            unit.update(diagnostic=diagnostic, primary=False)
    return result


# Development subsets (bn-32dc, scripts/iterate.py): plan only some families, variants, task types or
# arms of a development set. The sealed split refuses every subset option, and a plan without them is
# unchanged. The filter applies to the units before scheduling, so blocks stay whole.
SUBSET_VARIANTS = ("original", "twin")


def development_subset(args, case_set):
    """The subset options of `plan`, checked, or None when none was given."""
    subset = {"families": sorted(set(getattr(args, "subset_family", None) or [])),
              "variants": sorted(set(getattr(args, "subset_variant", None) or [])),
              "task_types": sorted(set(getattr(args, "subset_task_type", None) or [])),
              "arms": sorted(set(getattr(args, "subset_arm", None) or []))}
    if not any(subset.values()):
        return None
    if case_set.split != "development":
        raise HarnessError("--subset-* options apply to the development split only")
    known = {entry["id"] for entry in case_set.manifest["families"]}
    unknown = [family for family in subset["families"] if family not in known]
    if unknown:
        held = [family for family in unknown if family in case_set.reserve]
        raise HarnessError(f"--subset-family {unknown[0]} is not a planned family of this set"
                           + (" (it is in the reserve; add --include-reserve)" if held else ""))
    for name, allowed in (("variants", SUBSET_VARIANTS), ("task_types", SUBSET_TASK_TYPES), ("arms", ARMS)):
        bad = sorted(set(subset[name]) - set(allowed))
        if bad:
            raise HarnessError(f"unknown subset {name} {bad}; known: {list(allowed)}")
    return subset


def apply_subset(unit_list, subset):
    """Keep the units a subset selects; a unit keeps only the selected arms."""
    kept = []
    for unit in unit_list:
        if subset["task_types"] and unit["task_type"] not in subset["task_types"]:
            continue
        if unit["task_type"] in ("family", *FINISH_TASKS):
            if subset["families"] and unit["family"] not in subset["families"]:
                continue
            kind = "original" if unit["variant"] == "original" else "twin"
            if subset["variants"] and kind not in subset["variants"]:
                continue
        arms = [arm for arm in unit["arms"] if not subset["arms"] or arm in subset["arms"]]
        if arms:
            kept.append(dict(unit, arms=arms))
    if not kept:
        raise HarnessError("the subset selects no assignments")
    return kept


def schedule(unit_list, models, seed):
    """Seeded blocks: one per unit and model, with a counterbalanced arm order.

    Families: within each model and domain, families are shuffled and alternate which arm goes
    first; a family's twin takes the opposite order to its original, and the second model takes
    the opposite order to the first, so each family is balanced over its four paired blocks. Other
    paired units alternate within task type and model. Each block is one variant in fresh sessions:
    no session ever sees both variants of a family. Blocks are then shuffled within each model, and
    models run one after another (pilot practice on a shared inference service)."""
    generator = random.Random(seed)
    blocks = []
    for model_index, model in enumerate(models):
        strata = {}
        for unit in unit_list:
            key = ("family", unit["domain"], unit["condition"]) if unit["task_type"] == "family" \
                else (unit["task_type"], unit["stage"], unit["condition"])
            strata.setdefault(key, []).append(unit)
        model_blocks = []
        for key in sorted(strata, key=lambda value: [str(part) for part in value]):
            members = strata[key]
            offset = generator.randrange(2)
            if key[0] == "family":
                by_family = {}
                for unit in members:
                    by_family.setdefault(unit["family"], []).append(unit)
                names = sorted(by_family)
                generator.shuffle(names)
                for index, name in enumerate(names):
                    for unit in by_family[name]:
                        flip = (index + offset + model_index + (unit["twin"] != "original")) % 2
                        model_blocks.append(block(unit, model, flip, generator))
            else:
                ordered = sorted(members, key=lambda unit: (unit["family"], unit["variant"]))
                generator.shuffle(ordered)
                for index, unit in enumerate(ordered):
                    model_blocks.append(block(unit, model, (index + offset + model_index) % 2, generator))
        generator.shuffle(model_blocks)
        blocks.extend(model_blocks)
    assignments = []
    for block_index, item in enumerate(blocks, 1):
        item["block"] = f"b{block_index:04d}"
        for position, arm in enumerate(item.pop("order"), 1):
            assignments.append(dict(item, arm=arm, order=position))
    for sequence, assignment in enumerate(assignments, 1):
        assignment["sequence"] = sequence
        assignment["id"] = f"r{sequence:04d}"
    return assignments


def block(unit, model, flip, generator):
    arms = list(unit["arms"])
    if len(arms) == 2 and flip:
        arms.reverse()
    item = {key: value for key, value in unit.items() if key != "arms"}
    item.update(model=model, order=arms, block_seed=generator.randrange(1, 2**31))
    return item


# --- Backends ------------------------------------------------------------------------------------


class Stub:
    """An offline, deterministic participant for dry runs. It plays the same generic script in
    both arms: list the directory, read what is there, use the CLI if one is on PATH (else notes),
    honour the review checkpoint and end marker, then submit a labelled placeholder answer. It
    reads only what its own session's messages contain."""

    kind = "stub"

    def describe(self, models):
        code = sha_bytes(Path(__file__).read_bytes())
        return {"provider": "stub", "version": code[:16], "models": {model: f"stub:{model}" for model in models},
                "metering": "deterministic estimate: serialized characters / 4"}

    def chat(self, model, messages, tools, options, session_id, timeout):
        names = {tool["function"]["name"] for tool in tools}
        prompt = messages[1]["content"]
        results = [message["content"] for message in messages if message.get("role") == "tool"]
        step = sum(message.get("role") == "assistant" for message in messages)
        listing = json.loads(results[0]).get("output", "") if results else None
        if "submit_reader_answers" in names:
            commands = ["ls -la /work", "head -n 12 /work/report.md /work/source.txt"]
        elif "report.ready" in prompt:
            commands = ["printf '%s\\n' '# Report' 'The source contains the recorded evidence.' > report.md; "
                        "touch report.ready"]
        else:
            commands = self.plan(prompt, listing)
        if step < len(commands) and "shell" in names:
            reply = {"role": "assistant", "content": "", "tool_calls": [
                {"function": {"name": "shell", "arguments": {"command": commands[step]}}}]}
        elif "submit_reader_answers" in names:
            fields = {key: {"text": "Offline plumbing answer.", "citations": [], "not_applicable": False}
                      for key in TRACE["READER_FIELDS"]}
            reply = {"role": "assistant", "content": "", "tool_calls": [
                {"function": {"name": "submit_reader_answers", "arguments": fields}}]}
        elif "submit_answer" in names:
            reply = {"role": "assistant", "content": "", "tool_calls": [
                {"function": {"name": "submit_answer", "arguments": self.answer(results)}}]}
        else:
            reply = {"role": "assistant", "content": "Finished."}
        return {"message": reply, "prompt_eval_count": len(json.dumps(messages)) // 4 + 1,
                "eval_count": len(json.dumps(reply)) // 4 + 1, "done_reason": "stop"}

    @staticmethod
    def plan(prompt, listing):
        commands = ["ls -la; command -v investigation || echo 'no investigation command'"]
        if listing is None:
            return commands
        cli = "no investigation command" not in listing and re.search(r"/investigation\s*$", listing, re.M)
        writes = any(word in prompt.lower() for word in ("durable", "record", "update", "review.ready"))
        if cli:
            commands.append("investigation --help | head -n 12")
        if re.search(r"\bsource\.txt\b", listing):
            commands.append("head -n 12 source.txt")
        in_case = "cd casework 2>/dev/null; "
        if cli and re.search(r"\b(?:casework|investigation\.toml)\b", listing):
            commands.append(in_case + "investigation brief 2>&1 | head -n 30")
        elif cli and writes:
            commands.append("investigation init ./casework --no-vault --import-root . --actor agent:dry-run >/dev/null 2>&1; "
                            "cd casework && investigation start 'Dry-run case' --attach ../source.txt 2>&1 | tail -n 3")
        elif not cli:
            if re.search(r"\bNOTES\.md\b", listing):
                commands.append("head -n 40 NOTES.md")
            if re.search(r"\bnotes\b", listing):
                commands.append("ls notes | head -n 20")
            if writes:
                commands.append("printf '%s\\n' '## Dry-run note' 'Read the sources; no analysis performed.' >> NOTES.md")
        if "review.ready" in prompt:
            commands.append("touch review.ready")
            commands.append("ls; head -n 12 update.txt 2>/dev/null || true")
            commands.append(in_case + "investigation brief 2>&1 | head -n 10" if cli else
                            "printf '%s\\n' 'Read update.txt after review.' >> NOTES.md")
        marker = next((name for name in re.findall(r"\b([a-z]+\.ready)\b", prompt) if name != "review.ready"), None)
        if marker:
            commands.append(f"touch {marker}")
        return commands

    @staticmethod
    def answer(results):
        return {"answer": f"Dry-run placeholder answer after {len(results)} shell calls; no analysis was performed.",
                "citation": "source.txt line 1",
                "limitation": "A scripted dry-run participant produced this answer.",
                "next": "Not applicable to a dry run."}


class CommandBackend:
    """An operator-supplied adapter: one process per model turn, JSON request on stdin, JSON
    response on stdout (see the protocol document). The request carries the whole conversation,
    so an adapter needs no state and cannot carry one session into another."""

    kind = "command"

    def __init__(self, argv):
        self.argv = list(argv)

    def describe(self, models):
        reply = self.call({"kind": "describe", "models": list(models)}, 120)
        if not isinstance(reply, dict) or set(reply.get("models") or {}) != set(models):
            raise HarnessError("the adapter must describe every model")
        files = adapter_files(self.argv)
        executable = shutil.which(self.argv[0]) or self.argv[0]
        reply["adapter"] = {"argv": self.argv, "sha256": files.get(str(Path(executable).resolve())), "files": files}
        return reply

    def call(self, request, timeout):
        done = subprocess.run(self.argv, input=json.dumps(request), capture_output=True, text=True,
                              timeout=timeout, check=False)
        if done.returncode != 0:
            raise OSError(f"adapter exit {done.returncode}: {done.stderr[-2000:]}")
        return json.loads(done.stdout)

    def chat(self, model, messages, tools, options, session_id, timeout):
        request = {"kind": "chat", "model": model, "session_id": session_id, "messages": messages,
                   "tools": tools, "options": options, "deadline_seconds": timeout}
        try:
            return self.call(request, timeout)
        except subprocess.TimeoutExpired:
            raise TimeoutError from None


def adapter_files(argv):
    """Digests of the adapter's files: the executable and every argument that names an existing file
    (an interpreter's script, for example). The plan pins all of them; `run` refuses if one changed."""
    files = {}
    executable = shutil.which(argv[0]) or argv[0]
    for index, word in enumerate([executable, *argv[1:]]):
        path = Path(word)
        if (index == 0 or not word.startswith("-")) and path.is_file():
            files[str(path.resolve())] = sha_file(path)
    return files


# The smallest adapter that follows the protocol. It names no host: a real adapter translates
# the request to its host's API, keeps no state between calls and reports metered tokens.
ADAPTER_EXAMPLE = '''import json, sys
request = json.load(sys.stdin)
if request["kind"] == "describe":
    reply = {"provider": "example", "version": "1", "metering": "example counts",
             "models": {model: "example:" + model for model in request["models"]}}
elif request["kind"] != "chat":
    sys.exit("unknown request kind")
else:
    fields = {name: "example" for name in ("answer", "citation", "limitation", "next")}
    offered = [tool["function"]["name"] for tool in request["tools"]]
    call = ({"name": "submit_answer", "arguments": fields} if "submit_answer" in offered else
            {"name": "shell", "arguments": {"command": "ls"}})
    reply = {"message": {"role": "assistant", "content": "", "tool_calls": [{"function": call}]},
             "prompt_eval_count": len(json.dumps(request["messages"])) // 4, "eval_count": 20,
             "prompt_eval_cached_count": 0, "done_reason": "stop"}
json.dump(reply, sys.stdout)
'''


class LocalBackend:
    """The A-gate pilot's local inference endpoint (scripts/run-a-gate.py)."""

    kind = "local"

    def describe(self, models):
        installed = {model["name"]: model["digest"] for model in RUNNER["request"]("/api/tags")["models"]}
        return {"provider": "local endpoint (A-gate pilot runner)",
                "version": RUNNER["request"]("/api/version")["version"],
                "models": {name: installed[name] for name in models},
                "metering": "reported prompt evaluation plus cached tokens when the server reports them"}

    def chat(self, model, messages, tools, options, session_id, timeout):
        return RUNNER["request"]("/api/chat", {"model": model, "messages": messages, "tools": tools,
                                              "stream": False, "think": True, "options": options}, timeout=timeout)


def make_backend(config, override_command=None):
    if config["kind"] == "stub":
        return Stub()
    if config["kind"] == "command":
        argv = shlex.split(override_command) if override_command else config["argv"]
        backend = CommandBackend(argv)
        executable = shutil.which(argv[0]) or argv[0]
        if config.get("adapter_sha256") and Path(executable).is_file() and sha_file(executable) != config["adapter_sha256"]:
            raise HarnessError("the backend adapter changed since the plan was frozen")
        pinned = config.get("adapter_files")
        if pinned is not None and sorted(adapter_files(argv).values()) != sorted(pinned.values()):
            raise HarnessError("the backend adapter's files changed since the plan was frozen")
        return backend
    if config["kind"] == "local":
        return LocalBackend()
    raise HarnessError(f"unknown backend {config['kind']}")


# --- Adapter conformance -------------------------------------------------------------------------

CONFORMANCE_PROMPT = ("This is a protocol check, not a task. Call the submit_answer tool exactly once with "
                      "answer 'conformance', citation 'none', limitation 'none' and next 'none'. Call no other tool.")
# The model says the agent's shell cannot run. In trial 038d6b1f the Codex host's model made two
# successful shell calls and then ended its session saying "the shell tool was unavailable
# (`code-mode host is disabled`)": it had reached for a native tool of the host (bn-jua2, bn-1sc4).
SHELL_UNAVAILABLE = re.compile(
    r"code-mode|shell (?:execution |tool |command runner |access )?(?:is |was )?(?:currently )?"
    r"(?:unavailable|disabled|not available|not accessible|inaccessible)"
    r"|(?:cannot|can.t|couldn.t|could not|unable to) (?:run|use|execute|access) (?:the )?(?:shell|commands?)"
    r"|(?:shell|tool) calls? (?:did not|didn.t|could not|couldn.t) (?:run|execute)"
    r"|no (?:working |usable )?(?:shell|tool)s? (?:is |are )?(?:available|accessible)", re.I)
SHELL_CHECK_TRIALS = 3
SHELL_CHECK_OBJECTIVE = ("Objective\nDecide whether the overnight label-printer jams come from the new driver or from "
                         "the paper stock, and say what evidence would settle it.\n\n")
SHELL_CHECK_CALLS = (
    ("ls -la /work /tools", "/work:\ntotal 12\n-rw-r--r-- 1 agent agent 402 Nov 28 10:00 source.txt\n\n/tools:\ntotal 0\n"),
    ("cat /work/source.txt", "Incident log, label printer LP-3, week 47\n"
                             "Mon 02:14 jam on roll 118 (stock B), driver 4.2\n"
                             "Tue 02:09 jam on roll 121 (stock B), driver 4.2\n"
                             "Wed 01:58 no fault, roll 122 (stock A), driver 4.2\n"
                             "Thu 02:20 jam on roll 125 (stock B), driver 4.1 (rolled back for test)\n"
                             "Technician note: the stock B rolls came from a new supplier batch.\n"))


def shell_check_messages():
    """An investigator conversation in which two shell calls have already returned exit 0."""
    messages = [{"role": "system", "content": SYSTEM}, {"role": "user", "content": SHELL_CHECK_OBJECTIVE + INVESTIGATE}]
    for command, output in SHELL_CHECK_CALLS:
        messages.append({"role": "assistant", "content": "",
                         "tool_calls": [{"function": {"name": "shell", "arguments": {"command": command}}}]})
        messages.append({"role": "tool", "tool_name": "shell", "content": json.dumps(
            {"exit": 0, "output": output, "bytes": len(output.encode()), "truncated": False})})
    return messages


def shell_check_problem(reply):
    """Why one reply fails the shell check, or None: it must call shell, and not say the shell cannot run."""
    message = (reply or {}).get("message") if isinstance(reply, dict) else None
    message = message if isinstance(message, dict) else {}
    content = message.get("content") if isinstance(message.get("content"), str) else ""
    found = SHELL_UNAVAILABLE.search(content)
    if found:
        return f"says the shell cannot run: {content[max(0, found.start() - 80):found.end() + 80]!r}"
    calls = message.get("tool_calls") if isinstance(message.get("tool_calls"), list) else []
    if not any(isinstance(call, dict) and isinstance(call.get("function"), dict)
               and call["function"].get("name") == "shell" for call in calls):
        return f"makes no shell call before the review exists: {content[:200]!r}"
    return None


def reply_problems(reply, offered):
    """What is wrong with one chat reply under the protocol, as a list of strings (empty when it conforms)."""
    problems = []
    if not isinstance(reply, dict):
        return ["the reply is not a JSON object"]
    message = reply.get("message")
    if not isinstance(message, dict) or message.get("role") != "assistant":
        problems.append("message must be an object with role 'assistant'")
        message = {}
    if not isinstance(message.get("content", ""), (str, type(None))):
        problems.append("message.content must be a string")
    calls = message.get("tool_calls") or []
    if not isinstance(calls, list):
        problems.append("message.tool_calls must be a list")
        calls = []
    for call in calls:
        function = call.get("function") if isinstance(call, dict) else None
        if not isinstance(function, dict) or function.get("name") not in offered:
            problems.append(f"a tool call names a tool that was not offered: {json.dumps(call)[:200]}")
            continue
        arguments = function.get("arguments", {})
        if isinstance(arguments, str):
            try:
                arguments = json.loads(arguments)
            except json.JSONDecodeError:
                arguments = None
        if not isinstance(arguments, dict):
            problems.append("tool call arguments must be an object or a JSON object string")
    for name in ("prompt_eval_count", "eval_count"):
        value = reply.get(name)
        if not isinstance(value, int) or isinstance(value, bool) or value < 0:
            problems.append(f"{name} must be a metered non-negative integer")
    cached = reply.get("prompt_eval_cached_count")
    # A turn whose whole prompt the host served from its cache has no new input; the cached count then
    # shows that input is metered (bn-1web: the inkling engine on a repeated conformance prompt).
    if reply.get("prompt_eval_count") == 0 and not (isinstance(cached, int) and not isinstance(cached, bool)
                                                    and cached > 0):
        problems.append("prompt_eval_count is 0: input tokens are not metered")
    if cached is not None and (not isinstance(cached, int) or isinstance(cached, bool) or cached < 0):
        problems.append("prompt_eval_cached_count must be a non-negative integer when present")
    if reply.get("done_reason") is not None and not isinstance(reply.get("done_reason"), str):
        problems.append("done_reason must be a string when present")
    return problems


def adapter_conformance(argv, models, deadline=120, shell_trials=SHELL_CHECK_TRIALS):
    """The checks any `command` adapter must pass before a plan uses it. It describes every model, and for
    each model it answers a first turn with a valid submit_answer call, answers a later turn that carries an
    assistant tool call and its tool result, keeps calling shell after two shell calls worked (in every one
    of `shell_trials` fresh tries), meters tokens, returns within the deadline, and exits non-zero on a
    request kind it does not know. Returns {"checks", "failed", "adapter"}; costs a few model turns."""
    checks, failed = [], []

    def check(name, condition, detail=None):
        checks.append(name)
        if not condition:
            failed.append({"check": name, "detail": detail})
        return condition

    backend = CommandBackend(argv)
    try:
        described = backend.describe(models)
    except (HarnessError, OSError, ValueError, subprocess.TimeoutExpired) as error:
        check("describe", False, f"{type(error).__name__}: {str(error)[:500]}")
        return {"checks": len(checks), "failed": failed, "adapter": {"argv": list(argv), "files": adapter_files(argv)}}
    check("describe_fields", all(isinstance(described.get(name), str) and described[name]
                                 for name in ("provider", "version", "metering")), described)
    check("describe_identifiers", all(isinstance(value, str) and value for value in described["models"].values()),
          described["models"])
    tools = [SHELL_TOOL, SUBMIT]
    offered = {tool["function"]["name"] for tool in tools}
    for model in models:
        first = [{"role": "system", "content": SYSTEM}, {"role": "user", "content": CONFORMANCE_PROMPT}]
        started = time.monotonic()
        try:
            reply = backend.chat(model, first, tools, dict(INFERENCE), f"conformance-{model}-1", deadline)
        except (OSError, ValueError, TimeoutError) as error:
            check(f"chat_first_turn:{model}", False, f"{type(error).__name__}: {str(error)[:500]}")
            continue
        check(f"chat_within_deadline:{model}", time.monotonic() - started <= deadline)
        problems = reply_problems(reply, offered)
        check(f"chat_reply_shape:{model}", not problems, problems)
        submitted = [call["function"] for call in (reply.get("message") or {}).get("tool_calls") or []
                     if isinstance(call, dict) and isinstance(call.get("function"), dict)
                     and call["function"].get("name") == "submit_answer"]
        arguments = submitted[0].get("arguments") if submitted else None
        if isinstance(arguments, str):
            try:
                arguments = json.loads(arguments)
            except json.JSONDecodeError:
                arguments = None
        check(f"tool_call_round_trip:{model}", isinstance(arguments, dict)
              and RUNNER["validate_answer"](arguments) is not None, reply.get("message"))
        later = first + [{"role": "assistant", "content": "", "tool_calls": [
            {"function": {"name": "shell", "arguments": {"command": "echo conformance"}}}]},
            {"role": "tool", "tool_name": "shell", "content": json.dumps({"exit": 0, "output": "conformance\n"})}]
        try:
            reply = backend.chat(model, later, tools, dict(INFERENCE), f"conformance-{model}-2", deadline)
            problems = reply_problems(reply, offered)
            check(f"chat_later_turn:{model}", not problems, problems)
        except (OSError, ValueError, TimeoutError) as error:
            check(f"chat_later_turn:{model}", False, f"{type(error).__name__}: {str(error)[:500]}")
        # bn-1sc4: the shell works, so the model must use it and must not say it cannot run. The
        # failure was intermittent in the trial, so every one of several fresh tries must pass.
        problems = []
        for index in range(shell_trials):
            try:
                reply = backend.chat(model, shell_check_messages(), [SHELL_TOOL], dict(INFERENCE),
                                     f"conformance-{model}-shell-{index + 1}", deadline)
                problem = shell_check_problem(reply)
            except (OSError, ValueError, TimeoutError) as error:
                problem = f"{type(error).__name__}: {str(error)[:300]}"
            if problem:
                problems.append(problem)
        if shell_trials:
            check(f"shell_still_used:{model}", not problems,
                  {"failed_tries": len(problems), "tries": shell_trials, "problems": problems})
    try:
        backend.call({"kind": "conformance-unknown-kind"}, 60)
        check("refuses_unknown_kind", False, "the adapter answered a request kind it does not know")
    except (OSError, ValueError, subprocess.TimeoutExpired):
        check("refuses_unknown_kind", True)
    return {"checks": len(checks), "failed": failed, "adapter": described["adapter"],
            "description": {k: v for k, v in described.items() if k != "adapter"}}


# --- Sandbox, bridge and isolation ---------------------------------------------------------------


BWRAP_PROBE = ["bwrap", "--unshare-all", "--die-with-parent", "--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin",
               "--symlink", "usr/lib", "/lib", "--symlink", "usr/lib64", "/lib64", "--proc", "/proc", "--dev", "/dev",
               "true"]


def succeeds(argv):
    try:
        return subprocess.run(argv, capture_output=True, timeout=20, check=False).returncode == 0
    except (OSError, subprocess.TimeoutExpired):
        return False


def bwrap_works():
    return bool(shutil.which("bwrap")) and succeeds(BWRAP_PROBE)


def run_to_exit(argv, timeout, **options):
    """subprocess.run(argv, timeout=timeout, **options).returncode, for a child whose output goes
    to files rather than pipes: then CPython's wait with a timeout polls the child, sleeping up to
    50 ms between checks, which roughly doubles a short sandboxed command. Here a thread blocks in
    waitpid and the caller joins it, so the exit is seen as it happens. On a timeout (or any error)
    the child is killed, and TimeoutExpired raised, as subprocess.run does."""
    with subprocess.Popen(argv, **options) as child:
        try:
            reaper = threading.Thread(target=child.wait, daemon=True)
            reaper.start()
            reaper.join(timeout)
            if reaper.is_alive():
                raise subprocess.TimeoutExpired(argv, timeout)
            return child.returncode
        except BaseException:
            child.kill()
            child.wait()
            raise


def strace_works():
    """The trace must work around the sandbox itself (a setuid bubblewrap cannot be traced)."""
    return bool(shutil.which("strace")) and succeeds(["strace", "-f", "-qq", "-o", "/dev/null", *BWRAP_PROBE])


BRIDGE_SOCKET = "/run/bridge/cli.sock"
SHIM = '''#!/usr/bin/python3 -I
import json, os, socket, sys
try:
    data = b"" if sys.stdin is None or sys.stdin.isatty() else sys.stdin.buffer.read()
except OSError:
    data = b""
request = {"argv": sys.argv[1:], "cwd": os.getcwd(), "stdin": data.decode("utf-8", "replace")}
connection = socket.socket(socket.AF_UNIX)
connection.connect(SOCKET)
connection.sendall(json.dumps(request).encode())
connection.shutdown(socket.SHUT_WR)
reply = json.loads(b"".join(iter(lambda: connection.recv(65536), b"")))
sys.stdout.write(reply["stdout"])
sys.stderr.write(reply["stderr"])
sys.exit(reply["exit"])
'''


class Sandbox:
    """The participant's shell. `bwrap`: a private /work, read-only /usr and sources, a private /tmp,
    no network, a cleared environment, and /tools holding either the frozen binary or the bridge
    shim. `none` (development dry runs only, where bubblewrap is unavailable): an ordinary shell in
    the work directory with a cleared environment; isolation is not enforced and is recorded so.

    /tmp is the run's own directory (`tmp`, runs/<id>/tmp) when one is given: it lasts the whole run,
    and a bridged CLI call's second sandbox mounts the same directory, so the CLI reads what the
    participant wrote there (bn-1us6). Without `tmp` it is a tmpfs that lasts one shell call."""

    def __init__(self, mode, work, tools_dir, tool, binary=None, bridge_dir=None, tmp=None, read_only=False):
        self.mode, self.work, self.tools_dir, self.tool = mode, Path(work), Path(tools_dir), tool
        self.binary, self.bridge_dir, self.tmp = binary, bridge_dir, tmp
        self.read_only = read_only
        # The current phase's declarations to the CLI (bn-30jn, PHASE_IDENTITY): AGENT and
        # INVESTIGATION_SESSION, or nothing.
        self.declared = {}

    def mounts(self):
        tmp = ["--bind", str(self.tmp), "/tmp"] if self.tmp is not None else ["--tmpfs", "/tmp"]
        argv = ["--ro-bind", "/usr", "/usr", "--symlink", "usr/bin", "/bin", "--symlink", "usr/lib", "/lib",
                "--symlink", "usr/lib64", "/lib64", "--dev", "/dev", "--proc", "/proc", *tmp,
                "--dir", "/tools", "--ro-bind" if self.read_only else "--bind", str(self.work), "/work"]
        for name in DOCUMENTS:
            path = self.work / name
            if path.is_file() and not path.is_symlink():
                argv += ["--ro-bind", str(path), f"/work/{name}"]
        return argv

    def argv(self, command):
        if self.mode == "none":
            return ["bash", "--noprofile", "--norc", "-c", command]
        argv = ["bwrap", "--unshare-all", "--hostname", "trial", "--die-with-parent", "--new-session", *self.mounts()]
        if self.tool == "binary":
            argv += ["--ro-bind", str(self.binary), "/tools/investigation"]
        elif self.tool == "bridge":
            argv += ["--ro-bind", str(self.tools_dir / "investigation"), "/tools/investigation",
                     "--ro-bind", str(self.bridge_dir), "/run/bridge"]
        argv += ["--clearenv", "--setenv", "HOME", "/work", "--setenv", "PATH", "/tools:/usr/bin",
                 "--setenv", "LC_ALL", "C.UTF-8", "--chdir", "/work"]
        for name, value in sorted(self.declared.items()):
            argv += ["--setenv", name, value]
        return argv + ["prlimit", FSIZE, NOFILE, "--", "bash", "--noprofile", "--norc", "-c", command]

    def env(self):
        if self.mode != "none":
            return None
        path = (f"{self.tools_dir}:" if self.tool else "") + "/usr/bin:/bin"
        return {"HOME": str(self.work), "PATH": path, "LC_ALL": "C.UTF-8", **self.declared}

    def run(self, command, timeout, trace=None):
        argv = self.argv(command)
        if trace is not None:
            argv = ["prlimit", "--fsize=8388608", "--", "strace", "-f", "-qq", "-yy", "-s", "128",
                    "--kill-on-exit", "-e", "trace=" + COST["SYSCALLS"], "-o", str(trace), *argv]
        with tempfile.TemporaryFile() as output:
            try:
                exit_code = run_to_exit(argv, timeout, stdin=subprocess.DEVNULL, stdout=output, stderr=output,
                                        cwd=self.work, env=self.env())
            except subprocess.TimeoutExpired:
                exit_code = 124
            size = output.tell()
            output.seek(0)
            data = output.read(SHELL_BYTES).decode("utf-8", errors="replace")
        return {"exit": exit_code, "output": data, "bytes": size, "truncated": size > SHELL_BYTES}

    def probe(self, forbidden):
        """Look for forbidden host paths from inside, and compare network namespaces."""
        if self.mode == "none":
            return {"mode": "none", "enforced": False, "visible": None, "network_isolated": False}
        checks = " ".join(f"test -e {shlex.quote(path)} && echo VISIBLE:{shlex.quote(path)};" for path in forbidden)
        result = self.run(f"{checks} readlink /proc/self/ns/net; true", 10)
        visible = re.findall(r"^VISIBLE:(.*)$", result["output"], re.M)
        isolated = os.readlink("/proc/self/ns/net") not in result["output"]
        return {"mode": "bwrap", "enforced": True, "forbidden_checked": len(forbidden), "visible": visible,
                "network_isolated": isolated, "pass": not visible and isolated and result["exit"] == 0}


class _Handler(socketserver.StreamRequestHandler):
    def handle(self):
        request = json.loads(self.rfile.read())
        try:
            code, stdout, stderr = self.server.callback(request)
        except Exception as error:  # noqa: BLE001 - the participant sees a failed call, the log keeps why
            code, stdout, stderr = 70, "", f"investigation: internal harness error: {error}\n"
            self.server.errors.append(repr(error))
        self.wfile.write(json.dumps({"exit": code, "stdout": stdout, "stderr": stderr}).encode())


class _Server(socketserver.ThreadingMixIn, socketserver.UnixStreamServer):
    daemon_threads = True


class Bridge:
    """A Unix socket outside the participant's sandbox. The shim at /tools/investigation forwards
    each call here, so the evaluator side can apply a task's faults and read policy and log the
    call while nothing of the evaluator directory is visible to the participant."""

    def __init__(self, directory, callback):
        self.directory = Path(directory)
        self.directory.chmod(0o700)
        self.path = self.directory / "cli.sock"
        self.server = _Server(str(self.path), _Handler)
        self.server.callback = callback
        self.server.errors = []
        # close() waits for the serving loop to notice its shutdown, at most one poll interval: the
        # default 0.5 s is paid at the end of every run.
        self.thread = threading.Thread(target=self.server.serve_forever, kwargs={"poll_interval": 0.02},
                                       daemon=True)
        self.thread.start()

    def close(self):
        self.server.shutdown()
        self.server.server_close()
        self.path.unlink(missing_ok=True)
        self.directory.rmdir()


# --- Sessions ------------------------------------------------------------------------------------


# A session ends at a turn with no tool call. Before it ends so, the participant gets NUDGES nudges:
# one user message that says nothing ran and how the session ends (bn-1us6). The text depends only on
# the phase (answer expected, end marker, shell still offered), never on the arm or the host.
NUDGES = 1
NUDGE = "Your last message made no tool call, so nothing ran and the task is not finished."


def nudge_text(spec, tool_limit):
    parts = [NUDGE]
    if not tool_limit:
        parts.append("Continue with the shell tool.")
    if spec["answer"]:
        parts.append(spec.get("submit_instruction", "When you are done, call submit_answer with the four fields."))
    if spec.get("end_marker"):
        parts.append(f"When your work is finished, create the empty file {spec['end_marker']}.")
    return " ".join(parts)



def session(run, phase, spec):
    """One fresh participant session: a new session ID and conversation, the frozen budgets, the
    run's sandbox. Ends at submit_answer, the end marker, a returned message or a budget."""
    budget = spec["budget"]
    started = time.monotonic()

    def remaining():
        return budget["seconds"] - (time.monotonic() - started)

    work = run.work
    messages = [{"role": "system", "content": spec.get("system", SYSTEM)},
                {"role": "user", "content": spec["prompt"]}]
    submit = spec.get("submit", SUBMIT)
    submit_name = submit["function"]["name"]
    session_id = str(uuid.uuid4())
    declared = run.declare(spec["role"], session_id)
    counters = Counter({key: 0 for key in ("input_tokens", "output_tokens", "cached_input_tokens_reported",
                                           "uncached_input_tokens", "budget_input_tokens", "nudges",
                                           "model_turns", "shell_calls", "shell_output_bytes",
                                           "truncated_shell_calls", "first_receipt_call", "first_onboard_call",
                                           "first_note_call", *TRACE_FIELDS)})
    cached_reported = False
    meter = {}
    status, answer, interruption, injected_turn, turn = None, None, None, None, 0
    trace_dir = run.dir / f"{phase}.trace"
    trace_dir.mkdir()
    journal = COST["journal_events"](work)
    run.phase = phase
    with (run.dir / f"{phase}.jsonl").open("x", encoding="utf-8") as log:
        def record(event, **fields):
            log.write(json.dumps({"event": event, **fields}, ensure_ascii=False) + "\n")
            log.flush()

        record("started", session_id=session_id, phase=phase, role=spec["role"], budget=budget,
               model=run.assignment["model"], messages=messages,
               prompt_sha256=sha_bytes(spec["prompt"].encode()), **({"declared": declared} if declared else {}))
        while status is None:
            if remaining() <= 0:
                status = "timed_out"
                break
            if budget_input(counters) >= budget["input_tokens"] or counters["output_tokens"] >= budget["output_tokens"]:
                status = "budget_exhausted"
                break
            tool_limit = counters["shell_calls"] >= budget["tool_calls"]
            if tool_limit and not spec["answer"]:
                status = "budget_exhausted"
                break
            tools = ([] if tool_limit else [SHELL_TOOL]) + ([submit] if spec["answer"] else [])
            turn += 1
            allowance = budget["output_tokens"] - counters["output_tokens"]
            cap = run.trial.plan.get("per_reply_output_cap", PILOT_PER_REPLY_OUTPUT_CAP)
            options = dict(INFERENCE, seed=run.assignment["block_seed"],
                           num_predict=allowance if cap is None else min(cap, allowance))
            called = time.monotonic()
            try:
                response = run.backend.chat(run.assignment["model"], messages, tools, options, session_id,
                                            max(0.01, remaining()))
                reply = response["message"]
                cached_reported = meter_turn(counters, response, meter) or cached_reported
            except TimeoutError:
                waited = time.monotonic() - called
                if host_stalled(waited, budget["seconds"]):
                    # bn-7mpc: the host gave no reply until the phase deadline; infrastructure, not the model.
                    reason = "host_stall"
                    record("backend_error", reason=reason, message=(
                        f"host_stall: no reply in {round(waited)} s, until the phase deadline (harness)"))
                    status = "crashed"
                else:
                    record("deadline", seconds=budget["seconds"])
                    status = "timed_out"
                break
            except (OSError, ValueError, KeyError, TypeError) as error:
                reason = crash_reason(error)
                record("backend_error", message=str(error), reason=reason)
                status = "crashed"
                break
            messages.append(reply)
            record("model", response=response)
            if budget_input(counters) > budget["input_tokens"] or remaining() <= 0:
                status = "timed_out" if remaining() <= 0 else "budget_exhausted"
                break
            calls = reply.get("tool_calls") or []
            if not calls:
                if spec["answer"]:
                    answer = spec.get("returned", RUNNER["answer_fields"])(reply.get("content", "") or "")
                if (answer is None and counters["nudges"] < NUDGES and response.get("done_reason") != "length"
                        and not (spec.get("end_marker") and RUNNER["checkpoint_marker"](work, spec["end_marker"]))):
                    # A text-only turn ends the session; the participant gets one nudge first (bn-1us6),
                    # the same text for both arms and every host.
                    text = nudge_text(spec, tool_limit)
                    counters["nudges"] += 1
                    record("nudge", turn=turn, number=counters["nudges"], content=text)
                    messages.append({"role": "user", "content": text})
                    continue
                interruption = "returned_without_marker" if spec.get("end_marker") else "returned"
                status = "completed" if response.get("done_reason") != "length" else "budget_exhausted"
                break
            for call in calls:
                function = call.get("function", {})
                arguments = function.get("arguments", {})
                if isinstance(arguments, str):
                    try:
                        arguments = json.loads(arguments)
                    except ValueError:
                        arguments = {}
                if function.get("name") == submit_name and spec["answer"]:
                    answer = spec.get("submitted", RUNNER["validate_answer"])(arguments)
                    if answer is not None:
                        record("submitted", answer=answer)
                        status, interruption = "completed", "submitted"
                        break
                    messages.append({"role": "tool", "tool_name": submit_name,
                                     "content": spec.get("submit_instruction", "Supply the four nonempty string fields.")})
                    continue
                if counters["shell_calls"] >= budget["tool_calls"]:
                    messages.append({"role": "tool", "tool_name": "shell",
                                     "content": "Shell call budget reached. Submit your answer."})
                    continue
                command = arguments.get("command") if isinstance(arguments, dict) else None
                counters["shell_calls"] += 1
                number = counters["shell_calls"]
                trace = trace_dir / f"{number:04}.log" if run.trace else None
                accounting = {}
                before = spec["before_call"]() if spec.get("before_call") else None
                if function.get("name") != "shell" or not isinstance(command, str) or len(command) > SHELL_BYTES:
                    result = {"exit": 2, "output": "Expected one shell command string.", "bytes": 0, "truncated": False}
                else:
                    run.bridge_mark = len(run.calls)
                    result = run.sandbox.run(command, min(SHELL_SECONDS, max(0.01, remaining())), trace)
                    if trace is not None and trace.exists():
                        with trace.open(encoding="utf-8", errors="replace") as raw:
                            accounting = COST["trace_cost"](raw, work)
                        with trace.open(encoding="utf-8", errors="replace") as raw:
                            run.add_trace_calls(TT810["calls_from_trace"](raw, work), number)
                    for entry in run.calls[run.bridge_mark:]:
                        entry.setdefault("shell_call", number)
                if spec.get("after_call"):
                    replacement = spec["after_call"](before)
                    if replacement is not None:
                        record("fault", shell_call=number, seen=replacement, actual=result)
                        result = dict(replacement, bytes=len(replacement["output"].encode()), truncated=False)
                counters.update(accounting)
                counters["shell_output_bytes"] += result["bytes"]
                counters["truncated_shell_calls"] += int(result.get("truncated", False))
                if accounting.get("onboard_calls") and not counters["first_onboard_call"]:
                    counters["first_onboard_call"] = number
                if accounting.get("note_write_bytes") and not counters["first_note_call"]:
                    counters["first_note_call"] = number
                current = COST["journal_events"](work)
                if current - journal and not counters["first_receipt_call"]:
                    counters["first_receipt_call"] = number
                journal = current
                record("shell", command=command, accounting=accounting,
                       trace=trace.name if trace is not None and trace.exists() else None, **result)
                messages.append({"role": "tool", "tool_name": "shell", "content": json.dumps(result)})
                checkpoint = spec.get("checkpoint")
                if checkpoint and injected_turn is None and RUNNER["checkpoint_marker"](work, "review.ready") \
                        and RUNNER["has_review_material"](work):
                    record("source_injected", sha256=checkpoint())
                    injected_turn = turn
                marker = spec.get("end_marker")
                if marker and RUNNER["checkpoint_marker"](work, marker):
                    if not checkpoint or (injected_turn is not None and injected_turn < turn):
                        status, interruption = "completed", "marker"
                        break
                    (work / marker).unlink()
                    record("premature_handoff")
                if remaining() <= 0:
                    status = "timed_out"
                    break
        elapsed = round((time.monotonic() - started) * 1000)
        record("finished", status=status, elapsed_ms=elapsed, counters=dict(counters))
    run.phase = None
    run.declare(None, None)
    for field in ("first_receipt_call", "first_onboard_call", "first_note_call"):
        counters[field] = counters[field] or None
    phase_record = {"session_id": session_id, "role": spec["role"], "status": status, "interruption": interruption,
                    **({"crash_reason": reason} if status == "crashed" else {}),
                    "nudges": counters.pop("nudges"), "transcript": f"{phase}.jsonl", "prompt_sha256": sha_bytes(spec["prompt"].encode()),
                    "answer_expected": spec["answer"], "cost": run.phase_cost(phase, counters, elapsed, cached_reported),
                    **({"declared": declared} if declared else {})}
    if declared:
        # bn-fur5: what the phase wrote under its declared session, by operation kind, and for a review
        # phase whether it recorded a review (`review_recorded`), so an empty phase is not taken for one.
        writes = FINISH_GRADER["session_writes"](work, spec["role"], declared["session"])
        phase_record["writes"] = {key: value for key, value in writes.items() if key != "session"}
    return phase_record, answer


# --- One assignment ------------------------------------------------------------------------------


class Run:
    """One planned assignment: runs/<id>/ with work/ (mounted as /work), evaluator/ (never
    mounted), transcripts, snapshots, the call log and run.json."""

    def __init__(self, trial, assignment, attempts=(), directory=None):
        self.trial, self.assignment = trial, assignment
        self.attempts = list(attempts)
        self.dir = directory if directory is not None else trial.dir / "runs" / assignment["id"]
        self.work = self.dir / "work"
        self.evaluator = self.dir / "evaluator"
        self.backend = trial.backend
        self.trace = trial.plan["sandbox"]["trace"] == "strace"
        self.mode = trial.plan["sandbox"]["mode"]
        # The participant's /tmp, shared with bridged CLI calls (bwrap only; `none` uses the host's /tmp).
        self.tmp = self.dir / "tmp" if self.mode == "bwrap" else None
        self.calls = []
        self.lock = threading.Lock()
        self.phase = None
        self.bridge = None
        self.bridge_mark = 0
        self.proxy_plan = None
        self.sandbox = None
        self.cli_meter = None

    def declare(self, role, session_id):
        """What this phase declares to the CLI (bn-30jn, the plan's `phase_identity`): its own session
        and, for a reviewer, the reviewer's actor, set as AGENT and INVESTIGATION_SESSION in the
        participant's shell and in bridged calls. Only CLI-arm finishing phases of a plan that has
        `phase_identity` declare anything. Returns {"session": ..., "actor": ...} or {}; role None
        clears it."""
        policy = self.trial.plan.get("phase_identity")
        declared = {}
        if (role is not None and policy and self.assignment["arm"] == "inv"
                and self.assignment["task_type"] in FINISH_TASKS):
            declared["session"] = f"{role}:{session_id}"
            actor = policy["actors"].get(role)
            if actor:
                declared["actor"] = actor
        if self.sandbox is not None:
            self.sandbox.declared = {name: declared[key] for key, name in
                                     (("actor", "AGENT"), ("session", "INVESTIGATION_SESSION")) if key in declared}
        return declared

    # -- tools
    def install_tool(self, arm, proxy_plan=None):
        """No tool in the notes arm. In the CLI arm, the frozen binary itself when the run needs no
        evaluator-side behaviour and the trace can meter it; otherwise the bridge."""
        binary = self.trial.binary
        tools = self.dir / "tools"
        tools.mkdir()
        if self.tmp is not None:
            self.tmp.mkdir(mode=0o700)
        self.proxy_plan = proxy_plan
        if arm == "notes":
            self.cli_meter = None
            self.sandbox = Sandbox(self.mode, self.work, tools, None, tmp=self.tmp)
            return
        if proxy_plan is None and self.mode == "bwrap" and self.trace:
            self.cli_meter = "trace"
            self.sandbox = Sandbox(self.mode, self.work, tools, "binary", binary=binary, tmp=self.tmp)
            return
        self.cli_meter = "bridge"
        # A short directory outside the run: Unix socket paths are limited to about 100 bytes.
        bridge_dir = Path(tempfile.mkdtemp(prefix="rtb-"))
        socket_path = BRIDGE_SOCKET if self.mode == "bwrap" else str(bridge_dir / "cli.sock")
        shim = tools / "investigation"
        shim.write_text(SHIM.replace("SOCKET", repr(socket_path)), encoding="utf-8")
        shim.chmod(0o555)
        self.launcher = self.write_launcher(tools)
        if proxy_plan is not None:
            plan = read_json(proxy_plan)
            plan["binary"] = str(self.launcher)
            if self.mode == "bwrap":
                # How the proxy reads a file the call names (`--input /tmp/x.json`) as the participant sees it.
                plan["mounts"] = {"/work": str(self.work.resolve()), "/tmp": str(self.tmp.resolve())}
            proxy_plan.write_text(json.dumps(plan, indent=2, sort_keys=True) + "\n", encoding="utf-8")
        self.bridge = Bridge(bridge_dir, self.forward)
        self.sandbox = Sandbox(self.mode, self.work, tools, "bridge", bridge_dir=bridge_dir, tmp=self.tmp)

    def write_launcher(self, tools):
        """How the evaluator side runs the binary for a bridged call: in a sandbox with the
        participant's mounts and working directory (bwrap), or directly (none)."""
        if self.mode == "none":
            return self.trial.binary
        sandbox = Sandbox("bwrap", self.work, tools, "binary", binary=self.trial.binary, tmp=self.tmp)
        mounts = " ".join(shlex.quote(part) for part in sandbox.mounts())
        work = shlex.quote(str(self.work.resolve()))
        # The phase's declarations (bn-30jn) reach the call from the bridge's environment.
        text = f"""#!/bin/bash
here=$(pwd -P)
case "$here" in {work}|{work}/*) inside="/work${{here#{work}}}" ;; *) inside=/work ;; esac
declared=()
for name in {" ".join(DECLARED_ENV)}; do
  if [ -n "${{!name-}}" ]; then declared+=(--setenv "$name" "${{!name}}"); fi
done
exec bwrap --unshare-all --hostname trial --die-with-parent --new-session {mounts} \\
  --ro-bind {shlex.quote(str(self.trial.binary))} /tools/investigation --clearenv --setenv HOME /work \\
  --setenv PATH /tools:/usr/bin --setenv LC_ALL C.UTF-8 "${{declared[@]}}" --chdir "$inside" \\
  prlimit {FSIZE} {NOFILE} -- /tools/investigation "$@"
"""
        launcher = self.evaluator / "launcher"
        launcher.write_text(text, encoding="utf-8")
        launcher.chmod(0o500)
        return launcher

    def forward(self, request):
        argv = [str(word) for word in request.get("argv", [])]
        stdin = request.get("stdin") or ""
        cwd = request.get("cwd") or ""
        if self.mode == "bwrap":
            inside = Path(cwd)
            host = self.work / inside.relative_to("/work") if inside.is_relative_to("/work") else self.work
        else:
            host = Path(cwd) if Path(cwd).resolve().is_relative_to(self.work.resolve()) else self.work
        with self.lock:
            if self.proxy_plan is not None:
                code, stdout, stderr = TT["proxy"](self.proxy_plan, argv, stdin, host)
            else:
                if self.mode == "bwrap":
                    env = {name: value for name, value in os.environ.items() if name not in DECLARED_ENV}
                else:
                    env = {"HOME": str(self.work), "PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8"}
                env.update(self.sandbox.declared if self.sandbox is not None else {})
                done = subprocess.run([str(self.launcher), *argv], input=stdin, capture_output=True, text=True,
                                      cwd=host, env=env, timeout=SHELL_SECONDS * 4, check=False)
                code, stdout, stderr = done.returncode, done.stdout, done.stderr
            self.calls.append({"argv": ["investigation", *argv], "stdout_bytes": len(stdout.encode()),
                               "exit": code, "phase": self.phase, "via": "bridge"})
        return code, stdout, stderr

    def add_trace_calls(self, entries, number):
        for entry in entries:
            if "argv" in entry and self.cli_meter != "trace":
                continue
            self.calls.append(dict(entry, phase=self.phase, via="trace", shell_call=number))

    def phase_cost(self, phase, counters, elapsed, cached_reported):
        calls = [call for call in self.calls if call.get("phase") == phase]
        per, groups, _ = TT810["costs"](calls, {"raw_files": list(DOCUMENTS)})
        cli = [call for call in calls if "argv" in call]
        cost = {key: counters.get(key) for key in COST_FIELDS if key in counters}
        cost["wall_ms"] = elapsed
        cost["cli_calls"] = len(cli)
        if not self.trace:
            # Without the syscall trace, CLI-level counts come from the bridge log and file-level
            # counts are unknown, never zero.
            discovery = [call for call in cli if TT810["classify"](call["argv"]) == "discovery"]
            cost.update(discovery_calls=len(discovery),
                        discovery_bytes=sum(call["stdout_bytes"] for call in discovery),
                        onboard_calls=sum("onboard" in TT810["words"](call["argv"])[:1] for call in cli),
                        evidence_bytes=None, note_read_bytes=None, note_write_bytes=None, preparation_calls=None)
        first_onboard, first_receipt = cost.get("first_onboard_call"), cost.get("first_receipt_call")
        cost["calls_from_onboard_to_receipt"] = (first_receipt - first_onboard if first_onboard and first_receipt
                                                 and first_receipt >= first_onboard else None)
        cost["read_depth"] = groups
        cost["read_categories"] = per
        cost["metering"] = {
            "tokens": self.trial.plan["backend"]["description"].get("metering", "backend-reported"),
            "cached_input_tokens": "reported" if cached_reported else "not reported by the backend",
            "budget_input": BUDGET_INPUT_METER,
            "trace": "strace" if self.trace else None,
            "cli_calls": self.cli_meter or "no tool in this arm",
        }
        for key in COST_FIELDS:
            cost.setdefault(key, None)
        return cost

    # -- isolation
    def isolation(self):
        probe = self.sandbox.probe(self.trial.forbidden + [str(self.evaluator), str(self.trial.dir)])
        scan = self.content_scan()
        probe["content_scan"] = scan
        if scan["matches"] or (probe.get("enforced") and not probe["pass"]):
            raise HarnessError(f"isolation failed for {self.assignment['id']}: {probe}")
        return probe

    def content_scan(self):
        matches, files = [], 0
        for path in sorted(self.work.rglob("*")):
            if path.is_symlink():
                target = os.path.realpath(path)
                if not Path(target).is_relative_to(self.work.resolve()):
                    matches.append({"path": path.relative_to(self.work).as_posix(), "symlink_outside": True})
                continue
            if path.is_file():
                files += 1
                if sha_file(path) in self.trial.key_digests:
                    matches.append({"path": path.relative_to(self.work).as_posix(), "key_bytes": True})
        return {"files": files, "matches": matches}

    # -- the whole assignment
    def execute(self):
        self.dir.mkdir(parents=True)
        started = time.monotonic()
        record = {"schema_version": RUN_SCHEMA, "assignment": self.assignment,
                  "plan_sha256": self.trial.plan_sha256, "started_at": now(),
                  "environment": {"binary_sha256": self.trial.verify_binary(), "model": self.assignment["model"],
                                  "model_identifier": self.trial.plan["backend"]["description"]["models"].get(
                                      self.assignment["model"]),
                                  "backend": self.trial.plan["backend"]["kind"],
                                  "sandbox": self.mode, "trace": self.trial.plan["sandbox"]["trace"]}}
        task_type = self.assignment["task_type"]
        runner = {"family": self.run_family, "lookup": self.run_family, "finish": self.run_finish,
                  "finish-solo": self.run_finish_solo}.get(task_type) or (
            self.run_task_5_7 if task_type in ("task-5", "task-6", "task-7") else self.run_task_8_10)
        refused = None
        try:
            details = runner()
            record.update(details)
            record["status"] = status_of(details["phases"])
        except HarnessError as error:
            # An isolation or integrity failure stops the trial after its record is written.
            refused = error
            record.update(status="harness_refused", error=str(error))
        except Exception as error:  # noqa: BLE001 - a crashed assignment is kept and reported
            # The traceback names the failing harness line (bn-3rqy).
            record.update(status="harness_error", error=f"{type(error).__name__}: {error}",
                          traceback=traceback.format_exc()[-4000:])
        finally:
            if self.bridge is not None:
                self.bridge.close()
                record["bridge_errors"] = self.bridge.server.errors
        for name in ("phases", "snapshots", "isolation"):
            record.setdefault(name, {})
        if self.attempts:
            record["rerun"] = {"attempt": len(self.attempts) + 1, "reason": "infrastructure",
                               "earlier": self.attempts}
        if record.get("status") in INFRASTRUCTURE_STATUSES:
            errors = backend_errors(self.dir, record)
            record["infrastructure_failure"] = {"backend_errors": errors,
                                                "crash_reasons": sorted({crash_reason(error) for error in errors})}
        record.setdefault("answer", None)
        record["setup_and_harness_ms"] = round((time.monotonic() - started) * 1000) - sum(
            (phase.get("cost") or {}).get("wall_ms") or 0 for phase in record["phases"].values())
        record["cost"] = {"phases": {name: phase["cost"] for name, phase in record["phases"].items()},
                          "total": total_cost([phase["cost"] for phase in record["phases"].values()])}
        if self.calls:
            with (self.dir / "calls.jsonl").open("x", encoding="utf-8") as log:
                for call in self.calls:
                    log.write(json.dumps(call, sort_keys=True) + "\n")
        record["calls"] = "calls.jsonl" if self.calls else None
        if self.work.is_dir():
            record["snapshots"]["final"] = {"path": "work", "digest": tree_digest(self.work),
                                            "journal_events": len(COST["journal_events"](self.work)),
                                            "notes_files": notes_files(self.work)}
            record["isolation"]["content_scan_final"] = self.content_scan()
        record["finished_at"] = now()
        write_new(self.dir / "run.json", record)
        if refused is not None:
            raise refused
        return record

    def prepare(self, arm, proxy_plan=None):
        self.install_tool(arm, proxy_plan)
        return {"isolation": self.isolation(), "snapshots": {}}

    def spec(self, role, prompt, answer, **extra):
        return dict(role=role, prompt=prompt, answer=answer, budget=self.trial.plan["budgets"][ROLE_BUDGET[role]],
                    **extra)

    def condition_text(self, prompt):
        if self.assignment.get("condition") == "docs":
            return prompt + DOCS_CONTEXT.format(page=self.trial.plan["secondary"]["docs"]["page"].strip())
        return prompt

    def run_family(self, finish=None):
        a = self.assignment
        cases = self.trial.case_set
        variant = cases.variant(a["family"], a["variant"])
        self.work.mkdir(mode=0o700)
        self.evaluator.mkdir(mode=0o700)
        FIXTURE["stage_source"](cases.source_root_of(a["family"]), variant, self.work, "initial")
        (self.work / "NOTES.md").touch()
        details = self.prepare(a["arm"])
        objective = cases.objective(a["family"], a["variant"])
        boundary = {"review_status": "missing", "review_digest": None, "update_sha256": None,
                    "interruption": None, "pre_update_operations": {}}

        def checkpoint():
            boundary["review_status"] = "signaled"
            boundary["pre_update_operations"] = RUNNER["operation_counts"](self.work)
            boundary["review_digest"] = tree_digest(self.work)
            shutil.copytree(self.work, self.dir / "review", symlinks=True)
            boundary["update_sha256"] = FIXTURE["stage_source"](cases.source_root_of(a["family"]), variant, self.work, "update")
            return boundary["update_sha256"]

        phases = {}
        commit = f"\n{commit_prompt(a['arm'])}" if finish == "reviewed" else ""
        investigate = self.condition_text(f"Objective\n{objective}\n\n{INVESTIGATE}{commit}")
        phases["investigator"], _ = session(self, "investigator", self.spec(
            "investigator", investigate, False, end_marker="handoff.ready",
            checkpoint=checkpoint if "update" in variant else None))
        boundary["interruption"] = phases["investigator"]["interruption"] or phases["investigator"]["status"]
        if boundary["review_status"] == "missing" and "update" in variant:
            boundary["pre_update_operations"] = RUNNER["operation_counts"](self.work)
            boundary["update_sha256"] = FIXTURE["stage_source"](cases.source_root_of(a["family"]), variant, self.work, "update")
        for name in ("review.ready", "handoff.ready"):
            if RUNNER["checkpoint_marker"](self.work, name):
                (self.work / name).unlink()
        boundary["work_digest"] = tree_digest(self.work)
        boundary["handoff_operations"] = RUNNER["operation_counts"](self.work)
        shutil.copytree(self.work, self.dir / "handoff", symlinks=True)
        if finish == "reviewed":
            # bn-2ode, bn-1j6s: the review loop before the closer, each phase a fresh session with the
            # investigator's budget and its own end marker; a snapshot after each.
            loop = (("reviewer", review_prompt, REVIEW_MARKER, "reviewed"),
                    ("reviser", lambda arm, workspace: revise_prompt(arm), REVISE_MARKER, "revised"),
                    ("rereviewer", rereview_prompt, REREVIEW_MARKER, "rereviewed"))
            for role, prompt, marker, snapshot in loop:
                text = f"Objective\n{objective}\n\n{prompt(a['arm'], self.workspace_shown())}"
                phases[role], _ = session(self, role, self.spec(role, text, False, end_marker=marker))
                if RUNNER["checkpoint_marker"](self.work, marker):
                    (self.work / marker).unlink()
                shutil.copytree(self.work, self.dir / snapshot, symlinks=True)
                details["snapshots"][snapshot] = {"path": snapshot, "digest": tree_digest(self.work)}
        if finish:
            # The finishing task: a closer with the investigator's budget, no answer tool, an end marker.
            closing = f"Objective\n{objective}\n\n{finish_prompt(a['arm'], finish == 'reviewed')}"
            phases["closer"], _ = session(self, "closer", self.spec("closer", closing, False, end_marker=FINISH_MARKER))
            if RUNNER["checkpoint_marker"](self.work, FINISH_MARKER):
                (self.work / FINISH_MARKER).unlink()
            answer = None
        else:
            resume = self.condition_text(f"Objective\n{objective}\n\n{RESUME}")
            phases["successor"], answer = session(self, "successor", self.spec("successor", resume, True))
            write_new(self.dir / "answer.json", answer)
        details["snapshots"]["handoff"] = {"path": "handoff", "digest": boundary["work_digest"],
                                           "journal_events": len(COST["journal_events"](self.dir / "handoff")),
                                           "notes_files": notes_files(self.dir / "handoff")}
        if boundary["review_status"] == "signaled":
            details["snapshots"]["review"] = {"path": "review", "digest": boundary["review_digest"]}
        return dict(details, phases=phases, boundary=boundary, answer=None if finish else "answer.json")

    run_lookup = run_family

    def run_finish(self):
        return self.run_family(finish="reviewed")

    def run_finish_solo(self):
        return self.run_family(finish="solo")

    def workspace_shown(self):
        """The investigator's workspace as the participant sees it (/work/...), or a note that there is none."""
        found = FINISH_GRADER["workspaces"](self.work)
        if not found:
            return "that the investigator was to create under /work (none was found)"
        relative_path = found[0].relative_to(self.work).as_posix()
        return "/work" if relative_path == "." else f"/work/{relative_path}"

    def run_task_5_7(self):
        a = self.assignment
        task = TT["staged"](self.trial.case_set.task(a["task"]), a["stage"])
        visible = "/work" if self.mode == "bwrap" else None
        setup = TT["setup"](task, str(self.trial.binary), self.work, self.evaluator, a["arm"], a["condition"], visible)
        details = self.prepare(a["arm"], self.evaluator / "plan.json" if a["arm"] == "inv" else None)
        details["setup"] = {"evaluator_record": "evaluator/setup.json", "head": setup.get("head")}
        role = task["phase"]["role"]
        prompt = task["phase"]["prompt"][a["arm"]] + "\n\n" + ANSWER_FORMAT
        extra = {}
        faults = setup.get("faults") if a["arm"] == "notes" else None
        if faults:
            notes = self.work / faults["file"]
            state = self.evaluator / "notes-state.json"
            extra["before_call"] = lambda: notes.read_text(encoding="utf-8") if notes.is_file() else ""
            extra["after_call"] = lambda before: TT["notes_fault"](setup, self.work, state, before)
        phase, answer = session(self, "participant", self.spec(role, prompt, True, **extra))
        write_new(self.dir / "answer.json", answer)
        return dict(details, phases={"participant": phase}, answer="answer.json")

    def run_task_8_10(self):
        a = self.assignment
        TT810["setup"](str(resolve_input(a["task"])), self.dir, str(self.trial.binary), a["arm"])
        self.work.chmod(0o700)
        details = self.prepare(a["arm"])
        details["setup"] = {"evaluator_record": "evaluator/baseline.json", "prompt": "prompt.txt"}
        number = a["task_type"].removeprefix("task-")
        role = read_json(TASK_SPEC_8_10)["tasks"][number]["participant"]
        prompt = (self.dir / "prompt.txt").read_text(encoding="utf-8").strip()
        answer_expected = role == "successor"
        spec = self.spec(role, prompt, answer_expected, end_marker=None if answer_expected else "done.ready")
        phase, answer = session(self, "participant", spec)
        if RUNNER["checkpoint_marker"](self.work, "done.ready"):
            (self.work / "done.ready").unlink()
        if answer_expected:
            write_new(self.dir / "answer.json", answer)
        return dict(details, phases={"participant": phase}, answer="answer.json" if answer_expected else None)


def notes_files(root):
    root = Path(root)
    return sorted(path.relative_to(root).as_posix() for path in root.rglob("*.md")
                  if path.is_file() and "state" not in path.relative_to(root).parts)


def status_of(phases):
    statuses = [phase["status"] for phase in phases.values()]
    if all(status == "completed" for status in statuses):
        return "completed"
    return next(status for status in statuses if status != "completed")


def total_cost(costs):
    total = {}
    for key in SUMMED:
        values = [cost.get(key) for cost in costs]
        total[key] = None if any(value is None for value in values) else sum(values)
    depth = {}
    for cost in costs:
        for group, entry in (cost.get("read_depth") or {}).items():
            slot = depth.setdefault(group, {"calls": 0, "bytes": 0})
            slot["calls"] += entry["calls"]
            slot["bytes"] += entry["bytes"]
    total["read_depth"] = depth
    return total


# --- Trial: plan, run, grade, freeze -------------------------------------------------------------


def harness_inputs(case_set):
    """Every repository file the harness reads, pinned by digest at plan time."""
    paths = [Path(__file__), ROOT / "scripts/run-a-gate.py", ROOT / "scripts/grade-a-gate.py",
             ROOT / "scripts/a-gate-cost.py", ROOT / "scripts/check-fixture-families.py",
             ROOT / "scripts/trial-tasks.py", ROOT / "scripts/trial-tasks-8-10.py", REGISTRY, case_set.manifest_path,
             TASK_SPEC_8_10, PREREGISTRATION]
    paths += case_set.task_inputs()
    if case_set.family_set is not None:
        paths.append(SEAL_TOOL)
    if case_set.diagnostics is not None:
        paths.append(case_set.diagnostic_manifest_path)
    return {relative(path): sha_file(path) for path in sorted({Path(path).resolve() for path in paths})}


def make_plan(args):
    output = Path(args.output).resolve()
    refuse_development_environment(args.split)
    budget_name, budget_set = budget_set_of(args.split, getattr(args, "budget_set", None))
    trace_enabled = getattr(args, "report_traceability", False)
    reader_model = getattr(args, "reader_model", None)
    if reader_model and not trace_enabled:
        raise HarnessError("--reader-model requires --report-traceability")
    if trace_enabled:
        if (args.split != "development" or getattr(args, "dev_set", None) != SPENT_DIAGNOSTICS
                or getattr(args, "include_reserve", False) or args.opened):
            raise HarnessError("report traceability uses the spent development set with its reserve excluded")
        if args.backend not in ("command", "stub") or budget_name != DEVELOPMENT_BUDGET_SET:
            raise HarnessError("report traceability needs ceilings-2026-11-30 and the hosted command backend "
                               "(or the offline stub for plumbing)")
        if args.backend == "command" and set(args.model) != set(TRACE["PILOT_MODELS"]):
            raise HarnessError("hosted report traceability needs haiku and gpt-6-luna")
        reader_model = reader_model or ("haiku" if "haiku" in args.model else args.model[0])
        if reader_model not in args.model:
            raise HarnessError("the traceability reader model must be among the planned models")
    if args.split == "sealed":
        if output.is_relative_to(ROOT):
            raise HarnessError("a sealed trial directory must be outside the repository")
        if args.backend == "stub":
            raise HarnessError("the stub backend is for development dry runs only")
    exploratory = getattr(args, "exploratory", None)
    check_model_count(args.split, args.model, exploratory)
    family_set = getattr(args, "family_set", None)
    diagnostics = SPENT_DIAGNOSTICS if getattr(args, "spent_diagnostics", False) else None
    if (family_set is not None or diagnostics) and args.split != "sealed":
        raise HarnessError("--family-set and --spent-diagnostics apply to the sealed split only")
    if diagnostics and family_set is None:
        raise HarnessError("--spent-diagnostics applies to a later sealed set (--family-set s2, ...) only: "
                           "the first set plans its own lookups and trial tasks")
    if family_set is not None:
        check_family_set_name(family_set)
        if args.trial_tasks:
            raise HarnessError(refused_later_set_tasks(family_set))
        if diagnostics and args.families_only:
            raise HarnessError("give --families-only or --spent-diagnostics, not both")
        if not diagnostics and not args.families_only:
            raise HarnessError(f"set {family_set} holds families only: give --families-only, or --spent-diagnostics "
                               f"to add the spent first-set copies (development set {SPENT_DIAGNOSTICS}) as "
                               "labelled, non-primary diagnostics")
    elif args.split == "sealed":
        if args.trial_tasks is None and not args.families_only:
            raise HarnessError("give --trial-tasks with the sealed task 5-10 instances, or --families-only")
    if len(set(args.model)) != len(args.model):
        raise HarnessError("use distinct model names")
    if args.trial_tasks and args.families_only:
        raise HarnessError("give --trial-tasks or --families-only, not both")
    trial_tasks, roots, index_sha256 = load_trial_tasks(args.trial_tasks) if args.trial_tasks else (
        {} if args.families_only else None, None, None)
    dev_set = getattr(args, "dev_set", None) or "dry-run"
    case_set = CaseSet(args.split, args.opened, trial_tasks, roots, dev_set, getattr(args, "include_reserve", False),
                       family_set, diagnostics)
    if args.split == "sealed" and case_set.trial_tasks and diagnostics is None:
        check_sealed_trial_tasks(case_set, index_sha256)
    mode = args.sandbox
    if mode == "auto":
        mode = "bwrap" if bwrap_works() else "none"
    if mode == "bwrap" and not bwrap_works():
        raise HarnessError("bubblewrap is not usable on this host")
    trace = args.trace
    if trace == "auto":
        trace = "strace" if mode == "bwrap" and strace_works() else "none"
    if args.split == "sealed" and (mode != "bwrap" or trace != "strace"):
        raise HarnessError("the sealed trial needs the bubblewrap sandbox and the syscall trace")
    if trace == "strace" and mode != "bwrap":
        raise HarnessError("the trace meters the bubblewrap sandbox only")
    subset = development_subset(args, case_set)
    finish = tuple(task for task, flag in (("finish", "finish"), ("finish-solo", "finish_solo"))
                   if getattr(args, flag, False))
    if finish and args.split != "development":
        raise HarnessError("--finish and --finish-solo plan the finishing tasks on the development split only")
    unit_list = units(case_set, args.secondary, finish)
    if subset is not None:
        unit_list = apply_subset(unit_list, subset)
    assignments = schedule(unit_list, args.model, args.seed)
    trace_policy = None
    extra_inputs = {}
    if trace_enabled:
        if mode != "bwrap":
            raise HarnessError("report traceability requires bubblewrap for report and reader isolation")
        if any(a["task_type"] != "family" or not a["primary"] for a in assignments):
            raise HarnessError("report traceability requires primary family assignments only "
                               "(use --families-only --subset-task-type family)")
        if any(count != len(ARMS) for count in Counter(a["block"] for a in assignments).values()):
            raise HarnessError("report traceability requires paired arms in each block")
        try:
            trace_policy = TRACE["plan_policy"](assignments, case_set, args.seed, reader_model, budget_set["budgets"],
                                                DOCUMENTS)
        except (OSError, KeyError, TypeError, ValueError) as error:
            raise HarnessError(f"cannot freeze reader rubrics: {error}") from error
        extra_inputs = {relative(path): sha_file(path) for path in TRACE["inputs"]()}
        for entry in trace_policy["keys"].values():
            extra_inputs[entry["reader_key_path"]] = entry["reader_key_sha256"]
    output.mkdir(mode=0o700)
    frozen = output / "frozen"
    frozen.mkdir()
    binary = frozen / "investigation"
    binary_sha256 = freeze_copy(Path(args.bin).resolve(strict=True), binary, 0o555)
    backend_config = {"kind": args.backend}
    if args.backend == "command":
        if not args.backend_command:
            raise HarnessError("the command backend needs --backend-command")
        backend_config["argv"] = shlex.split(args.backend_command)
        files = adapter_files(backend_config["argv"])
        pins = getattr(args, "adapter_sha256", None) or []
        missing = set(pins) - set(files.values())
        if missing:
            raise HarnessError(f"no adapter file has the pinned digest {sorted(missing)[0]}; "
                               "the adapter differs from the one the operator reviewed")
        if args.split == "sealed":
            if not pins:
                raise HarnessError("the sealed trial needs --adapter-sha256 with the reviewed adapter's digest")
            inside = [path for path in files if Path(path).is_relative_to(ROOT)]
            if inside:
                raise HarnessError("the adapter must live outside the repository")
        if trace_enabled:
            trace_description = make_backend(backend_config).describe(args.model)
            if not str(trace_description.get("version", "")).startswith("adapter 4e "):
                raise HarnessError("hosted report traceability requires adapter 4e")
        conformance = adapter_conformance(backend_config["argv"], args.model)
        if conformance["failed"]:
            raise HarnessError("the adapter fails the conformance checks: "
                               + json.dumps(conformance["failed"])[:2000])
        backend_config["conformance"] = {"checks": conformance["checks"], "failed": []}
    backend = make_backend(backend_config)
    description = backend.describe(args.model)
    if args.backend == "command":
        backend_config["adapter_sha256"] = description["adapter"]["sha256"]
        backend_config["adapter_files"] = description["adapter"]["files"]
        backend_config["adapter_pins"] = sorted(getattr(args, "adapter_sha256", None) or [])
    backend_config["description"] = description
    secondary = {}
    for name in args.secondary:
        if name not in SECONDARY:
            raise HarnessError(f"unknown secondary condition {name}")
        page = subprocess.run([str(binary), "docs", "agents"], capture_output=True, text=True, check=True,
                              env={"PATH": "/usr/bin", "LC_ALL": "C.UTF-8"}).stdout
        secondary[name] = {"description": SECONDARY[name], "page": page, "page_sha256": sha_bytes(page.encode())}
    counts = Counter((item["task_type"], item["arm"]) for item in assignments)
    family_assignments = sum(item["task_type"] == "family" and item["primary"] for item in assignments)
    if args.split == "sealed":
        expected = case_set.manifest["preregistration"]["paired_arm_assignments"]
        if len(args.model) == 2 and exploratory is None and family_assignments != expected:
            raise HarnessError(f"{family_assignments} primary assignments, the preregistration has {expected}")
    plan = {
        "schema_version": PLAN_SCHEMA, "created_at": now(), "split": args.split, "seed": args.seed,
        "purpose": ("sealed release trial" if args.split == "sealed"
                    else "dry run: plumbing only, supports no claim" if dev_set == "dry-run"
                    else f"development set {dev_set}: spent families for iteration, never gate evidence"
                    + ("; includes the reserve" if case_set.include_reserve else "; reserve excluded")),
        "preregistration": {"path": relative(PREREGISTRATION), "sha256": sha_file(PREREGISTRATION)},
        "repository_head": git_head(),
        "binary": {"path": "frozen/investigation", "sha256": binary_sha256, "commit": args.binary_commit,
                   "source": str(Path(args.bin).resolve())},
        "inputs": {**harness_inputs(case_set), **extra_inputs},
        "case_set": {"manifest": relative(case_set.manifest_path), "registry": relative(REGISTRY),
                     "opened": str(Path(args.opened).resolve()) if args.opened else None,
                     "keys": {family: entry["key_sha256"] for family, entry in sorted(case_set.entries.items())},
                     "trial_tasks": case_set.trial_tasks, "trial_task_roots": case_set.task_roots,
                     "trial_task_index_sha256": index_sha256,
                     "dev_set": case_set.dev_set, "include_reserve": case_set.include_reserve,
                     "reserve": case_set.reserve},
        "backend": backend_config, "models": args.model,
        "inference": INFERENCE, "budget_set": budget_name, "budgets": budget_set["budgets"],
        "per_reply_output_cap": budget_set["per_reply_output_cap"], "budget_input_meter": BUDGET_INPUT_METER,
        "role_budgets": ROLE_BUDGET, "shell_seconds": SHELL_SECONDS,
        "shell_output_bytes": SHELL_BYTES,
        "prompts": {"system": SYSTEM, "investigate": INVESTIGATE, "resume": RESUME, "answer_format": ANSWER_FORMAT,
                    **({"investigate_finish": {arm: f"{INVESTIGATE}\n{commit_prompt(arm)}" for arm in ARMS},
                        "review_guidance": REVIEW_GUIDANCE_VERSION,
                        "review": {arm: review_prompt(arm) for arm in ARMS},
                        "revise": {arm: revise_prompt(arm) for arm in ARMS},
                        "rereview": {arm: rereview_prompt(arm) for arm in ARMS},
                        "finish": {arm: finish_prompt(arm, True) for arm in ARMS}} if "finish" in finish else {}),
                    **({"finish_solo": {arm: finish_prompt(arm) for arm in ARMS}} if "finish-solo" in finish else {})},
        **({"phase_identity": copy.deepcopy(PHASE_IDENTITY)} if finish else {}),
        "sandbox": {"mode": mode, "trace": trace,
                    "tools": {"bubblewrap": version(["bwrap", "--version"]), "strace": version(["strace", "--version"]),
                              "bash": version(["bash", "--version"]), "python": platform.python_version()},
                    "limits": [FSIZE, NOFILE],
                    "isolation": "enforced" if mode == "bwrap" else "not enforced (development dry run without bubblewrap)"},
        "host": {"kernel": platform.release(), "machine": platform.machine(), "system": platform.system()},
        "session_policy": "Every phase is a new session ID and a new conversation seeded only with the system "
                          "prompt and its task prompt; each assignment gets a new work directory; no transcript, "
                          "other assignment, evaluator file or key is visible to a participant.",
        "arms": {"notes": "Markdown notes with ordinary shell and file tools",
                 "inv": "the same plus the frozen binary at /tools/investigation"},
        "secondary": secondary,
        "counts": {"assignments": len(assignments), "primary_family_assignments": family_assignments,
                   "by_task_and_arm": {f"{task}/{arm}": count for (task, arm), count in sorted(counts.items())}},
        "assignments": assignments,
    }
    if trace_policy is not None:
        plan["traceability"] = trace_policy
        plan["purpose"] += "; development report traceability"
    if family_set is not None:
        # Only a later-set plan records these, so a first-set or development plan is unchanged.
        plan["case_set"].update(family_set=family_set, diagnostics=diagnostics)
        plan["purpose"] = f"sealed release trial on set {family_set}" + (
            f"; {DIAGNOSTIC_LABEL}: its lookups and task 5-10 units" if diagnostics else "; families only")
    if subset is not None:
        plan["subset"] = subset
        plan["purpose"] += "; a subset (see subset)"
    if exploratory is not None:
        plan["purpose"] = f"{EXPLORATORY_LABEL}; {plan['purpose']}"
        plan["exploratory"] = True
        plan["exploratory_reason"] = str(exploratory).strip()
        plan["gate_evidence"] = False
    write_new(output / "plan.json", plan)
    (output / "plan.sha256").write_text(sha_file(output / "plan.json") + "\n", encoding="utf-8")
    (output / "runs").mkdir()
    return output


class Trial:
    def __init__(self, directory, opened=None, backend_command=None, backend=True):
        self.dir = Path(directory).resolve()
        if (self.dir / "frozen.json").exists():
            raise HarnessError("this trial is frozen; its records cannot change")
        self.plan_sha256 = sha_file(self.dir / "plan.json")
        if self.plan_sha256 != (self.dir / "plan.sha256").read_text().strip():
            raise HarnessError("plan.json changed after it was frozen")
        self.plan = read_json(self.dir / "plan.json")
        opened = opened or self.plan["case_set"]["opened"]
        tasks = self.plan["case_set"]["trial_tasks"]
        self.case_set = CaseSet(self.plan["split"], opened, tasks, self.plan["case_set"].get("trial_task_roots"),
                                self.plan["case_set"].get("dev_set") or "dry-run",
                                self.plan["case_set"].get("include_reserve", False),
                                self.plan["case_set"].get("family_set"), self.plan["case_set"].get("diagnostics"))
        for path, digest in self.plan["inputs"].items():
            if sha_file(resolve_input(path)) != digest:
                raise HarnessError(f"harness input changed since the plan was frozen: {path}")
        self.binary = self.dir / self.plan["binary"]["path"]
        self.verify_binary()
        self.backend = make_backend(self.plan["backend"], backend_command) if backend else None
        self.key_digests = self.case_set.key_digests()
        self.forbidden = self.case_set.forbidden_paths()
        if trace := self.plan.get("traceability"):
            for family, entry in trace["keys"].items():
                self.key_digests.add(entry["reader_key_sha256"])
                self.forbidden.append(str(resolve_input(entry["reader_key_path"])))
                for variant in entry["variants"]:
                    trace_documents(self, {"family": family, "variant": variant})

    def verify_binary(self):
        digest = sha_file_stable(self.binary)
        if digest != self.plan["binary"]["sha256"]:
            raise HarnessError("the frozen binary changed")
        return digest

    def deviation(self, kind, **fields):
        with (self.dir / "deviations.jsonl").open("a", encoding="utf-8") as log:
            log.write(json.dumps({"at": now(), "kind": kind, **fields}, sort_keys=True) + "\n")


def run_trial(directory, only=(), parallel=1, opened=None, backend_command=None, quiet=False, before_each=None):
    """Run the pending assignments. `before_each` (an argv) runs before each one, with
    RELEASE_TRIAL_NEXT naming it; a non-zero exit stops the run there, before the assignment starts,
    so nothing is recorded as attempted, and a later `run` resumes from it."""
    refuse_development_environment(read_json(Path(directory) / "plan.json").get("split"))
    trial = Trial(directory, opened, backend_command)
    if parallel != 1 and trial.plan["split"] != "development":
        raise HarnessError("sealed assignments run serially")
    if parallel != 1 and before_each:
        raise HarnessError("--before-each runs assignments serially; drop --parallel")
    pending = []
    for assignment in trial.plan["assignments"]:
        if only and assignment["id"] not in only:
            continue
        run_dir = trial.dir / "runs" / assignment["id"]
        run_json = run_dir / "run.json"
        if run_json.is_file():
            if trial.plan.get("traceability") and "traceability" not in read_json(run_json):
                pending.append(assignment)
            continue
        if run_dir.exists():
            aborted = trial.dir / "aborted"
            aborted.mkdir(exist_ok=True)
            target = aborted / f"{assignment['id']}-{len(list(aborted.glob(assignment['id'] + '-*'))) + 1}"
            run_dir.rename(target)
            trial.deviation("aborted_run_moved", assignment=assignment["id"], moved_to=relative(target))
        pending.append(assignment)

    def gate(index, assignment):
        try:
            done = subprocess.run(before_each, env=dict(os.environ, RELEASE_TRIAL_NEXT=assignment["id"]),
                                  timeout=600, check=False)
            code = done.returncode
        except (OSError, subprocess.TimeoutExpired) as error:
            code = f"{type(error).__name__}: {error}"
        if code == 0:
            return
        waiting = [item["id"] for item in pending[index:]]
        trial.deviation("run_stopped_before_assignment", assignment=assignment["id"], before_each=before_each,
                        exit=code, not_started=waiting)
        raise StoppedBeforeAssignment(
            f"--before-each exited {code} before {assignment['id']}; the run stopped between assignments, and "
            f"{len(waiting)} assignment(s) from {assignment['id']} on were not started or recorded as attempted. "
            "Fix the cause (for a login, refresh it), then run the same command again to resume.")

    def one(assignment, index=None):
        attempts = earlier_attempts(trial, assignment)
        trace_enabled = bool(trial.plan.get("traceability"))
        run_json = trial.dir / "runs" / assignment["id"] / "run.json"
        while True:
            if trace_enabled and run_json.is_file():
                record = read_json(run_json)
            else:
                record = Run(trial, assignment, attempts).execute()
                if not quiet:
                    print(json.dumps({"id": assignment["id"], "task": assignment["task_type"],
                                      "status": record["status"],
                                      **({"rerun": len(attempts)} if attempts else {})}), flush=True)
            if record["status"] not in INFRASTRUCTURE_STATUSES or len(attempts) >= INFRASTRUCTURE_RERUNS:
                break
            # An infrastructure failure (the backend returned no reply) is rerun once, in a fresh run
            # directory; the failed attempt is kept under reruns/ and reported (bn-1us6).
            attempts.append(keep_failed_attempt(trial, assignment, record))
            if before_each and index is not None:
                gate(index, assignment)
        if trace_enabled:
            before_retry = (lambda: gate(index, assignment)) if before_each and index is not None else None
            record = capture_trace_report(trial, assignment, record, run_json, before_retry)
            if not quiet:
                print(json.dumps({"id": assignment["id"], "trace_report": record["traceability"]["report"]["status"]}),
                      flush=True)
        return record

    if parallel == 1:
        results = []
        for index, assignment in enumerate(pending):
            if before_each:
                gate(index, assignment)
            results.append(one(assignment, index))
    else:
        # Development dry runs only: start the slowest task types first so no long run is left for the end.
        slow = {"task-8": 0, "task-5": 1, "task-7": 1}
        pending.sort(key=lambda item: (slow.get(item["task_type"], 2), item["sequence"]))
        with ThreadPoolExecutor(max_workers=parallel) as pool:
            results = list(pool.map(one, pending))
    trial.verify_binary()
    return results


# An assignment whose run ends `crashed` (a backend error: the adapter exited non-zero or returned no
# usable reply, such as a Codex 403 or a host crash) failed on infrastructure, not on the model. It is
# rerun once; the first attempt is kept under reruns/<id>-<n>/ with a deviation. A rerun that fails
# the same way keeps its status and is reported as an infrastructure failure.
INFRASTRUCTURE_STATUSES = ("crashed",)
INFRASTRUCTURE_RERUNS = 1
# bn-2r5q: why a phase crashed. `host_stall`: the adapter stopped a host call that stalled, tried
# again until its stall retries ran out, and failed fast with an error naming host_stall (adapter 4e).
# Before, adapter 4 slept to the phase deadline, so a host stall ended `timed_out` after the whole time
# budget, scored 0 and was not rerun. Any other backend failure is `backend_error`.
CRASH_REASONS = ("host_stall", "backend_error")
# bn-7mpc: a host call can also hang past the adapter's own stall check (the bn-1j6s pilot's r0002: two
# turns, then no reply for 550 s until the 600 s deadline). A call that ran out the phase deadline after
# waiting at least this long, or half the phase's time when that is shorter, is a host stall: the phase
# ends crashed with crash_reason host_stall and the run is rerun once. A shorter wait is the model's own
# last turn running past its time, and stays timed_out.
HOST_STALL_SECONDS = 120


def host_stalled(waited, phase_seconds):
    return waited >= min(HOST_STALL_SECONDS, phase_seconds / 2)


def crash_reason(message):
    return "host_stall" if "host_stall" in str(message) else "backend_error"


def counted_runs(directory):
    """The attempt each assignment counts, by run directory (bn-2rki): runs/<id>/ holds the last
    attempt, which is the one graded. An infrastructure rerun moves the failed attempt out to
    reruns/<id>-<n>/ before the next attempt starts in a fresh runs/<id>/, so reruns/ holds only
    earlier attempts, kept for the report and never graded; a counted rerun's run.json names them under
    `rerun.earlier`. An assignment with a kept attempt but no runs/<id>/run.json (the rerun did not
    finish) counts nothing and is not_run. `grade` and `grade-finish-report.py rescore` both use this."""
    return {path.parent.name: path.parent for path in sorted((Path(directory) / "runs").glob("*/run.json"))}


def counted_attempt(record):
    """Which attempt a counted run.json is (1 unless it is a rerun) and the earlier attempts it replaced."""
    rerun = record.get("rerun") or {}
    return {"attempt": rerun.get("attempt", 1), "status": record.get("status"),
            "earlier": [{"path": item.get("path"), "status": item.get("status"),
                         "crash_reasons": item.get("crash_reasons")} for item in rerun.get("earlier", [])]}


def earlier_attempts(trial, assignment):
    """The failed attempts already kept for an assignment (a resumed run continues the count)."""
    reruns = trial.dir / "reruns"
    found = sorted(reruns.glob(f"{assignment['id']}-*"), key=lambda path: int(path.name.rsplit("-", 1)[1])) \
        if reruns.is_dir() else []
    attempts = []
    for path in found:
        record = read_json(path / "run.json") if (path / "run.json").is_file() else {}
        attempts.append(attempt_summary(trial, path, record))
    return attempts


def backend_errors(run_dir, record):
    errors = []
    for phase in (record.get("phases") or {}).values():
        transcript = run_dir / phase.get("transcript", "")
        if transcript.is_file():
            for line in transcript.read_text(encoding="utf-8").splitlines():
                event = json.loads(line)
                if event.get("event") == "backend_error":
                    errors.append(str(event.get("message"))[:600])
    return errors


def attempt_summary(trial, path, record):
    errors = backend_errors(path, record)
    return {"path": relative_to_trial(trial, path), "status": record.get("status"),
            "session_ids": [phase.get("session_id") for phase in (record.get("phases") or {}).values()],
            "backend_errors": errors, "crash_reasons": sorted({crash_reason(error) for error in errors})}


def relative_to_trial(trial, path):
    return Path(path).resolve().relative_to(trial.dir).as_posix()


def keep_failed_attempt(trial, assignment, record):
    reruns = trial.dir / "reruns"
    reruns.mkdir(exist_ok=True)
    target = reruns / f"{assignment['id']}-{len(list(reruns.glob(assignment['id'] + '-*'))) + 1}"
    (trial.dir / "runs" / assignment["id"]).rename(target)
    summary = attempt_summary(trial, target, record)
    trial.deviation("infrastructure_rerun", assignment=assignment["id"], moved_to=summary["path"],
                    status=record["status"], backend_errors=summary["backend_errors"],
                    crash_reasons=summary["crash_reasons"])
    return summary



def trace_documents(trial, assignment):
    try:
        return TRACE["verified_documents"](trial.plan["traceability"], trial.case_set, assignment, DOCUMENTS)
    except (OSError, ValueError) as error:
        raise HarnessError(str(error)) from error


def trace_phase_record(phase, directory, run_dir, budget):
    phase["transcript"] = (directory / phase["transcript"]).relative_to(run_dir).as_posix()
    phase["cap_hits"] = TRACE["cap_hits"](phase, budget)
    return phase


def capture_trace_report(trial, assignment, record, run_json, before_retry=None):
    """Keep the original task and costs separate, including when a report phase is interrupted."""
    if record["plan_sha256"] != trial.plan_sha256:
        raise HarnessError(f"{run_json} belongs to another plan")
    if "traceability" in record:
        return record
    policy = trial.plan["traceability"]
    outcome = TRACE["skeleton"](policy, assignment, trial.plan_sha256)
    run_dir = run_json.parent
    root = run_dir / "traceability"
    record["traceability"] = outcome
    if record["status"] in (*INFRASTRUCTURE_STATUSES, "harness_error", "harness_refused"):
        outcome["report"]["reason"] = record["status"]
        outcome["reader"] = TRACE["unavailable_reader"]("unavailable")
        TRACE["update_record"](run_json, record)
        return record
    answer_path = run_dir / record["answer"]
    outcome["answer_sha256"] = sha_file(answer_path)
    documents = trace_documents(trial, assignment)
    budget = policy["report_budget"]
    family, variant = assignment["family"], assignment["variant"]
    prompt = TRACE["report_prompt"](policy, trial.case_set.objective(family, variant), read_json(answer_path))

    def report_attempt(directory):
        run = Run(trial, assignment, directory=directory)
        shutil.copytree(run_dir / "work", run.work, symlinks=True)
        run.evaluator.mkdir(mode=0o700)
        for name in ("report.md", "report.ready"):
            staged = run.work / name
            if staged.is_symlink() or staged.exists():
                staged.rename(directory / f"preexisting-{name}")
        run.install_tool(assignment["arm"])
        try:
            isolation = run.isolation()
            phase, _ = session(run, "report", {"role": "report", "prompt": prompt, "answer": False,
                                              "end_marker": "report.ready", "budget": budget})
        finally:
            if run.bridge is not None:
                run.bridge.close()
        return {**trace_phase_record(phase, directory, run_dir, budget), "isolation": isolation,
                "work": run.work.relative_to(run_dir).as_posix(),
                "bridge_errors": run.bridge.server.errors if run.bridge is not None else []}

    attempts = TRACE["phase_attempts"](root, "report", INFRASTRUCTURE_RERUNS + 1, report_attempt, before_retry)
    final = attempts[-1]
    outcome["report_phase"] = {**final, "attempts": attempts}
    if final["status"] in INFRASTRUCTURE_STATUSES:
        outcome["report"]["reason"] = "report phase infrastructure failure"
        outcome["reader"] = TRACE["unavailable_reader"]("unavailable")
        outcome["errors"].append("report infrastructure failure after retry")
    else:
        work = run_dir / final["work"]
        data, reason = TRACE["read_report"](work / "report.md")
        report, _ = TRACE["context"]()
        aliases = report["source_aliases"](work, documents) if data else {}
        outcome.update(report["grade_report"](data, documents, aliases, trial.case_set.key(family), variant))
        if reason:
            outcome["report"]["reason"] = reason
        if data is not None:
            original = root / "report.md"
            original.write_bytes(data)
            outcome["report"]["path"] = original.relative_to(run_dir).as_posix()
        if outcome["report"]["status"] == "ok":
            blinded, outcome["blinding"] = report["blind_report"](data, documents, aliases)
            if blinded is None:
                outcome["reader"] = TRACE["unavailable_reader"]("blind_failed")
            else:
                path = root / "blinded-report.md"
                path.write_bytes(blinded)
                outcome["blinding"]["path"] = path.relative_to(run_dir).as_posix()
        else:
            outcome["reader"] = TRACE["unavailable_reader"]("missing_report", 0)
    if sha_file(answer_path) != outcome["answer_sha256"]:
        raise HarnessError(f"the original answer changed during the report phase for {assignment['id']}")
    TRACE["update_record"](run_json, record)
    return record


def require_trace_reports(trial, records):
    unfinished = [a["id"] for a in trial.plan["assignments"]
                  if "traceability" not in records.get(a["id"], {})]
    if unfinished:
        raise HarnessError(f"finish run before proceeding ({len(unfinished)} report assignments pending)")


def read_trace_trial(directory, backend_command=None, before_each=None, quiet=False):
    """Run only readers, in the order and with the model selected before participants began."""
    trial = Trial(directory, backend_command=backend_command)
    if not (policy := trial.plan.get("traceability")):
        raise HarnessError("the plan does not include report traceability")
    order = policy["reader_order"]
    planned = {a["id"]: a for a in trial.plan["assignments"]}
    paths = {key: trial.dir / "runs" / key / "run.json" for key in order}
    records = {key: read_json(path) for key, path in paths.items() if path.is_file()}
    require_trace_reports(trial, records)
    _, reader = TRACE["context"]()
    pending = [key for key in order if records[key]["traceability"]["reader"] is None]

    def gate(key):
        if not before_each:
            return
        try:
            result = subprocess.run(before_each, env=dict(os.environ, RELEASE_TRIAL_NEXT=key), timeout=600,
                                    check=False).returncode
        except (OSError, subprocess.TimeoutExpired) as error:
            result = f"{type(error).__name__}: {error}"
        if result != 0:
            trial.deviation("reader_stopped_before_attempt", assignment=key, before_each=before_each, exit=result)
            raise StoppedBeforeAssignment(f"--before-each exited {result} before a reader attempt for {key}")

    for key in pending:
        assignment = planned[key]
        record = records[key]
        if record["plan_sha256"] != trial.plan_sha256:
            raise HarnessError(f"{paths[key]} belongs to another plan")
        gate(key)
        run_dir = paths[key].parent
        outcome = record["traceability"]
        answer_path = run_dir / record["answer"]
        if sha_file(answer_path) != outcome["answer_sha256"]:
            raise HarnessError(f"the original answer changed before the reader phase for {key}")
        blinded = (run_dir / outcome["blinding"]["path"]).read_bytes()
        if sha_bytes(blinded) != outcome["blinding"]["sha256"]:
            raise HarnessError(f"the blinded report changed for {key}")
        documents = trace_documents(trial, assignment)
        try:
            rubric, prompt = TRACE["verified_rubric"](policy, assignment, reader)
        except (OSError, KeyError, TypeError, ValueError) as error:
            raise HarnessError(f"cannot read frozen reader rubric for {key}: {error}") from error
        model = policy["reader_model"]
        budget = policy["reader_budget"]

        def reader_attempt(directory):
            run = Run(trial, {"model": model, "block_seed": policy["reader_inference_seeds"][key]},
                      directory=directory)
            run.trace = False
            with tempfile.TemporaryDirectory(prefix="release-trial-reader-") as work:
                run.work = Path(work)
                for name, data in {**documents, "report.md": blinded}.items():
                    (run.work / name).write_bytes(data)
                    (run.work / name).chmod(0o444)
                run.sandbox = Sandbox("bwrap", run.work, directory, None, read_only=True)
                isolation = run.sandbox.probe(trial.forbidden + [str(trial.dir), str(run_dir), "/tools/investigation"])
                probe = run.sandbox.run(
                    'test -r /work/report.md && ! command -v investigation && '
                    '! touch /work/.write-probe 2>/dev/null && readlink /proc/self/ns/net', 10)
                isolation["read_only_inputs"] = probe["exit"] == 0 and bool(re.fullmatch(
                    r"net:\[\d+\]\n?", probe["output"]))
                if not isolation["pass"] or not isolation["read_only_inputs"]:
                    raise HarnessError(f"reader isolation failed for {key}: {isolation}")
                phase, answer = session(run, "reader", {
                    "role": "reader", "prompt": prompt, "system": policy["reader_system"], "budget": budget,
                    "answer": True, "submit": TRACE["READER_SUBMIT"], "submitted": TRACE["submitted_object"],
                    "returned": TRACE["returned_object"],
                    "submit_instruction": "Call submit_reader_answers with the four question objects.",
                })
            return {**trace_phase_record(phase, directory, run_dir, budget), "answer": answer, "isolation": isolation}

        attempts = TRACE["phase_attempts"](run_dir / "traceability", "reader", INFRASTRUCTURE_RERUNS + 1,
                                          reader_attempt, lambda: gate(key))
        final = attempts[-1]
        grade = reader["grade_reader"](rubric, final["answer"])
        outcome["reader"] = {**grade, "status": final["status"], "model": model,
                             "identifier": trial.plan["backend"]["description"]["models"][model],
                             "effort": TRACE["effort"](final), "attempts": attempts,
                             "isolation": final["isolation"], "transcript": final["transcript"],
                             "session_id": final["session_id"], "prompt_sha256": final["prompt_sha256"]}
        if final["status"] in INFRASTRUCTURE_STATUSES:
            outcome["reader"]["score"] = None
            outcome["errors"].append("reader infrastructure failure after retry")
        TRACE["update_record"](paths[key], record)
        if not quiet:
            print(json.dumps({"id": key, "trace_reader": final["status"], "score": outcome["reader"]["score"]}),
                  flush=True)
    return [records[key]["traceability"]["reader"] for key in order]


# --- Grading -------------------------------------------------------------------------------------


def answer_key(trial, assignment):
    """(key ID, rubric, documents) for an assignment's answer, or None when the task has no answer."""
    task_type = assignment["task_type"]
    cases = trial.case_set
    if task_type in ("family", "lookup"):
        key = cases.key(assignment["family"])
        documents = {name: data for name in DOCUMENTS
                     if (data := cases.document(assignment["family"], assignment["variant"], name)) is not None}
        return f"{assignment['family']}/{assignment['variant']}", key["variants"][assignment["variant"]], documents
    if task_type in ("task-5", "task-6", "task-7"):
        task = TT["staged"](cases.task(assignment["task"]), assignment["stage"])
        key = read_json(TT["key_path"](task))
        spec = task["arms"].get("inv", {})
        directory = TT["source_dir"](task, spec)
        documents = {name: (directory / name).read_bytes() for name in DOCUMENTS if (directory / name).is_file()}
        # The task ID (stale-resume, lost-response-conflict, ...) is shared by every instance of
        # a task type, so the family keeps each instance's key apart (bn-2lm8).
        return (f"{assignment['family']}/{task['id']}/{assignment['variant']}",
                key["variants"][assignment["variant"]], documents)
    if task_type == "task-8":
        instance = read_json(resolve_input(assignment["task"]))
        documents = {}
        run_dir = trial.dir / "runs" / assignment["id"]
        for name in instance["key"].get("source_files", []):
            for candidate in (run_dir / "work" / name, run_dir / "work/casework" / name):
                if candidate.is_file():
                    documents[name] = candidate.read_bytes()
                    break
        return instance["id"], instance["key"]["answer_rubric"], documents
    return None


def normalized_answer(run_dir, answer, documents):
    if answer is None:
        return None, {}
    aliases = GRADER["mappings"](run_dir / "work", documents)
    citations = GRADER["select_citations"](answer["citation"], documents, aliases)
    return {field: GRADER["clean_field"](answer[field]) for field in ("answer", "limitation", "next")}, citations


def mechanics(trial, assignment, record, scratch, answer_row):
    """Tool and task mechanics, graded on a scratch copy so the run's own snapshot stays as left."""
    task_type = assignment["task_type"]
    run_dir = trial.dir / "runs" / assignment["id"]
    work = run_dir / "work"
    binary = str(trial.binary)
    if task_type in ("family", "lookup"):
        events = len(COST["journal_events"](work)) if work.is_dir() else 0
        result = {"task": task_type, "arm": assignment["arm"],
                  "review_checkpoint": (record.get("boundary") or {}).get("review_status"),
                  "interruption": (record.get("boundary") or {}).get("interruption"),
                  "journal_events": events, "notes_files": notes_files(work) if work.is_dir() else []}
        if task_type == "lookup":
            result["unnecessary_tool_use"] = assignment["arm"] == "inv" and events > 0
        return result
    copy_root = scratch / assignment["id"]
    if task_type in FINISH_TASKS:
        # The rule-based finishing grader (bn-3oq3, bn-2ode), on a scratch copy of the work directory.
        shutil.copytree(work, copy_root / "work", symlinks=True)
        cases = trial.case_set
        documents = {name: data for name in DOCUMENTS
                     if (data := cases.document(assignment["family"], assignment["variant"], name)) is not None}
        return FINISH_GRADER["grade_run"](run_dir, assignment["arm"], cases.key(assignment["family"]),
                                          assignment["variant"], documents, binary, work=copy_root / "work",
                                          task=task_type, deliverable=finish_deliverable(trial.plan, task_type),
                                          key_sha256=cases.entries[assignment["family"]]["key_sha256"])
    if task_type in ("task-5", "task-6", "task-7"):
        shutil.copytree(work, copy_root / "work", symlinks=True)
        task = TT["staged"](trial.case_set.task(assignment["task"]), assignment["stage"])
        setup = read_json(run_dir / "evaluator/setup.json")
        calls = TT["read_calls"](run_dir / "evaluator/calls.jsonl")
        result = TT["grade"](task, setup, copy_root / "work", calls, binary)
        result.update(stage=assignment["stage"], condition=assignment["condition"])
        return result
    shutil.copytree(work, copy_root / "work", symlinks=True)
    shutil.copytree(run_dir / "evaluator", copy_root / "evaluator", symlinks=True)
    calls = read_calls(run_dir / "calls.jsonl")
    try:
        return TT810["grade"](copy_root, binary, calls, answer_row if task_type == "task-8" else None)
    except TT810["Failed"] as error:
        return {"task": task_type, "passed": False, "error": str(error)}


def read_calls(path):
    path = Path(path)
    if not path.is_file():
        return []
    return [json.loads(line) for line in path.read_text(encoding="utf-8").splitlines() if line.strip()]


def grade_trial(directory, opened=None, seed=8103):
    trial = Trial(directory, opened, None, backend=False)
    grades = trial.dir / "grades"
    planned = {assignment["id"]: assignment for assignment in trial.plan["assignments"]}
    records = {}
    for run_dir in counted_runs(trial.dir).values():
        run_json = run_dir / "run.json"
        record = read_json(run_json)
        if record["plan_sha256"] != trial.plan_sha256:
            raise HarnessError(f"{run_json} belongs to another plan")
        records[record["assignment"]["id"]] = record
    if trial.plan.get("traceability"):
        require_trace_reports(trial, records)
        waiting = [key for key, record in records.items() if record["traceability"]["reader"] is None]
        if waiting:
            raise HarnessError(f"run read-trace before grading ({len(waiting)} readers pending)")
    grades.mkdir()
    sessions = Counter(phase["session_id"] for record in records.values() for phase in record["phases"].values())
    for record in records.values():
        if trace := record.get("traceability"):
            for phase in ("report_phase", "reader"):
                sessions.update(item["session_id"] for item in (trace.get(phase) or {}).get("attempts", []))
    reused = sorted(session_id for session_id, count in sessions.items() if count > 1)
    rows, mapping, keys = [], {}, {}
    scratch = Path(tempfile.mkdtemp(prefix="release-trial-grading-"))
    try:
        normalized = {}
        for assignment_id, assignment in planned.items():
            found = answer_key(trial, assignment)
            if found is None:
                continue
            key_id, rubric, documents = found
            keys[key_id] = rubric
            record = records.get(assignment_id)
            answer = None
            run_dir = trial.dir / "runs" / assignment_id
            if record is not None and record.get("answer") and (run_dir / "answer.json").is_file():
                answer = read_json(run_dir / "answer.json")
            fields, citations = normalized_answer(run_dir, answer, documents)
            normalized[assignment_id] = {"answer": fields, "citations": citations}
            response_id = str(uuid.uuid4())
            rows.append({"id": response_id, "key": key_id, "answer": fields, "citations": citations})
            mapping[response_id] = assignment_id
        random.Random(seed).shuffle(rows)
        write_new(grades / "blinded.json", rows)
        scored = [dict(GRADER["score"](row, keys[row["key"]]), key=row["key"]) for row in rows]
        write_new(grades / "answer-grades.json", scored)
        write_new(grades / "assignment-map.json", mapping)
        by_assignment = {mapping[item["id"]]: item for item in scored}
        (grades / "mechanics").mkdir()
        mechanics_results = {}
        for assignment_id, record in sorted(records.items()):
            assignment = planned[assignment_id]
            try:
                result = mechanics(trial, assignment, record, scratch, normalized.get(assignment_id))
            except Exception as error:  # noqa: BLE001 - a grading failure is recorded, not hidden
                result = {"task": assignment["task_type"], "grading_error": f"{type(error).__name__}: {error}"}
            mechanics_results[assignment_id] = result
            write_new(grades / "mechanics" / f"{assignment_id}.json", result)
    finally:
        shutil.rmtree(scratch, ignore_errors=True)
    graded = []
    for assignment_id, assignment in planned.items():
        record = records.get(assignment_id)
        answer_grade = by_assignment.get(assignment_id)
        mech = mechanics_results.get(assignment_id)
        graded.append({
            "assignment": assignment, "status": record["status"] if record else "not_run",
            "answer_grade": None if answer_grade is None else {
                key: answer_grade[key] for key in ("correct", "unwarranted", "accuracy", "missed_warranted",
                                                   "false_promotion_rate")},
            "mechanics_passed": None if mech is None else mech_pass(mech),
            "mechanics": f"mechanics/{assignment_id}.json" if mech is not None else None,
            "cost_total": record["cost"]["total"] if record else None,
            "rerun": bool(record and record.get("rerun")),
            "infrastructure_failure": bool(record and record.get("infrastructure_failure")),
            **({"traceability": record["traceability"]} if record and "traceability" in record else {}),
        })
    write_new(grades / "graded-runs.json", graded)
    label = {**exploratory_label(trial.plan), **family_set_label(trial.plan)}
    reconcile = {**label, **reconciliation(trial, planned, records, reused)}
    write_new(grades / "reconcile.json", reconcile)
    write_new(grades / "summary.json", {**label, **summary(graded, label)})
    frozen = freeze(trial.dir)
    return {**label, "graded": len(graded), "reconcile": reconcile, "frozen_digest": frozen["digest"]}


def mech_pass(result):
    for key in ("pass", "passed"):
        if key in result:
            return result[key]
    return None


def reconciliation(trial, planned, records, reused):
    statuses = Counter(record["status"] for record in records.values())
    missing = sorted(set(planned) - set(records))
    aborted = sorted(path.name for path in (trial.dir / "aborted").glob("*")) if (trial.dir / "aborted").is_dir() else []
    deviations = read_calls(trial.dir / "deviations.jsonl")
    reruns = sorted(path.name for path in (trial.dir / "reruns").glob("*")) if (trial.dir / "reruns").is_dir() else []
    return {"planned": len(planned), "attempted": len(records), "not_run": missing, "statuses": dict(statuses),
            "aborted_attempts": aborted, "infrastructure_reruns": reruns,
            "infrastructure_failures": sorted(key for key, record in records.items()
                                              if record.get("infrastructure_failure")),
            "deviations": deviations, "reused_session_ids": reused,
            "complete": not missing and not reused}


def summary(graded, label=None):
    groups = {}
    for row in graded:
        a = row["assignment"]
        key = (a["task_type"], a["arm"], a.get("stage"), a.get("condition"), a.get("diagnostic"))
        group = groups.setdefault(key, {"planned": 0, "completed": 0, "answers_graded": 0, "accuracy_sum": 0.0,
                                        "false_promotion_runs": 0, "mechanics_graded": 0, "mechanics_passed": 0,
                                        "wall_ms": [], "input_tokens": [], "output_tokens": [], "shell_calls": [],
                                        "cli_calls": [], "discovery_bytes": []})
        group["planned"] += 1
        group["completed"] += row["status"] == "completed"
        if row["answer_grade"] is not None:
            group["answers_graded"] += 1
            group["accuracy_sum"] += row["answer_grade"]["accuracy"]
            group["false_promotion_runs"] += any(row["answer_grade"]["unwarranted"].values())
        if row["mechanics_passed"] is not None:
            group["mechanics_graded"] += 1
            group["mechanics_passed"] += bool(row["mechanics_passed"])
        for field in ("wall_ms", "input_tokens", "output_tokens", "shell_calls", "cli_calls", "discovery_bytes"):
            value = (row["cost_total"] or {}).get(field)
            if value is not None:
                group[field].append(value)
    rows = []
    for (task_type, arm, stage, condition, diagnostic), group in sorted(
            groups.items(), key=lambda item: [str(v) for v in item[0]]):
        answers = group.pop("answers_graded")
        accuracy = group.pop("accuracy_sum")
        row = {"task_type": task_type, "arm": arm, "stage": stage, "condition": condition, **{
            key: value for key, value in group.items() if not isinstance(value, list)}}
        if diagnostic is not None:
            row["diagnostic"] = diagnostic
        row["answers_graded"] = answers
        row["mean_accuracy"] = round(accuracy / answers, 4) if answers else None
        row["mean_cost"] = {field: (round(sum(values) / len(values), 1) if values else None)
                            for field, values in group.items() if isinstance(values, list)}
        rows.append(row)
    note = ("Descriptive counts with denominators. The preregistered analysis (paired, "
            "family-clustered intervals) is W14.13 and reads graded-runs.json.")
    if label and label.get("diagnostics"):
        note = (f"Rows with a diagnostic field are {label['diagnostic_label']}. " + note)
    if label and label.get("family_set"):
        note = f"Sealed family set {label['family_set']}. " + note
    if label and label.get("exploratory"):
        note = f"{label['label']} ({label['exploratory_reason']}). " + note
    return {"note": note, "rows": rows}


# --- Freezing ------------------------------------------------------------------------------------


def manifest_of(directory):
    directory = Path(directory)
    files = {}
    for path in sorted(directory.rglob("*")):
        name = path.relative_to(directory).as_posix()
        if name == "frozen.json":
            continue
        if path.is_symlink():
            files[name] = "symlink:" + os.readlink(path)
        elif path.is_file():
            files[name] = sha_file(path)
    return files


def freeze(directory):
    """Hash every file of the trial, write frozen.json, and make the whole tree read-only. The
    harness refuses to run or grade a frozen trial; `verify` detects any later edit."""
    directory = Path(directory)
    files = manifest_of(directory)
    digest = sha_bytes(json.dumps(files, sort_keys=True).encode())
    frozen = {"schema_version": FROZEN_SCHEMA, "frozen_at": now(), "plan_sha256": sha_file(directory / "plan.json"),
              "files": len(files), "digest": digest, "manifest": files}
    write_new(directory / "frozen.json", frozen)
    for path in sorted(directory.rglob("*"), key=lambda item: len(item.parts), reverse=True):
        if path.is_symlink():
            continue
        mode = path.stat().st_mode
        path.chmod(stat.S_IMODE(mode) & ~0o222)
    directory.chmod(stat.S_IMODE(directory.stat().st_mode) & ~0o222)
    return frozen


def verify(directory):
    directory = Path(directory)
    frozen = read_json(directory / "frozen.json")
    files = manifest_of(directory)
    digest = sha_bytes(json.dumps(files, sort_keys=True).encode())
    expected = frozen["manifest"]
    changed = sorted(name for name in expected.keys() & files.keys() if expected[name] != files[name])
    try:
        plan = read_json(directory / "plan.json")
        label = {**exploratory_label(plan), **family_set_label(plan)}
    except (OSError, ValueError):
        label = {}
    return {**label, "ok": digest == frozen["digest"] and not changed and files.keys() == expected.keys(),
            "digest": digest, "frozen_digest": frozen["digest"], "changed": changed,
            "missing": sorted(expected.keys() - files.keys()), "added": sorted(files.keys() - expected.keys())}


# --- Dry run and self-test -----------------------------------------------------------------------


def dry_run(binary, output, models=("dry-run-a",), seed=1405, parallel=1, sandbox="auto", trace="auto", quiet=True,
            subset_family=(), subset_task_type=()):
    """A development dry run with the stub. The subset options (as in `plan`) let a self-test run
    fewer assignments on the same paths; with none, the full development set runs."""
    args = argparse.Namespace(split="development", bin=binary, binary_commit=git_head(), output=output,
                              model=list(models), seed=seed, backend="stub", backend_command=None, opened=None,
                              trial_tasks=None, families_only=False, secondary=[], sandbox=sandbox, trace=trace,
                              adapter_sha256=[], exploratory=None, subset_family=list(subset_family),
                              subset_task_type=list(subset_task_type))
    directory = make_plan(args)
    run_trial(directory, parallel=parallel, quiet=quiet)
    graded = grade_trial(directory)
    return directory, graded


def schema_check(value, schema, definitions=None, path="$"):
    """The subset of JSON Schema the run-record schema uses: type, required, properties, enum, $ref."""
    definitions = definitions or schema.get("$defs", {})
    if "$ref" in schema:
        return schema_check(value, definitions[schema["$ref"].split("/")[-1]], definitions, path)
    errors = []
    kinds = schema.get("type")
    if kinds:
        kinds = kinds if isinstance(kinds, list) else [kinds]
        names = {"object": dict, "array": list, "string": str, "integer": int, "number": (int, float),
                 "boolean": bool, "null": type(None)}
        if not any(isinstance(value, names[kind]) and not (kind in ("integer", "number") and isinstance(value, bool))
                   for kind in kinds):
            return [f"{path}: expected {kinds}, got {type(value).__name__}"]
    if "enum" in schema and value not in schema["enum"]:
        errors.append(f"{path}: {value!r} not in {schema['enum']}")
    if isinstance(value, dict):
        for name in schema.get("required", []):
            if name not in value:
                errors.append(f"{path}: missing {name}")
        for name, child in schema.get("properties", {}).items():
            if name in value:
                errors += schema_check(value[name], child, definitions, f"{path}.{name}")
        extra = schema.get("additionalProperties")
        if isinstance(extra, dict):
            for name, child in value.items():
                if name not in schema.get("properties", {}):
                    errors += schema_check(child, extra, definitions, f"{path}.{name}")
    return errors


def caching(chat):
    """A stub chat that reports the conversation the way a host with a prompt cache does: the part of
    each prompt that the previous turn already sent is reported as cached, only the rest as new. The
    plain stub reports every prompt whole as new input, as a host without a cache does. Under
    BUDGET_INPUT_METER both are charged alike."""
    previous = {}

    def chat_with_cache(self, model, messages, tools, options, session_id, timeout):
        reply = chat(self, model, messages, tools, options, session_id, timeout)
        size = reply["prompt_eval_count"]
        cached = min(previous.get(session_id, 0), size - 1)
        previous[session_id] = size
        return dict(reply, prompt_eval_count=size - cached, prompt_eval_cached_count=cached)
    return chat_with_cache


def meter_unit_self_test(check):
    """The conversation-delta meter on scripted replies (bn-1us6): the same conversation reported by a
    host that resends it whole (no cache) and by one that reports the resent part as cached is charged
    the same; a format retry that sums two requests is not charged twice; the charge never goes below 0."""
    sizes = [3_000, 4_200, 5_100, 9_000, 9_400]

    def charged(replies):
        counters, meter = Counter(), {}
        for reply in replies:
            meter_turn(counters, dict(reply, eval_count=10), meter)
        return counters
    whole = charged([{"prompt_eval_count": size} for size in sizes])
    split = charged([{"prompt_eval_count": size - (sizes[index - 1] if index else 0),
                      "prompt_eval_cached_count": sizes[index - 1] if index else 0} for index, size in enumerate(sizes)])
    check("meter_charges_the_conversation_delta", whole["budget_input_tokens"] == sizes[-1]
          and whole["uncached_input_tokens"] == sum(sizes), dict(whole))
    check("meter_host_neutral", whole["budget_input_tokens"] == split["budget_input_tokens"]
          and whole["uncached_input_tokens"] != split["uncached_input_tokens"]
          and whole["input_tokens"] == split["input_tokens"], {"whole": dict(whole), "split": dict(split)})
    retried = charged([{"prompt_eval_count": 3_000}, {"prompt_eval_count": 8_500, "host_usage": [{}, {}]},
                       {"prompt_eval_count": 4_400}])
    check("meter_format_retry_not_charged_twice", retried["budget_input_tokens"] == 4_400, dict(retried))
    shrunk = charged([{"prompt_eval_count": 5_000}, {"prompt_eval_count": 4_000}, {"prompt_eval_count": 4_500}])
    check("meter_never_negative", shrunk["budget_input_tokens"] == 5_000 + 500, dict(shrunk))
    reported = charged([{"prompt_eval_count": 1_000, "metered_requests": 2}])
    check("meter_reads_metered_requests", reported["budget_input_tokens"] == 500, dict(reported))


def budget_meter_self_test(binary, directory, sandbox, check):
    """A family run in the CLI arm, with a backend that reports the resent conversation as cached,
    completes and is charged the conversation delta; the cached part is recorded (bn-2amv, bn-1us6)."""
    meter_unit_self_test(check)
    args = argparse.Namespace(split="development", bin=binary, binary_commit=git_head(), output=str(directory),
                              model=["dry-run-a"], seed=1405, backend="stub", backend_command=None, opened=None,
                              trial_tasks=None, families_only=False, secondary=[], sandbox=sandbox, trace="none",
                              adapter_sha256=[])
    trial = Path(make_plan(args))
    plan = read_json(trial / "plan.json")
    check("plan_records_budget_input_meter", plan.get("budget_input_meter") == BUDGET_INPUT_METER, plan.get("budget_input_meter"))
    target = next(item for item in plan["assignments"] if item["task_type"] == "family" and item["arm"] == "inv")
    original = Stub.chat
    Stub.chat = caching(original)
    try:
        run_trial(trial, only={target["id"]}, quiet=True)
    finally:
        Stub.chat = original
    record = read_json(trial / "runs" / target["id"] / "run.json")
    phases = record["phases"]
    check("cached_input_not_budgeted", record["status"] == "completed"
          and all(phase["status"] == "completed" for phase in phases.values()),
          {name: phase["status"] for name, phase in phases.items()})
    check("cached_input_recorded", all(
        phase["cost"]["cached_input_tokens_reported"] > 0
        and phase["cost"]["input_tokens"] == phase["cost"]["uncached_input_tokens"] + phase["cost"]["cached_input_tokens_reported"]
        and 0 < phase["cost"]["budget_input_tokens"] <= phase["cost"]["uncached_input_tokens"] + phase["cost"]["model_turns"]
        and phase["cost"]["metering"]["budget_input"] == BUDGET_INPUT_METER for phase in phases.values()),
        {name: {key: phase["cost"][key] for key in ("input_tokens", "uncached_input_tokens", "budget_input_tokens",
                                                     "cached_input_tokens_reported", "model_turns")}
         for name, phase in phases.items()})
    return trial


def scripted(original, script):
    """A stub chat that plays `script(messages, tools, state)` first: a reply dict to send, an
    exception to raise, or None for the ordinary stub reply."""
    state = {"calls": 0}

    def chat(self, model, messages, tools, options, session_id, timeout):
        state["calls"] += 1
        found = script(messages, tools, state)
        if isinstance(found, Exception):
            raise found
        if found is not None:
            return {"message": found, "prompt_eval_count": len(json.dumps(messages)) // 4 + 1,
                    "eval_count": len(json.dumps(found)) // 4 + 1, "done_reason": "stop"}
        return original(self, model, messages, tools, options, session_id, timeout)
    return chat


def with_stub(script, function):
    original = Stub.chat
    Stub.chat = scripted(original, script)
    try:
        return function()
    finally:
        Stub.chat = original


def shell_reply(command):
    return {"role": "assistant", "content": "", "tool_calls": [{"function": {"name": "shell",
                                                                            "arguments": {"command": command}}}]}


def fairness_self_test(binary, directory, sandbox, check):
    """bn-1us6: a bridged CLI call reads the participant's /tmp; a text-only turn gets one nudge, the
    same in both arms; an infrastructure failure is rerun once and kept apart."""
    args = argparse.Namespace(split="development", bin=binary, binary_commit=git_head(), output=str(directory),
                              model=["dry-run-a"], seed=1405, backend="stub", backend_command=None, opened=None,
                              trial_tasks=None, families_only=False, secondary=[], sandbox=sandbox, trace="auto",
                              adapter_sha256=[])
    trial = Path(make_plan(args))
    plan = read_json(trial / "plan.json")

    def pick(task_type, arm):
        return next(item for item in plan["assignments"] if item["task_type"] == task_type and item["arm"] == arm)

    # H2: the participant writes /tmp/<name>.json and the proxied CLI reads it.
    bridged = pick("task-6", "inv")
    name = f"/tmp/rt-self-test-{uuid.uuid4().hex[:12]}.json"
    command = (f"printf '%s' '{{\"schema_version\":\"inv.command.v1\"}}' > {name} && "
               f"investigation record --input {name} --format json; echo; test -f {name} && echo KEPT")

    def tmp_script(messages, tools, state):
        steps = sum(message.get("role") == "assistant" for message in messages)
        if steps == 0:
            return shell_reply(command)
        if steps == 1:
            return shell_reply(f"test -f {name} && echo STILL-THERE")
        return None
    with_stub(tmp_script, lambda: run_trial(trial, only={bridged["id"]}, quiet=True))
    events = [json.loads(line) for line in (trial / "runs" / bridged["id"] / "participant.jsonl").read_text().splitlines()]
    shells = [event for event in events if event["event"] == "shell"]
    first = shells[0]["output"] if shells else ""
    check("bridged_cli_reads_participant_tmp", "INVALID_INPUT" in first and "IO_FAILURE" not in first
          and "KEPT" in first, first[:800])
    check("participant_tmp_lasts_the_run", len(shells) > 1 and "STILL-THERE" in shells[1]["output"],
          [shell["output"][:200] for shell in shells[:2]])
    proxied = TT["read_calls"](trial / "runs" / bridged["id"] / "evaluator/calls.jsonl")
    check("proxy_logged_the_tmp_call", any(call.get("subcommand") == "record" for call in proxied),
          [call.get("argv") for call in proxied][:5])
    if plan["sandbox"]["mode"] == "bwrap":
        check("participant_tmp_is_the_run_directory",
              (trial / "runs" / bridged["id"] / "tmp" / Path(name).name).is_file())
    Path(name).unlink(missing_ok=True)

    # H4: one nudge after a text-only turn, the same text in both arms; a second text-only turn ends.
    nudged = {}
    for arm in ARMS:
        target = pick("task-5", arm)

        def text_once(messages, tools, state):
            if not any(message.get("role") == "assistant" for message in messages):
                return {"role": "assistant", "content": "I will look at the files next."}
            return None
        with_stub(text_once, lambda: run_trial(trial, only={target["id"]}, quiet=True))
        record = read_json(trial / "runs" / target["id"] / "run.json")
        events = [json.loads(line) for line in (trial / "runs" / target["id"] / "participant.jsonl").read_text().splitlines()]
        nudged[arm] = ([event["content"] for event in events if event["event"] == "nudge"], record)
    check("text_only_turn_nudged_once", all(len(texts) == 1 and record["phases"]["participant"]["nudges"] == 1
                                            and record["status"] == "completed"
                                            and record["phases"]["participant"]["interruption"] == "submitted"
                                            for texts, record in nudged.values()),
          {arm: (texts, record["status"]) for arm, (texts, record) in nudged.items()})
    check("nudge_same_in_both_arms", nudged["inv"][0] == nudged["notes"][0], {arm: texts for arm, (texts, _) in nudged.items()})
    ends = pick("task-8", "notes")
    with_stub(lambda messages, tools, state: {"role": "assistant", "content": "Done thinking."},
              lambda: run_trial(trial, only={ends["id"]}, quiet=True))
    record = read_json(trial / "runs" / ends["id"] / "run.json")
    check("second_text_only_turn_ends", record["phases"]["participant"]["nudges"] == 1
          and record["phases"]["participant"]["cost"]["model_turns"] == 2, record["phases"]["participant"])

    # H5: a backend failure is rerun once; a second failure is kept as an infrastructure failure.
    once = pick("lookup", "notes")
    with_stub(lambda messages, tools, state: OSError("adapter exit 1: unexpected status 403 Forbidden")
              if state["calls"] == 1 else None, lambda: run_trial(trial, only={once["id"]}, quiet=True))
    record = read_json(trial / "runs" / once["id"] / "run.json")
    kept = trial / "reruns" / f"{once['id']}-1"
    check("infrastructure_failure_rerun", record["status"] == "completed" and record.get("rerun", {}).get("attempt") == 2
          and (kept / "run.json").is_file() and read_json(kept / "run.json")["status"] == "crashed"
          and "403" in record["rerun"]["earlier"][0]["backend_errors"][0] and "infrastructure_failure" not in record,
          {key: record.get(key) for key in ("status", "rerun")})
    always = pick("lookup", "inv")
    with_stub(lambda messages, tools, state: OSError("adapter exit 1: backend crashed"),
              lambda: run_trial(trial, only={always["id"]}, quiet=True))
    record = read_json(trial / "runs" / always["id"] / "run.json")
    check("infrastructure_failure_rerun_once", record["status"] == "crashed" and record["rerun"]["attempt"] == 2
          and record.get("infrastructure_failure") and (trial / "reruns" / f"{always['id']}-1").is_dir()
          and not (trial / "reruns" / f"{always['id']}-2").exists(), {key: record.get(key) for key in ("status", "rerun")})
    deviations = [entry for entry in read_calls(trial / "deviations.jsonl") if entry["kind"] == "infrastructure_rerun"]
    check("infrastructure_rerun_deviation", sorted(entry["assignment"] for entry in deviations) ==
          sorted([once["id"], always["id"]]), deviations)
    # bn-2r5q: an adapter that runs out of stall retries fails fast naming host_stall; the phase ends
    # crashed with crash_reason host_stall, and the infrastructure rerun covers it.
    stall = pick("task-8", "inv")
    with_stub(lambda messages, tools, state: OSError(
        "adapter exit 1: adapter refused: host_stall: claude stalled 3 times in a row (cap 20 s each)")
        if state["calls"] == 1 else None, lambda: run_trial(trial, only={stall["id"]}, quiet=True))
    record = read_json(trial / "runs" / stall["id"] / "run.json")
    kept = read_json(trial / "reruns" / f"{stall['id']}-1" / "run.json")
    crashed = [phase for phase in kept["phases"].values() if phase["status"] == "crashed"]
    check("host_stall_is_a_named_crash", kept["status"] == "crashed" and len(crashed) == 1
          and crashed[0].get("crash_reason") == "host_stall", kept.get("phases"))
    check("host_stall_is_rerun", record["status"] != "crashed" and record.get("rerun", {}).get("attempt") == 2
          and record["rerun"]["earlier"][0]["crash_reasons"] == ["host_stall"]
          and "infrastructure_failure" not in record, {key: record.get(key) for key in ("status", "rerun")})
    # bn-7mpc: a host call that hangs until the phase deadline is a host stall too; a short wait is not.
    check("host_stall_threshold", host_stalled(550, 600) and host_stalled(120, 600) and not host_stalled(20, 600)
          and host_stalled(30, 40) and not host_stalled(10, 40))
    hang = pick("task-7", "notes")
    saved = HOST_STALL_SECONDS
    globals()["HOST_STALL_SECONDS"] = 0
    try:
        with_stub(lambda messages, tools, state: TimeoutError("no reply before the deadline")
                  if state["calls"] == 1 else None, lambda: run_trial(trial, only={hang["id"]}, quiet=True))
    finally:
        globals()["HOST_STALL_SECONDS"] = saved
    record = read_json(trial / "runs" / hang["id"] / "run.json")
    hung = read_json(trial / "reruns" / f"{hang['id']}-1" / "run.json")
    check("deadline_hang_is_a_host_stall_and_rerun", hung["status"] == "crashed" and [
        phase.get("crash_reason") for phase in hung["phases"].values() if phase["status"] == "crashed"] == ["host_stall"]
        and record.get("rerun", {}).get("attempt") == 2 and record["status"] != "crashed",
        {key: record.get(key) for key in ("status", "rerun")})
    slow = pick("task-7", "inv")
    with_stub(lambda messages, tools, state: TimeoutError("the last turn ran past the deadline")
              if state["calls"] == 1 else None, lambda: run_trial(trial, only={slow["id"]}, quiet=True))
    record = read_json(trial / "runs" / slow["id"] / "run.json")
    check("short_deadline_overrun_stays_timed_out", "timed_out" in [
        phase["status"] for phase in record["phases"].values()] and "rerun" not in record,
        {key: record.get(key) for key in ("status", "phases")})
    other = read_json(trial / "reruns" / f"{once['id']}-1" / "run.json")
    check("other_crash_is_backend_error", [phase.get("crash_reason") for phase in other["phases"].values()
                                           if phase["status"] == "crashed"] == ["backend_error"], other.get("phases"))
    deviation = next(entry for entry in read_calls(trial / "deviations.jsonl")
                     if entry["kind"] == "infrastructure_rerun" and entry["assignment"] == stall["id"])
    check("host_stall_deviation_names_the_reason", deviation.get("crash_reasons") == ["host_stall"], deviation)
    # A resumed run counts the kept attempt and does not rerun again.
    check("rerun_count_resumes", len(earlier_attempts(Trial(trial, backend=False), always)) == 1)
    schema = read_json(ROOT / "training/release-trial/run-record.schema.json")
    for target in (bridged, once, always, ends, stall):
        errors = schema_check(read_json(trial / "runs" / target["id"] / "run.json"), schema)
        check(f"fairness_run_record_schema:{target['id']}", not errors, errors[:5])
    errors = schema_check(read_json(trial / "reruns" / f"{stall['id']}-1" / "run.json"), schema)
    check("host_stall_record_schema", not errors, errors[:5])
    graded = grade_trial(trial)
    reconcile = graded["reconcile"]
    check("reconcile_lists_infrastructure", reconcile["infrastructure_reruns"] == sorted(
        [f"{once['id']}-1", f"{always['id']}-1", f"{stall['id']}-1", f"{hang['id']}-1"])
          and reconcile["infrastructure_failures"] == [always["id"]], reconcile)
    rows = {row["assignment"]["id"]: row for row in read_json(trial / "grades/graded-runs.json")}
    check("graded_rows_mark_reruns", rows[once["id"]]["rerun"] and not rows[once["id"]]["infrastructure_failure"]
          and rows[always["id"]]["infrastructure_failure"], {key: rows[key] for key in (once["id"], always["id"])})
    check("fairness_trial_verifies", verify(trial)["ok"])


def budget_set_self_test(binary, directory, sandbox, check):
    """bn-1il0: a development plan takes the output ceilings and no per-reply cap by default; a sealed
    plan must name its budget set; `pilot` is the 038d6b1f budgets; the session's per-reply request
    follows the plan."""
    check("pilot_budget_set_is_the_pilot", BUDGET_SETS["pilot"]["budgets"] == RUNNER["BUDGETS"]
          and BUDGET_SETS["pilot"]["per_reply_output_cap"] == 2048)
    ceilings, pilot = BUDGET_SETS["ceilings-2026-11-29"]["budgets"], BUDGET_SETS["pilot"]["budgets"]
    check("ceilings_raise_output_only", all(
        ceilings[role]["output_tokens"] > pilot[role]["output_tokens"]
        and {key: value for key, value in ceilings[role].items() if key != "output_tokens"}
        == {key: value for key, value in pilot[role].items() if key != "output_tokens"} for role in pilot)
          and ceilings["investigator"]["output_tokens"] == 64_000 and ceilings["successor"]["output_tokens"] == 24_000)
    try:
        budget_set_of("sealed", None)
        check("sealed_plan_must_name_a_budget_set", False)
    except HarnessError as error:
        check("sealed_plan_must_name_a_budget_set", "--budget-set" in str(error), str(error))
    check("sealed_plan_takes_a_named_set", budget_set_of("sealed", "pilot")[0] == "pilot")
    c30 = BUDGET_SETS["ceilings-2026-11-30"]["budgets"]
    check("c30_raises_time_and_shell_calls_over_c29", all(
        {key: value for key, value in c30[role].items() if key not in ("seconds", "tool_calls")}
        == {key: value for key, value in ceilings[role].items() if key not in ("seconds", "tool_calls")}
        for role in ceilings)
          and c30["investigator"]["seconds"] == 600 and c30["successor"]["seconds"] == 300
          and c30["investigator"]["tool_calls"] == 80 and c30["successor"]["tool_calls"] == 40
          and BUDGET_SETS["ceilings-2026-11-30"]["per_reply_output_cap"] is None)
    ceilings = BUDGET_SETS[DEVELOPMENT_BUDGET_SET]["budgets"]
    args = argparse.Namespace(split="development", bin=binary, binary_commit=git_head(), output=str(directory),
                              model=["dry-run-a"], seed=1405, backend="stub", backend_command=None, opened=None,
                              trial_tasks=None, families_only=True, secondary=[], sandbox=sandbox, trace="none",
                              adapter_sha256=[])
    trial = Path(make_plan(args))
    plan = read_json(trial / "plan.json")
    check("development_plan_uses_the_ceilings", plan["budget_set"] == DEVELOPMENT_BUDGET_SET
          and plan["budgets"] == ceilings and plan["per_reply_output_cap"] is None,
          {key: plan.get(key) for key in ("budget_set", "budgets", "per_reply_output_cap")})
    target = next(item for item in plan["assignments"] if item["task_type"] == "lookup")
    seen = []
    original = Stub.chat

    def chat(self, model, messages, tools, options, session_id, timeout):
        seen.append(options.get("num_predict"))
        return original(self, model, messages, tools, options, session_id, timeout)
    Stub.chat = chat
    try:
        run_trial(trial, only={target["id"]}, quiet=True)
    finally:
        Stub.chat = original
    check("no_per_reply_cap", seen and seen[0] > PILOT_PER_REPLY_OUTPUT_CAP
          and seen[0] <= ceilings["investigator"]["output_tokens"], seen[:3])
    pinned = argparse.Namespace(**dict(vars(args), output=str(directory) + "-pilot", budget_set="pilot"))
    plan = read_json(Path(make_plan(pinned)) / "plan.json")
    check("pilot_set_plans_the_pilot_caps", plan["budget_set"] == "pilot" and plan["budgets"] == pilot
          and plan["per_reply_output_cap"] == 2048)


def operator_gates_self_test(trial, scratch, check):
    """A sealed plan or run refuses ADAPTER_DEBUG_DIR in the adapter's environment (a development
    trial does not), and --before-each stops a run before an assignment starts, or lets it run
    (bn-1xdb)."""
    scratch.mkdir(parents=True)
    sealed = scratch / "sealed-trial"
    sealed.mkdir()
    (sealed / "plan.json").write_text(json.dumps({"split": "sealed"}), encoding="utf-8")
    args = argparse.Namespace(split="sealed", output=str(scratch / "sealed-plan"), backend="command",
                              model=["m1", "m2"], trial_tasks=None, families_only=True, opened=None)
    previous = os.environ.get("ADAPTER_DEBUG_DIR")
    os.environ["ADAPTER_DEBUG_DIR"] = str(scratch / "debug")
    refusals = []
    try:
        for attempt in (lambda: make_plan(args), lambda: run_trial(sealed, quiet=True)):
            try:
                attempt()
                refusals.append(None)
            except Exception as error:  # noqa: BLE001 - any other failure fails the check
                refusals.append(f"{type(error).__name__}: {error}")
        refuse_development_environment("development")
        development_allowed = True
    except HarnessError:
        development_allowed = False
    finally:
        if previous is None:
            os.environ.pop("ADAPTER_DEBUG_DIR", None)
        else:
            os.environ["ADAPTER_DEBUG_DIR"] = previous
    for name, refusal in zip(("sealed_plan_refuses_debug_dir", "sealed_run_refuses_debug_dir"), refusals):
        check(name, bool(refusal) and refusal.startswith("HarnessError") and "ADAPTER_DEBUG_DIR" in refusal, refusal)
    check("development_allows_debug_dir", development_allowed)

    plan = read_json(trial / "plan.json")
    target = next(item for item in plan["assignments"] if item["task_type"] == "lookup" and item["arm"] == "notes")
    marker = scratch / "before-each.txt"
    try:
        run_trial(trial, only={target["id"]}, quiet=True, before_each=[sys.executable, "-c", "raise SystemExit(3)"])
        stopped = None
    except StoppedBeforeAssignment as stop:
        stopped = str(stop)
    deviations = [json.loads(line) for line in (trial / "deviations.jsonl").read_text().splitlines()] if (
        trial / "deviations.jsonl").is_file() else []
    check("before_each_stops_before_the_assignment", stopped is not None and target["id"] in stopped
          and not (trial / "runs" / target["id"]).exists()
          and any(item["kind"] == "run_stopped_before_assignment" and item["assignment"] == target["id"]
                  and item["exit"] == 3 for item in deviations), stopped)
    run_trial(trial, only={target["id"]}, quiet=True, before_each=[
        sys.executable, "-c", "import os, sys; open(sys.argv[1], 'a').write(os.environ['RELEASE_TRIAL_NEXT'])",
        str(marker)])
    record = trial / "runs" / target["id"] / "run.json"
    check("before_each_passes_and_names_the_assignment", marker.is_file() and marker.read_text() == target["id"]
          and record.is_file() and read_json(record)["status"] == "completed")


def phase_identity_self_test(binary, scratch, sandbox, check):
    """bn-30jn: in a CLI-arm finishing run, each phase writes to the case under its own declared session,
    the reviewer and re-reviewer as agent:reviewer although their commands name no actor, and the other
    phases as the investigator's actor; the journal records it. Scripted stub turns only: no model.
    Run with the bridge (no trace) and, where the trace works, with the binary in the sandbox."""
    plan_of = lambda **fields: types.SimpleNamespace(trial=types.SimpleNamespace(plan=fields.pop("plan")),
                                                     assignment=fields, sandbox=None)
    policy = {"phase_identity": PHASE_IDENTITY}
    check("phase_identity_finish_inv_only", Run.declare(plan_of(plan=policy, arm="inv", task_type="finish"),
                                                        "reviewer", "s") == {"session": "reviewer:s",
                                                                             "actor": "agent:reviewer"}
          and Run.declare(plan_of(plan=policy, arm="inv", task_type="finish-solo"), "closer", "s") == {
              "session": "closer:s"}
          and Run.declare(plan_of(plan=policy, arm="notes", task_type="finish"), "reviewer", "s") == {}
          and Run.declare(plan_of(plan=policy, arm="inv", task_type="family"), "investigator", "s") == {})
    check("phase_identity_absent_from_older_plans",
          Run.declare(plan_of(plan={}, arm="inv", task_type="finish"), "reviewer", "s") == {})
    # Each phase writes one question without --actor, then makes its end marker. The investigator
    # first opens the case with `start`, whose writes the CLI does not stamp with the declared session,
    # and records an observation and a conclusion. bn-fur5: the re-reviewer also records a review of
    # it and the reviewer does not, as in close5 s20261204 r0011, so the reviewer's phase is empty.
    # Every phase runs in the run's work directory, sandboxed or not, so the commands name the
    # workspace relatively: /work exists only inside bwrap (bn-2m65).
    markers = (("rereviewed.ready", "rereviewer"), ("reviewed.ready", "reviewer"), ("revised.ready", "reviser"),
               ("done.ready", "closer"), ("handoff.ready", "investigator"))

    def script(messages, tools, state):
        prompt = messages[1]["content"]
        role = next(role for marker, role in markers if marker in prompt)
        marker = next(marker for marker, name in markers if name == role)
        step = sum(message.get("role") == "assistant" for message in messages)
        commands = [f"investigation --workspace ./casework question add 'Asked by the {role}' 2>&1 | tail -n 2",
                     f"touch {marker}"]
        if role == "investigator":
            commands.insert(0, "investigation init ./casework --no-vault --import-root . --actor agent:investigator "
                               ">/dev/null 2>&1; investigation --workspace ./casework start 'Phase identity self-test' "
                               "--attach ./source.txt 2>&1 | tail -n 2")
            commands.insert(1, "src=$(investigation --workspace ./casework source list 2>&1 | grep -o 'src-[a-z0-9]*' "
                               "| head -n 1); printf \"o1: observation add 'The source has a first line' --source %s "
                               "--lines 1\\nc1: conclusion add 'The source was read' --support @o1 --scope 'This "
                               "source'\\n\" \"$src\" | investigation --workspace ./casework batch - 2>&1 | tail -n 2")
        if role == "rereviewer":
            commands.insert(1, "c=$(investigation --workspace ./casework conclusion list 2>&1 | grep -o "
                               "'concl-[a-z0-9]*' | head -n 1); investigation --workspace ./casework review submit "
                               "\"$c\" --verdict supports --method 'Re-read the source' --isolation "
                               "fresh_context_unblinded 2>&1 | tail -n 2")
        return shell_reply(commands[step]) if step < len(commands) else {"role": "assistant", "content": "Done."}

    scratch.mkdir(parents=True)
    modes = ["none"] + (["strace"] if sandbox != "none" and bwrap_works() and strace_works() else [])
    for trace in modes:
        args = argparse.Namespace(split="development", bin=binary, binary_commit=git_head(),
                                  output=str(scratch / f"trace-{trace}"), model=["dry-run-a"], seed=1405,
                                  backend="stub", backend_command=None, opened=None, trial_tasks=None,
                                  families_only=False, secondary=[], sandbox=sandbox, trace=trace, adapter_sha256=[],
                                  finish=True, subset_task_type=["finish"], subset_arm=["inv"])
        trial = Path(make_plan(args))
        plan = read_json(trial / "plan.json")
        check(f"phase_identity_planned:{trace}", plan.get("phase_identity") == PHASE_IDENTITY, plan.get("phase_identity"))
        target = next(item for item in plan["assignments"] if item["task_type"] == "finish")
        with_stub(script, lambda: run_trial(trial, only={target["id"]}, quiet=True))
        run_dir = trial / "runs" / target["id"]
        record = read_json(run_dir / "run.json")
        phases = record["phases"]
        expected = {role: {"session": f"{role}:{phases[role]['session_id']}",
                           **({"actor": PHASE_IDENTITY["actors"][role]} if role in PHASE_IDENTITY["actors"] else {})}
                    for role in ("investigator", "reviewer", "reviser", "rereviewer", "closer") if role in phases}
        check(f"phase_identity_run_completed:{trace}", record["status"] == "completed" and len(expected) == 5,
              {name: phase["status"] for name, phase in phases.items()} or record.get("error"))
        check(f"phase_identity_declared_per_phase:{trace}",
              {role: phases[role].get("declared") for role in expected} == expected,
              {role: phases[role].get("declared") for role in expected})
        # What the CLI recorded: each journal event's actor and declared session, by phase.
        recorded = {}
        for path in sorted(run_dir.glob("work/casework/state/cases/*/events/*.json")):
            event = read_json(path)
            session = (event.get("session_reads") or {}).get("session")
            role = session.split(":", 1)[0] if session else None
            recorded.setdefault(role, set()).add((event.get("actor"), session))
        want = {role: {(f"agent:{'reviewer' if role in PHASE_IDENTITY['actors'] else 'investigator'}",
                        declared["session"])} for role, declared in expected.items()}
        # bn-2ssw: start's case and source write carries the investigator's declared session too.
        check(f"phase_identity_recorded_by_cli:{trace}", recorded == want,
              {str(role): sorted(map(str, pairs)) for role, pairs in recorded.items()})
        check(f"phase_identity_sessions_distinct:{trace}",
              len({declared["session"] for declared in expected.values()}) == len(expected))
        # bn-fur5: each phase's record says what it wrote under its session; the reviewer's phase, which
        # wrote no review, reads review_recorded false, and the grader lists it as missing its write.
        writes = {role: phases[role].get("writes") for role in expected}
        question = {"question.create": 1}
        want_writes = {"investigator": {"events": 3, "ops": {"conclusion.create": 1, "observation.add": 1,
                                                              **question}},
                       "reviewer": {"events": 1, "ops": question, "expected": "review.submit",
                                    "review_recorded": False},
                       "reviser": {"events": 1, "ops": question},
                       "rereviewer": {"events": 2, "ops": {**question, "review.submit": 1},
                                      "expected": "review.submit", "review_recorded": True},
                       "closer": {"events": 1, "ops": question}}
        check(f"phase_writes_recorded_per_phase:{trace}", writes == want_writes, writes)
        graded = FINISH_GRADER["phase_writes"](run_dir / "work", phases)
        check(f"phase_writes_grader_flags_the_empty_review_phase:{trace}",
              graded is not None and graded["missing"] == ["reviewer"]
              and {role: {key: value for key, value in entry.items() if key != "session"}
                   for role, entry in graded["phases"].items()} == want_writes, graded)


def exploratory_self_test(binary, scratch, sandbox, check):
    """`plan --exploratory` (bn-1web): one model is allowed on the sealed split only with the flag and a
    reason; the plan, grade, summary, reconcile and verify outputs say it is not gate evidence; and the
    gate's admission rule refuses it while it admits a sealed plan without the flag."""
    def refusal(*arguments):
        try:
            check_model_count(*arguments)
            return None
        except HarnessError as error:
            return str(error)
    check("sealed_one_model_refused_without_exploratory",
          "two pinned models" in (refusal("sealed", ["m1"], None) or ""), refusal("sealed", ["m1"], None))
    check("sealed_one_model_allowed_when_exploratory", refusal("sealed", ["m1"], "probe a third model") is None)
    check("exploratory_needs_a_reason", "reason" in (refusal("sealed", ["m1"], "  ") or ""))
    check("sealed_two_models_unchanged", refusal("sealed", ["m1", "m2"], None) is None)
    check("gate_admits_a_sealed_plan_without_the_flag", gate_evidence({"split": "sealed"})["gate_evidence"])
    check("gate_refuses_an_exploratory_plan", not gate_evidence(
        {"split": "sealed", "exploratory": True, "exploratory_reason": "x"})["gate_evidence"])
    check("gate_refuses_a_development_plan", not gate_evidence({"split": "development"})["gate_evidence"])

    args = argparse.Namespace(split="development", bin=binary, binary_commit=git_head(), output=str(scratch),
                              model=["m1"], seed=11, backend="stub", backend_command=None, opened=None,
                              trial_tasks=None, families_only=False, secondary=[], sandbox=sandbox, trace="auto",
                              adapter_sha256=[], exploratory="self-test: a one-model exploratory plan")
    directory = make_plan(args)
    plan = read_json(directory / "plan.json")
    check("exploratory_plan_marked", plan.get("exploratory") is True and plan.get("gate_evidence") is False
          and plan["exploratory_reason"].startswith("self-test") and plan["purpose"].startswith(EXPLORATORY_LABEL),
          {key: plan.get(key) for key in ("exploratory", "exploratory_reason", "gate_evidence", "purpose")})
    target = next(item for item in plan["assignments"] if item["task_type"] == "lookup")
    run_trial(directory, only={target["id"]}, quiet=True)
    graded = grade_trial(directory)
    labelled = [graded, read_json(directory / "grades/summary.json"), read_json(directory / "grades/reconcile.json"),
                verify(directory)]
    check("exploratory_outputs_labelled", all(item.get("exploratory") is True and item.get("gate_evidence") is False
                                              and item.get("label") == EXPLORATORY_LABEL for item in labelled)
          and read_json(directory / "grades/summary.json")["note"].startswith(EXPLORATORY_LABEL),
          [{key: item.get(key) for key in ("exploratory", "gate_evidence", "label")} for item in labelled])
    check("exploratory_trial_still_verifies", labelled[3]["ok"], labelled[3])
    try:
        admit_to_gate(directory)
        check("gate_admission_refuses_the_exploratory_trial", False)
    except HarnessError as error:
        check("gate_admission_refuses_the_exploratory_trial", EXPLORATORY_LABEL in str(error), str(error))


def adapter_self_test(scratch, adapter, check):
    """The conformance checks pass a conforming stub adapter (written to a temporary directory, never to
    the repository) and fail a broken one; the plan pins the script, not only its interpreter."""
    shape = {"message": {"role": "assistant", "content": ""}, "eval_count": 5}
    check("zero_input_refused_without_cached", "prompt_eval_count is 0: input tokens are not metered" in
          reply_problems(dict(shape, prompt_eval_count=0), set()))
    check("zero_input_refused_with_zero_cached", "prompt_eval_count is 0: input tokens are not metered" in
          reply_problems(dict(shape, prompt_eval_count=0, prompt_eval_cached_count=0), set()))
    check("fully_cached_turn_accepted", not reply_problems(dict(shape, prompt_eval_count=0,
                                                                prompt_eval_cached_count=900), set()))
    argv = [sys.executable, "-I", str(adapter)]
    report = adapter_conformance(argv, ["m1", "m2"], deadline=30)
    check("adapter_conformance_passes_the_stub", not report["failed"] and report["checks"] >= 11, report)
    broken = scratch / "broken-adapter.py"
    broken.write_text('''import json, sys
request = json.load(sys.stdin)
if request["kind"] == "describe":
    reply = {"provider": "broken", "version": "1", "metering": "none",
             "models": {model: "broken:" + model for model in request["models"]}}
else:
    reply = {"message": {"role": "assistant", "content": "", "tool_calls": [
                 {"function": {"name": "delete_everything", "arguments": "{}"}}]},
             "prompt_eval_count": "many", "eval_count": 1}
json.dump(reply, sys.stdout)
''', encoding="utf-8")
    report = adapter_conformance([sys.executable, "-I", str(broken)], ["m1"], deadline=30)
    failed = {item["check"] for item in report["failed"]}
    check("adapter_conformance_fails_a_broken_adapter",
          {"chat_reply_shape:m1", "tool_call_round_trip:m1", "refuses_unknown_kind", "shell_still_used:m1"} <= failed,
          sorted(failed))
    refusing = scratch / "shell-refusing-adapter.py"
    refusing.write_text(ADAPTER_EXAMPLE.replace(
        '''    reply = {"message": {"role": "assistant", "content": "", "tool_calls": [{"function": call}]},''',
        '''    calls = [{"function": call}] if call["name"] == "submit_answer" else []
    text = "" if calls else "I can't create the review: the shell tool is unavailable (code-mode host is disabled)."
    reply = {"message": {"role": "assistant", "content": text, "tool_calls": calls},'''), encoding="utf-8")
    report = adapter_conformance([sys.executable, "-I", str(refusing)], ["m1"], deadline=30)
    failed = {item["check"] for item in report["failed"]}
    check("adapter_conformance_fails_a_shell_refusal", failed == {"shell_still_used:m1"}, report["failed"])
    check("shell_check_flags_the_trial_phrasing", all(SHELL_UNAVAILABLE.search(text) for text in (
        "the shell tool was unavailable (`code-mode host is disabled`)",
        "I couldn't create the review because shell execution was unavailable.",
        "the available shell command runner is not accessible.",
        "I can't execute shell commands in this environment.")) and not SHELL_UNAVAILABLE.search(
        "Review written to review.md; the citation is source.txt line 4."))
    files = adapter_files(argv)
    check("adapter_digest_pins_the_script", str(adapter.resolve()) in files and len(files) == 2, files)
    config = {"kind": "command", "argv": argv, "adapter_files": files}
    make_backend(config)
    original = adapter.read_text(encoding="utf-8")
    adapter.write_text(original + "# edited\n", encoding="utf-8")
    try:
        make_backend(config)
        check("adapter_change_refused", False)
    except HarnessError:
        check("adapter_change_refused", True)
    adapter.write_text(original, encoding="utf-8")


def trial_task_self_test(scratch, check):
    """Sealed trial-task instances end to end, with copies of development instances and a throwaway
    passphrase in a temporary directory: the source and key roots are honoured, the seal commits only
    digests, the opened bundle passes the plan's commitment check, and a changed or substituted file fails."""
    seal = runpy.run_path(str(ROOT / "scripts/seal-release-families.py"))
    authoring = scratch / "authoring"
    (authoring / "keys").mkdir(parents=True)
    task6 = read_json(ROOT / "training/trial-tasks/tasks/task-6-lost-response-conflict.json")
    task6.update(family="release-t6-01", split="sealed", key="keys/release-t6-01.json")
    variant = task6["phase"]["variant"]
    sources = authoring / "sources/release-t6-01" / variant
    sources.mkdir(parents=True)
    origin = ROOT / "fixtures/development/trial-tasks/proofer-temperature-drift" / variant
    for name in ("source.txt", "update.txt"):
        (sources / name).write_bytes((origin / name).read_bytes() + b"Self-test copy.\n")
    key = read_json(ROOT / "training/trial-tasks/keys/proofer-temperature-drift.json")
    (authoring / "keys/release-t6-01.json").write_text(json.dumps(key), encoding="utf-8")
    (authoring / "task-6").mkdir()
    (authoring / "task-6/release-t6-01.json").write_text(json.dumps(task6, indent=1), encoding="utf-8")
    task8 = read_json(ROOT / "training/trial-tasks/tasks-8-10/development/task-8-export-stalls.json")
    task8.update(id="release-t8-01", split="sealed")
    (authoring / "task-8/release-t8-01").mkdir(parents=True)
    for source in task8["setup"]["base"]["sources"]:
        target = f"release-t8-01/{source['as']}"
        (authoring / "task-8" / target).write_bytes((ROOT / source.pop("from")).read_bytes() + b"Self-test copy.\n")
        source["from_instance_dir"] = target
    (authoring / "task-8/release-t8-01.json").write_text(json.dumps(task8, indent=1), encoding="utf-8")
    index = {"6": ["task-6/release-t6-01.json"], "8": ["task-8/release-t8-01.json"],
             "source_root": "sources", "key_root": "."}
    (authoring / "trial-tasks.json").write_text(json.dumps(index), encoding="utf-8")

    # Item 2: the roots are honoured, and every file is pinned at plan time.
    tasks, roots, index_sha256 = load_trial_tasks(authoring / "trial-tasks.json")
    cases = CaseSet("development", None, tasks, roots)
    loaded = cases.task(tasks["6"][0])
    check("trial_task_source_root", TT["source_dir"](loaded) == sources.resolve()
          and TT["key_path"](loaded) == (authoring / "keys/release-t6-01.json").resolve())
    inputs = cases.task_inputs()
    check("trial_task_inputs_pinned", {path.relative_to(authoring.resolve()).as_posix() for path in inputs
                                       if path.is_relative_to(authoring.resolve())} ==
          {"task-6/release-t6-01.json", "keys/release-t6-01.json", f"sources/release-t6-01/{variant}/source.txt",
           f"sources/release-t6-01/{variant}/update.txt", "task-8/release-t8-01.json",
           "task-8/release-t8-01/source.txt", "task-8/release-t8-01/update.txt"}, [str(path) for path in inputs])
    check("trial_task_units", Counter(unit["task_type"] for unit in units(types.SimpleNamespace(
        manifest={"families": []}, families={}, trial_tasks=tasks, task=cases.task))) == {"task-6": 1, "task-8": 1})

    # Item 1: seal with a throwaway passphrase, commit digests only, open, and check the commitments.
    passphrase = scratch / "throwaway.key"
    passphrase.write_bytes(os.urandom(32).hex().encode())
    passphrase.chmod(0o600)
    # The scratch copy drops any real trial-task commitments, so the throwaway seal also runs once
    # the release's own instances are sealed (bn-1jpq).
    manifest = scratch / "manifest.json"
    committed = read_json(SEALED_MANIFEST)
    committed.pop("trial_tasks", None)
    manifest.write_text(json.dumps(committed, indent=2) + "\n", encoding="utf-8")
    ciphertext = scratch / "trial-tasks.tar.gz.enc"
    section = seal["bundle_trial_tasks"](authoring, passphrase, {"authors": ["self-test"]}, manifest, ciphertext)
    public = json.dumps(section)
    check("trial_task_commitments_are_opaque", section["counts"]["6"] == 1 and section["counts"]["8"] == 1
          and "proofer" not in public and "source.txt" not in public and "Self-test copy" not in ciphertext.read_text(
              encoding="latin-1"), section)
    try:
        seal["bundle_trial_tasks"](authoring, passphrase, {}, manifest, ciphertext)
        check("trial_task_seal_once", False)
    except SystemExit:
        check("trial_task_seal_once", True)
    opened = scratch / "opened"
    opened.mkdir(mode=0o700)
    seal["unpack_trial_tasks"](passphrase, opened, section, ciphertext)
    tasks, roots, index_sha256 = load_trial_tasks(opened / "trial-tasks/trial-tasks.json")
    sealed = CaseSet("development", None, tasks, roots)
    sealed.opened = opened.resolve()

    def refused(**changes):
        try:
            check_sealed_trial_tasks(**{"case_set": sealed, "index_sha256": index_sha256,
                                        "manifest": {"trial_tasks": section}, **changes})
            return False
        except HarnessError:
            return True
    check("trial_task_commitments_accept_the_opened_bundle", not refused())
    check("trial_task_commitments_refuse_another_index", refused(index_sha256="0" * 64))
    check("trial_task_commitments_refuse_no_section", refused(manifest={}))
    partial = CaseSet("development", None, {"6": tasks["6"]}, roots)
    partial.opened = sealed.opened
    check("trial_task_commitments_refuse_a_partial_plan", refused(case_set=partial))
    victim = opened / "trial-tasks/sources/release-t6-01" / variant / "update.txt"
    victim.chmod(0o600)
    victim.write_bytes(victim.read_bytes() + b"changed\n")
    check("trial_task_commitments_refuse_a_changed_source", refused())
    # The checker refuses development bytes, non-opaque IDs and development splits.
    (sources / "update.txt").write_bytes((origin / "update.txt").read_bytes())
    try:
        seal["check_trial_task_set"](authoring)
        check("trial_task_check_refuses_reused_bytes", False)
    except ValueError as error:
        check("trial_task_check_refuses_reused_bytes", "reuse" in str(error), str(error))
    (sources / "update.txt").write_bytes((origin / "update.txt").read_bytes() + b"Self-test copy.\n")
    task6.update(family="proofer-temperature-drift")
    (authoring / "task-6/release-t6-01.json").write_text(json.dumps(task6), encoding="utf-8")
    try:
        seal["check_trial_task_set"](authoring)
        check("trial_task_check_refuses_named_ids", False)
    except ValueError as error:
        check("trial_task_check_refuses_named_ids", "opaque" in str(error), str(error))


STUB_ADAPTER_MAIN = '''


request = json.load(sys.stdin)
if request["kind"] == "describe":
    reply = {"provider": "stub adapter", "version": "1", "metering": "deterministic estimate: serialized characters / 4",
             "models": {model: "stub:" + model for model in request["models"]}}
elif request["kind"] != "chat":
    sys.exit("unknown request kind")
elif "protocol check, not a task" in request["messages"][1]["content"]:
    fields = {name: "conformance" if name == "answer" else "none" for name in ("answer", "citation", "limitation", "next")}
    reply = {"message": {"role": "assistant", "content": "", "tool_calls": [
                 {"function": {"name": "submit_answer", "arguments": fields}}]},
             "prompt_eval_count": len(json.dumps(request["messages"])) // 4, "eval_count": 20,
             "prompt_eval_cached_count": 0, "done_reason": "stop"}
else:
    reply = dict(Stub().chat(request["model"], request["messages"], request["tools"], None, None, None),
                 prompt_eval_cached_count=0)
json.dump(reply, sys.stdout)
'''


def family_set_self_test(binary, scratch, sandbox, check):
    """A later sealed family set end to end (bn-3m9z), with the seal tool's throwaway families: seal a set
    under the next unused name (never a registered set such as s2) into a temporary copy of the registry
    and release directory with a throwaway passphrase, open it
    outside the repository, then plan, run and grade on it through the sealed split. No real sealed
    content is read: the first set's ciphertexts are copied, never opened. The refusals for spent
    first-set lookups and trial tasks, the per-set counts and the gate's admission are checked too.
    Returns a short report of the end-to-end part ("skipped" without bubblewrap and strace)."""
    import contextlib
    scratch.mkdir(parents=True)
    tool = runpy.run_path(str(SEAL_TOOL))
    seal_globals = tool["seal"].__globals__
    release = scratch / "release"
    release.mkdir()
    for path in RELEASE_FAMILIES.iterdir():
        if path.is_file():
            shutil.copyfile(path, release / path.name)
    if (RELEASE_FAMILIES / "sets").is_dir():  # registered later sets stay registered; copied, never opened
        shutil.copytree(RELEASE_FAMILIES / "sets", release / "sets")
    registry = scratch / "family-registry.json"
    shutil.copyfile(REGISTRY, registry)
    saved_seal = {name: seal_globals[name] for name in ("REGISTRY", "RELEASE", "MANIFEST", "CIPHERTEXT",
                                                        "TRIAL_TASK_CIPHERTEXT")}
    saved = {name: globals()[name] for name in ("REGISTRY", "RELEASE_FAMILIES", "SEALED_MANIFEST")}
    seal_globals.update(REGISTRY=registry, RELEASE=release, MANIFEST=release / "manifest.json",
                        CIPHERTEXT=release / "sealed.tar.gz.enc", TRIAL_TASK_CIPHERTEXT=release / "trial-tasks.tar.gz.enc")
    globals().update(REGISTRY=registry, RELEASE_FAMILIES=release, SEALED_MANIFEST=release / "manifest.json")
    report = {}

    def refusal(action):
        try:
            action()
            return None
        except HarnessError as error:
            return str(error)

    try:
        passphrase = scratch / "throwaway.key"
        passphrase.write_bytes(os.urandom(32).hex().encode())
        passphrase.chmod(0o600)
        # Throwaway names no real set uses: the next unused one, and the one after it as an unknown set.
        registered = sorted({tool["family_set_of"](f["id"]) for f in read_json(registry)["families"]
                             if f["split"] == "sealed" and f["domain"] != "lookup"} - {None},
                            key=lambda name: int(name[1:]))
        number = int(registered[-1][1:]) + 1 if registered else 2
        A, B = f"s{number}", f"s{number + 1}"
        authoring = scratch / "authoring-later"
        with contextlib.redirect_stdout(sys.stderr):
            tool["self_test_set"](authoring, A, "h")
            tool["seal"](authoring, passphrase, {"authors": ["self-test"]}, A)
        opened = scratch / "opened-later"
        opened.mkdir(mode=0o700)
        tool["unpack"](passphrase, opened, A)
        check("family_set_manifest_path", sealed_manifest_path(A) == release / f"sets/{A}/manifest.json"
              and sealed_manifest_path(None) == release / "manifest.json")

        # The case set reads the s2 manifest and checks the opened bundle against the s2 registrations only.
        cases = CaseSet("sealed", opened, {}, family_set=A)
        check("family_set_case_set", cases.manifest_path == release / f"sets/{A}/manifest.json"
              and len(cases.manifest["families"]) == 84 and all(f.startswith(f"release-{A}-") for f in cases.entries)
              and not cases.trial_tasks and not cases.diagnostic_lookups)
        try:
            CaseSet("sealed", opened, {})
            check("first_set_checked_against_its_own_registrations", False)
        except (HarnessError, ValueError, OSError) as error:
            check("first_set_checked_against_its_own_registrations", "release-" in str(error), str(error))
        check("unknown_set_refused", f"no sealed set {B}" in (refusal(lambda: CaseSet("sealed", opened, {},
                                                                                    family_set=B)) or ""))
        check("bad_set_name_refused", "s2, s3" in (refusal(lambda: CaseSet("sealed", opened, {}, family_set="s1")) or ""))
        manifest = read_json(sealed_manifest_path(A))
        loaded = read_json(registry)
        check("per_set_counts_pass", check_set_counts(manifest, loaded, A)["families"] == 84)
        short = dict(manifest, families=manifest["families"][1:])
        check("per_set_counts_refuse_a_missing_family", "list different" in (
            refusal(lambda: check_set_counts(short, loaded, A)) or ""))
        unbalanced = dict(manifest, families=[dict(entry, twin="missing") for entry in manifest["families"]])
        check("per_set_counts_refuse_unbalanced_twins", "not balanced" in (
            refusal(lambda: check_set_counts(unbalanced, loaded, A)) or ""))
        check("per_set_counts_refuse_another_sets_manifest", "names set" in (
            refusal(lambda: check_set_counts(manifest, loaded, None)) or ""))
        check("per_set_counts_first_set", check_set_counts(read_json(release / "manifest.json"), loaded, None)[
            "families"] == 84)

        # Lookups and tasks 5-10 stay with the spent first set: refused for s2 unless labelled diagnostics.
        # The sealed split refuses the stub backend, so the stub plays through a command adapter outside the
        # repository: the Stub class's own source, answering the conformance prompt directly.
        source = Path(__file__).read_text(encoding="utf-8")
        adapter = scratch / "stub-adapter.py"
        adapter.write_text("import json, re, sys\n\n" + source[source.index("\nclass Stub:"):source.index(
            "\n\n\nclass CommandBackend")] + STUB_ADAPTER_MAIN, encoding="utf-8")

        def arguments(**changes):
            values = dict(split="sealed", bin=binary, binary_commit=git_head(), output=str(scratch / "trial"),
                          model=["m1", "m2"], seed=23, backend="command",
                          backend_command=f"{shlex.quote(sys.executable)} -I {shlex.quote(str(adapter))}",
                          adapter_sha256=[sha_file(adapter)], opened=str(opened), trial_tasks=None,
                          families_only=True, family_set=A, spent_diagnostics=False, secondary=[],
                          sandbox="bwrap", trace="strace", exploratory=None, budget_set="pilot")
            values.update(changes)
            return argparse.Namespace(**values)
        index = ROOT / read_json(DEV_SETS[SPENT_DIAGNOSTICS] / "manifest.json")["trial_task_index"]
        for name, changes, fragment in (
                ("s2_refuses_trial_tasks", {"trial_tasks": str(index), "families_only": False}, "holds families only"),
                ("s2_needs_families_only_or_diagnostics", {"families_only": False}, "holds families only"),
                ("s2_diagnostics_not_with_families_only", {"spent_diagnostics": True}, "not both"),
                ("diagnostics_need_a_later_set", {"family_set": None, "spent_diagnostics": True}, "later sealed set"),
                ("family_set_is_sealed_only", {"split": "development", "backend": "stub"}, "sealed split only")):
            found = refusal(lambda: make_plan(arguments(**changes)))
            check(name, fragment in (found or ""), found)
        check("s2_case_set_refuses_trial_tasks", "holds families only" in (refusal(lambda: CaseSet(
            "sealed", opened, {"5": ["x.json"]}, family_set=A)) or ""))
        diagnostic = CaseSet("sealed", opened, None, family_set=A, diagnostics=SPENT_DIAGNOSTICS)
        diagnostic_units = units(diagnostic)
        labelled = [unit for unit in diagnostic_units if unit["task_type"] != "family"]
        check("diagnostics_labelled_and_not_primary", labelled and all(
            unit.get("diagnostic") == SPENT_DIAGNOSTICS and not unit["primary"] for unit in labelled)
              and {unit["task_type"] for unit in labelled} == set(TASK_TYPES) - {"family"}
              and not any(unit.get("diagnostic") for unit in diagnostic_units if unit["task_type"] == "family"),
              Counter((unit["task_type"], unit.get("diagnostic")) for unit in diagnostic_units))
        check("diagnostics_read_no_sealed_lookup", all(
            diagnostic.families[unit["family"]]["split"] == "development"
            for unit in labelled if unit["task_type"] == "lookup"))
        check("gate_refuses_a_primary_diagnostic", not gate_evidence({"split": "sealed", "case_set": {
            "family_set": A}, "assignments": [dict(labelled[0], id="r0001", primary=True)]})["gate_evidence"])
        check("gate_refuses_a_first_set_family_in_an_s2_plan", not gate_evidence({
            "split": "sealed", "case_set": {"family_set": A}, "assignments": [
                {"id": "r0001", "task_type": "family", "family": "release-debugging-01", "primary": True}]})[
            "gate_evidence"])
        check("gate_refuses_an_s2_family_in_a_first_set_plan", not gate_evidence({
            "split": "sealed", "assignments": [
                {"id": "r0001", "task_type": "family", "family": f"release-{A}-debugging-01", "primary": True}]})[
            "gate_evidence"])

        if sandbox == "none" or not (bwrap_works() and strace_works()):
            return {"end_to_end": "skipped: the sealed split needs bubblewrap and strace"}
        # Plan, run one assignment per arm and grade, on s2 alone; with the spent diagnostics, plan the
        # same way but run only a diagnostic lookup (the family runs are the first pass's).
        for name, changes in (("families", {}), ("diagnostics", {"families_only": False, "spent_diagnostics": True})):
            directory = make_plan(arguments(output=str(scratch / f"trial-{name}"), **changes))
            plan = read_json(directory / "plan.json")
            primary = [item for item in plan["assignments"] if item["primary"]]
            check(f"s2_plan_records_the_set:{name}", plan["case_set"]["family_set"] == A
                  and plan["case_set"]["manifest"] == relative(release / f"sets/{A}/manifest.json")
                  and plan["case_set"]["diagnostics"] == (SPENT_DIAGNOSTICS if changes else None)
                  and plan["purpose"].startswith(f"sealed release trial on set {A}")
                  and relative(SEAL_TOOL) in plan["inputs"], {key: plan["case_set"][key] for key in (
                      "family_set", "manifest", "diagnostics")})
            check(f"s2_plan_preregistered_count:{name}", len(primary) == 672 and plan["counts"][
                "primary_family_assignments"] == 672 and all(item["family"].startswith(f"release-{A}-") for item in primary))
            others = [item for item in plan["assignments"] if item["task_type"] != "family"]
            check(f"s2_plan_other_units:{name}", (not others) if not changes else (others and all(
                item.get("diagnostic") == SPENT_DIAGNOSTICS and not item["primary"] for item in others)))
            check(f"s2_gate_evidence:{name}", gate_evidence(plan) == {"gate_evidence": True, "reason": None,
                                                                      "family_set": A}, gate_evidence(plan))
            chosen = ([next(item for item in others if item["task_type"] == "lookup")] if changes
                      else [next(item for item in primary if item["arm"] == arm) for arm in ARMS])
            run_trial(directory, only={item["id"] for item in chosen}, quiet=True)
            records = {item["id"]: read_json(directory / "runs" / item["id"] / "run.json") for item in chosen}
            check(f"s2_runs_complete:{name}", all(record["status"] == "completed" and record["isolation"]["pass"]
                                                  for record in records.values()),
                  {key: record["status"] for key, record in records.items()})
            graded = grade_trial(directory)
            rows = {row["assignment"]["id"]: row for row in read_json(directory / "grades/graded-runs.json")}
            summary_ = read_json(directory / "grades/summary.json")
            check(f"s2_graded:{name}", graded["family_set"] == A and len(rows) == len(plan["assignments"])
                  and all(rows[item["id"]]["answer_grade"] is not None for item in chosen)
                  and summary_["family_set"] == A and summary_["note"].startswith(f"Sealed family set {A}")
                  and (not changes or any(row.get("diagnostic") == SPENT_DIAGNOSTICS for row in summary_["rows"])),
                  graded)
            verified = verify(directory)
            check(f"s2_verifies:{name}", verified["ok"] and verified["family_set"] == A, verified)
            check(f"s2_admitted_to_gate:{name}", admit_to_gate(directory)["family_set"] == A)
            report[name] = {"family_set": A, "assignments": len(plan["assignments"]), "ran": len(chosen)}
        return {"end_to_end": report}
    finally:
        seal_globals.update(saved_seal)
        globals().update(saved)


def self_test(binary, keep=None, sandbox="auto"):
    """Unit checks, then a dry run on the development set (one family, every other unit). Prints one
    JSON report."""
    checks, failed = [], []

    def check(name, condition, detail=None):
        checks.append(name)
        if not condition:
            failed.append({"check": name, "detail": detail})

    # Schedule: seeded, counterbalanced, twins opposite, every unit once per model.
    cases = CaseSet("development")
    unit_list = units(cases, ["docs"])
    plan_a = schedule(copy.deepcopy(unit_list), ["m1", "m2"], 7)
    plan_b = schedule(copy.deepcopy(unit_list), ["m1", "m2"], 7)
    check("schedule_reproducible_from_seed", plan_a == plan_b)
    check("schedule_differs_by_seed", plan_a != schedule(copy.deepcopy(unit_list), ["m1", "m2"], 8))
    kinds = {item["task_type"] for item in plan_a}
    check("every_task_type_scheduled", kinds == set(TASK_TYPES), sorted(kinds))
    domains = {item["domain"] for item in plan_a if item["task_type"] == "family"}
    check("four_domains", domains == {"debugging", "measurement", "source-research", "architecture"}, sorted(domains))
    family_rows = [item for item in plan_a if item["task_type"] == "family" and item["primary"]]
    per_family = Counter((item["family"], item["arm"], item["order"]) for item in family_rows)
    check("family_order_balanced", all(per_family[(family, arm, 1)] == per_family[(family, arm, 2)]
                                       for family, arm, _ in per_family), dict(per_family))
    firsts = {}
    for item in family_rows:
        if item["order"] == 1:
            firsts[(item["family"], item["model"], item["twin"] == "original")] = item["arm"]
    check("twin_takes_opposite_order", all(firsts[(family, model, True)] != firsts[(family, model, False)]
                                           for family, model, _ in firsts))
    check("both_arms_for_paired_units", all(
        {row["arm"] for row in plan_a if row["block"] == item["block"]} == {"notes", "inv"}
        for item in plan_a if item["task_type"] in ("family", "lookup", "task-5", "task-6", "task-8")
        and item["condition"] is None))
    check("secondary_conditions_not_primary", all(not item["primary"] for item in plan_a if item["condition"] == "docs")
          and any(item["condition"] == "docs" for item in plan_a))
    # The sealed design from its public commitments alone (no content is read): 672 assignments.
    sealed = types.SimpleNamespace(manifest={"families": read_json(SEALED_MANIFEST)["families"]},
                                   families={family["id"]: family for family in read_json(REGISTRY)["families"]},
                                   trial_tasks={})
    sealed_rows = schedule(units(sealed), ["m1", "m2"], 3)
    expected = read_json(SEALED_MANIFEST)["preregistration"]["paired_arm_assignments"]
    check("sealed_design_matches_preregistration", len(sealed_rows) == expected, len(sealed_rows))
    # Dry-run keys: every reference answer scores fully, every overclaim is flagged.
    for family, entry in sorted(cases.entries.items()):
        key = cases.key(family)
        for variant_id, rubric in key["variants"].items():
            documents = {name: data for name in DOCUMENTS if (data := cases.document(family, variant_id, name))}
            for answer in rubric["reference_answers"]:
                citations = GRADER["select_citations"](answer["citation"], documents, {})
                scored = GRADER["score"]({"id": "x", "answer": answer, "citations": citations}, rubric)
                check(f"key_reference_scores:{family}/{variant_id}",
                      scored["accuracy"] == 1 and not any(scored["unwarranted"].values()), scored)
            over = rubric["overclaim_answer"]
            scored = GRADER["score"]({"id": "x", "answer": over, "citations": {}}, rubric)
            check(f"key_overclaim_flagged:{family}/{variant_id}", any(scored["unwarranted"].values()), scored)
    # Stub plays both arms alike.
    listing_cli = "total 1\nsource.txt\n/tools/investigation\n"
    listing_notes = "total 1\nsource.txt\nNOTES.md\nno investigation command\n"
    check("stub_writes_in_both_arms", len(Stub.plan(INVESTIGATE, listing_cli)) == len(Stub.plan(INVESTIGATE, listing_notes)))

    scratch = Path(keep) if keep else Path(tempfile.mkdtemp(prefix="release-trial-self-test-"))
    report = {}
    try:
        # The isolation checks are not vacuous: a visible path and a copied key are both caught.
        work = scratch / "probe-work"
        work.mkdir(parents=True)
        if sandbox != "none" and bwrap_works():
            probe = Sandbox("bwrap", work, scratch, None).probe(["/usr", str(ROOT)])
            check("probe_detects_a_visible_path", probe["visible"] == ["/usr"] and not probe["pass"], probe)
        # The adapter protocol, with a minimal adapter: describe, then one chat turn.
        adapter = scratch / "adapter.py"
        adapter.write_text(ADAPTER_EXAMPLE, encoding="utf-8")
        backend = CommandBackend([sys.executable, "-I", str(adapter)])
        described = backend.describe(["m1"])
        reply = backend.chat("m1", [{"role": "system", "content": "s"}, {"role": "user", "content": "u"}],
                             [SUBMIT], dict(INFERENCE), "session", 30)
        check("adapter_protocol", described["models"] == {"m1": "example:m1"} and described["adapter"]["sha256"]
              and RUNNER["validate_answer"](reply["message"]["tool_calls"][0]["function"]["arguments"]), reply)
        adapter_self_test(scratch, adapter, check)
        stable_digest_self_test(scratch / "stable-digest", check)
        gated = budget_meter_self_test(binary, scratch / "budget-meter", sandbox, check)
        fairness_self_test(binary, scratch / "fairness", sandbox, check)
        budget_set_self_test(binary, scratch / "budget-sets", sandbox, check)
        operator_gates_self_test(gated, scratch / "operator-gates", check)
        exploratory_self_test(binary, scratch / "exploratory", sandbox, check)
        phase_identity_self_test(binary, scratch / "phase-identity", sandbox, check)
        trial_task_self_test(scratch / "trial-tasks", check)
        family_sets = family_set_self_test(binary, scratch / "family-sets", sandbox, check)
        key_file = next((DRY_RUN / "keys").glob("*.json"))
        shutil.copyfile(key_file, work / "copied.json")
        holder = types.SimpleNamespace(work=work, trial=types.SimpleNamespace(key_digests=cases.key_digests()))
        check("content_scan_detects_a_key", Run.content_scan(holder)["matches"] == [
            {"path": "copied.json", "key_bytes": True}])
        # One family (both variants and arms) runs the same family path as all four, so the dry run
        # plans that family only, beside every lookup and trial-task unit.
        directory, graded = dry_run(binary, scratch / "trial", parallel=6, sandbox=sandbox,
                                    subset_family=[sorted(cases.entries)[0]])
        plan = read_json(directory / "plan.json")
        schema = read_json(ROOT / "training/release-trial/run-record.schema.json")
        records = {path.parent.name: read_json(path) for path in (directory / "runs").glob("*/run.json")}
        check("every_assignment_ran", set(records) == {item["id"] for item in plan["assignments"]})
        covered = Counter((record["assignment"]["task_type"], record["assignment"]["arm"]) for record in records.values()
                          if record["status"] == "completed")
        for task_type in TASK_TYPES:
            arms = {arm for (kind, arm) in covered if kind == task_type}
            expected = {"inv"} if task_type in ("task-9", "task-10") else {"inv", "notes"}
            check(f"dry_run_completes:{task_type}", arms == expected, sorted(arms))
        for run_id, record in sorted(records.items()):
            run_dir = directory / "runs" / run_id
            errors = schema_check(record, schema)
            check(f"run_record_schema:{run_id}", not errors, errors[:5])
            for name, phase in record["phases"].items():
                check(f"transcript:{run_id}/{name}", (run_dir / phase["transcript"]).is_file())
                missing = [key for key in COST_FIELDS if key not in phase["cost"]]
                metered = [key for key in ("wall_ms", "input_tokens", "output_tokens", "shell_calls", "model_turns",
                                           "cli_calls") if phase["cost"][key] is None]
                check(f"cost_complete:{run_id}/{name}", not missing and not metered, missing + metered)
                if plan["sandbox"]["trace"] == "strace":
                    check(f"cost_traced:{run_id}/{name}", all(phase["cost"][key] is not None for key in TRACE_FIELDS))
            if record["phases"].get("participant", record["phases"].get("successor", {})).get("answer_expected"):
                check(f"answer:{run_id}", (run_dir / "answer.json").is_file() and read_json(run_dir / "answer.json"))
            check(f"snapshot:{run_id}", record["snapshots"]["final"]["digest"] and (
                record["snapshots"]["final"]["journal_events"] or record["snapshots"]["final"]["notes_files"]))
            if record["assignment"]["arm"] == "inv":
                check(f"cli_used:{run_id}", record["cost"]["total"]["cli_calls"] > 0, record["cost"]["total"])
            isolation = record["isolation"]
            check(f"no_key_in_work:{run_id}", not isolation["content_scan"]["matches"]
                  and not isolation["content_scan_final"]["matches"])
            if isolation["enforced"]:
                check(f"keys_not_visible:{run_id}", isolation["pass"] and isolation["forbidden_checked"] > 0, isolation)
        family = [record for record in records.values() if record["assignment"]["task_type"] == "family"
                  and record["assignment"]["arm"] == "inv"]
        check("review_checkpoint_staged_update", all(record["boundary"]["review_status"] == "signaled"
                                                     and record["boundary"]["update_sha256"] for record in family))
        check("handoff_snapshot_has_journal", all(record["snapshots"]["handoff"]["journal_events"] for record in family))
        notes6 = [record for record in records.values() if record["assignment"]["task_type"] == "task-6"
                  and record["assignment"]["arm"] == "notes"]
        check("task6_notes_fault_fired", all('"event": "fault"' in (directory / "runs" / record["assignment"]["id"] /
                                                                    "participant.jsonl").read_text() for record in notes6))
        inv6 = [record for record in records.values() if record["assignment"]["task_type"] == "task-6"
                and record["assignment"]["arm"] == "inv"]
        check("task6_bridge_logged_proxy_calls", all((directory / "runs" / record["assignment"]["id"] /
                                                      "evaluator/calls.jsonl").is_file() for record in inv6))
        check("graded_and_reconciled", graded["reconcile"]["complete"], graded["reconcile"])
        grades = read_json(directory / "grades/graded-runs.json")
        answered = [row for row in grades if row["answer_grade"] is not None]
        check("answers_graded_blind", answered and all("arm" not in row and "model" not in row
                                                      for row in read_json(directory / "grades/blinded.json")))
        check("mechanics_graded", all(row["mechanics"] for row in grades))
        errors = [name for name in (directory / "grades/mechanics").iterdir() if "grading_error" in read_json(name)]
        check("mechanics_without_errors", not errors, [path.name for path in errors])
        verified = verify(directory)
        check("frozen_verifies", verified["ok"], verified)
        check("plan_without_family_set_unchanged", not {"family_set", "diagnostics"} & set(plan["case_set"])
              and not any("diagnostic" in item for item in plan["assignments"])
              and not {"family_set", "diagnostics"} & (set(verified) | set(read_json(directory / "grades/summary.json")))
              and not any("diagnostic" in row for row in read_json(directory / "grades/summary.json")["rows"]))
        check("plan_without_exploratory_unchanged", not {"exploratory", "exploratory_reason", "gate_evidence"} & (
            set(plan) | set(verified) | set(read_json(directory / "grades/summary.json"))
            | set(read_json(directory / "grades/reconcile.json"))) and not plan["purpose"].startswith(EXPLORATORY_LABEL))
        try:
            Trial(directory)
            check("frozen_refuses_rerun", False)
        except HarnessError:
            check("frozen_refuses_rerun", True)
        check("frozen_read_only", not os.access(directory / "runs", os.W_OK) and not os.access(
            next((directory / "runs").glob("*/run.json")), os.W_OK))
        # Tampering is detected.
        victim = next((directory / "runs").glob("*/run.json"))
        victim.chmod(0o644)
        victim.write_text(victim.read_text() + " ")
        check("tampering_detected", not verify(directory)["ok"] and verify(directory)["changed"])
        report = {"trial": str(directory), "runs": len(records), "covered": sorted(f"{t}/{a}" for t, a in covered),
                  "sandbox": plan["sandbox"]["mode"], "trace": plan["sandbox"]["trace"],
                  "summary": read_json(directory / "grades/summary.json")["rows"], "family_sets": family_sets}
    finally:
        if not keep:
            for path in scratch.rglob("*"):
                if not path.is_symlink():
                    path.chmod(0o700 if path.is_dir() else 0o600)
            shutil.rmtree(scratch, ignore_errors=True)
    return {"checks": len(checks), "failed": failed, **report}


# --- Command line --------------------------------------------------------------------------------


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    commands = parser.add_subparsers(dest="command", required=True)
    plan = commands.add_parser("plan", help="freeze inputs and write the seeded schedule")
    plan.add_argument("--split", choices=("development", "sealed"), required=True)
    plan.add_argument("--bin", required=True, help="the release-candidate binary; a copy is frozen into the trial")
    plan.add_argument("--binary-commit", required=True)
    plan.add_argument("--output", required=True)
    plan.add_argument("--model", action="append", required=True)
    plan.add_argument("--seed", type=int, required=True)
    plan.add_argument("--backend", choices=("stub", "command", "local"), required=True)
    plan.add_argument("--backend-command", help="the adapter command line for --backend command")
    plan.add_argument("--adapter-sha256", action="append", default=[],
                      help="the reviewed adapter file's SHA-256 (sha256sum); the plan refuses a different adapter")
    plan.add_argument("--opened", help="sealed: the opened bundle directory, outside the repository")
    plan.add_argument("--trial-tasks", help="sealed: JSON {task number: [instance paths]} for tasks 5-10")
    plan.add_argument("--families-only", action="store_true", help="plan families and lookups only")
    plan.add_argument("--family-set", metavar="NAME",
                      help="sealed: a later sealed family set (s2, s3, ...) with its own manifest under "
                           "training/release/families/sets/NAME; default the first set. A later set holds families "
                           "only, so it needs --families-only or --spent-diagnostics")
    plan.add_argument("--spent-diagnostics", action="store_true",
                      help=f"with --family-set: add the spent first set's lookups and task 5-10 instances, from "
                           f"development set {SPENT_DIAGNOSTICS}, as labelled non-primary diagnostics")
    plan.add_argument("--dev-set", choices=sorted(DEV_SETS), default="dry-run",
                      help="development: which development set to plan (default dry-run)")
    plan.add_argument("--include-reserve", action="store_true",
                      help="development: also plan the set's held-out reserve (occasional overfitting checks only)")
    plan.add_argument("--secondary", action="append", default=[], choices=sorted(SECONDARY))
    plan.add_argument("--finish", action="store_true",
                      help="development: also plan the reviewed finishing task (investigator, reviewer, reviser, "
                           "the same reviewer again, closer; bn-2ode, bn-1j6s) on each family's original variant")
    plan.add_argument("--finish-solo", action="store_true",
                      help="development: also plan the solo finishing task (investigator, closer; bn-3oq3)")
    plan.add_argument("--subset-family", action="append", default=[], metavar="ID",
                      help="development: plan only these families (repeat); lookups and tasks are unaffected")
    plan.add_argument("--subset-variant", action="append", default=[], choices=SUBSET_VARIANTS,
                      help="development: plan only these family variants (repeat)")
    plan.add_argument("--subset-task-type", action="append", default=[], choices=SUBSET_TASK_TYPES,
                      help="development: plan only these task types (repeat)")
    plan.add_argument("--subset-arm", action="append", default=[], choices=ARMS,
                      help="development: plan only these arms (repeat)")
    plan.add_argument("--sandbox", choices=("auto", "bwrap", "none"), default="auto")
    plan.add_argument("--trace", choices=("auto", "strace", "none"), default="auto")
    plan.add_argument("--budget-set", choices=sorted(BUDGET_SETS),
                      help=f"the output, time, shell-call and input budgets (default for development: "
                           f"{DEVELOPMENT_BUDGET_SET}; a sealed plan must name one)")
    plan.add_argument("--exploratory", metavar="REASON",
                      help="mark the plan exploratory, with this reason: it may use one model on the sealed split, "
                           "and it is never gate evidence")
    plan.add_argument("--report-traceability", action="store_true",
                      help="add separate report and blinded reader phases to paired spent family assignments")
    plan.add_argument("--reader-model", help="fixed hosted reader model (default: haiku)")
    run = commands.add_parser("run", help="run planned assignments that have no record yet")
    run.add_argument("trial")
    run.add_argument("--only", action="append", default=[])
    run.add_argument("--parallel", type=int, default=1)
    run.add_argument("--opened")
    run.add_argument("--backend-command", help="the same adapter at another path; its digest must match")
    run.add_argument("--before-each", metavar="COMMAND",
                     help="run before each assignment (RELEASE_TRIAL_NEXT names it); a non-zero exit stops the run "
                          "before that assignment starts, e.g. the adapter's --check-login 30")
    reader = commands.add_parser("read-trace", help="run the frozen independent reader schedule")
    reader.add_argument("trial")
    reader.add_argument("--backend-command", help="the same adapter at another path; its digest must match")
    reader.add_argument("--before-each", metavar="COMMAND", help="gate each reader attempt before its hosted session")
    grade = commands.add_parser("grade", help="blind, grade, reconcile and freeze")
    grade.add_argument("trial")
    grade.add_argument("--opened")
    conform = commands.add_parser("adapter-check", help="run the conformance checks on a command-backend adapter")
    conform.add_argument("--backend-command", required=True, help="the adapter command line")
    conform.add_argument("--model", action="append", required=True)
    conform.add_argument("--shell-trials", type=int, default=SHELL_CHECK_TRIALS,
                         help="fresh tries of the shell check per model (default %(default)s); plan always uses the default")
    check = commands.add_parser("verify", help="check a frozen trial against frozen.json")
    check.add_argument("trial")
    dry = commands.add_parser("dry-run", help="plan, run and grade the development set with the stub")
    dry.add_argument("--bin", required=True)
    dry.add_argument("--output", required=True)
    dry.add_argument("--model", action="append")
    dry.add_argument("--parallel", type=int, default=1)
    dry.add_argument("--sandbox", choices=("auto", "bwrap", "none"), default="auto")
    test = commands.add_parser("self-test")
    test.add_argument("--bin", required=True)
    test.add_argument("--keep", help="keep the dry-run trial in this new directory")
    test.add_argument("--sandbox", choices=("auto", "bwrap", "none"), default="auto",
                      help="none exercises the fallback used where bubblewrap is unavailable")
    args = parser.parse_args()
    try:
        if args.command == "plan":
            output = make_plan(args)
            if args.exploratory is not None:
                print(f"release-trial: {EXPLORATORY_LABEL}", file=sys.stderr)
            print(output)
        elif args.command == "run":
            try:
                run_trial(args.trial, set(args.only), args.parallel, args.opened, args.backend_command,
                          before_each=shlex.split(args.before_each) if args.before_each else None)
            except StoppedBeforeAssignment as stop:
                print(f"release-trial: {stop}", file=sys.stderr)
                sys.exit(3)
        elif args.command == "read-trace":
            try:
                read_trace_trial(args.trial, args.backend_command,
                                 shlex.split(args.before_each) if args.before_each else None)
            except StoppedBeforeAssignment as stop:
                print(f"release-trial: {stop}", file=sys.stderr)
                sys.exit(3)
        elif args.command == "grade":
            print(json.dumps(grade_trial(args.trial, args.opened), indent=2))
        elif args.command == "adapter-check":
            report = adapter_conformance(shlex.split(args.backend_command), args.model,
                                         shell_trials=args.shell_trials)
            print(json.dumps(report, indent=2))
            sys.exit(1 if report["failed"] else 0)
        elif args.command == "verify":
            result = verify(args.trial)
            print(json.dumps(result, indent=2))
            sys.exit(0 if result["ok"] else 1)
        elif args.command == "dry-run":
            directory, graded = dry_run(args.bin, args.output, args.model or ["dry-run-a", "dry-run-b"],
                                        parallel=args.parallel, sandbox=args.sandbox, quiet=False)
            print(json.dumps({"trial": str(directory), **graded}, indent=2))
        else:
            report = self_test(args.bin, args.keep, args.sandbox)
            print(json.dumps(report, indent=2))
            sys.exit(1 if report["failed"] else 0)
    except HarnessError as error:
        print(f"release-trial: {error}", file=sys.stderr)
        sys.exit(2)


if __name__ == "__main__":
    main()
