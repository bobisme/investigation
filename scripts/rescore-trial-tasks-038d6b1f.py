#!/usr/bin/env python3
"""Read-only re-score of trial 038d6b1f's task-5/6/7 answers against each instance's own key (bn-2lm8).

The trial's grade keyed these rubrics by task ID and variant only, so every instance was scored
against one family's key. This reads the frozen trial (plan, blinded answers, assignment map, old
grades) and the byte-identical spent copies of the task keys (release-tN-0k = spent-038d6b1f-tN-0k),
and prints corrected and published accuracy per task row. It writes nothing.
"""
import collections
import json
import runpy
import sys

ROOT = "/home/bob/src/investigation"
G = runpy.run_path(f"{ROOT}/scripts/grade-a-gate.py")
KEYS = f"{ROOT}/training/release-trial/spent-038d6b1f/trial-tasks/keys"
T = sys.argv[1]

plan = json.load(open(f"{T}/plan.json"))
blinded = {r["id"]: r for r in json.load(open(f"{T}/grades/blinded.json"))}
mapping = json.load(open(f"{T}/grades/assignment-map.json"))
by_run = {v: k for k, v in mapping.items()}
old = {x["id"]: x for x in json.load(open(f"{T}/grades/answer-grades.json"))}
agg = collections.defaultdict(lambda: [0.0, 0, 0.0])
for a in plan["assignments"]:
    if a["task_type"] not in ("task-5", "task-6", "task-7"):
        continue
    response = by_run.get(a["id"])
    if response is None or response not in blinded:
        continue
    spent = a["family"].replace("release-", "spent-038d6b1f-")
    key = json.load(open(f"{KEYS}/{spent}.json"))["variants"][a["variant"]]
    new = G["score"](blinded[response], key)["accuracy"]
    row = (a["task_type"], a.get("stage") or "", a.get("condition") or "", a["arm"])
    agg[row][0] += new
    agg[row][1] += 1
    agg[row][2] += old[response]["accuracy"]
print("| Task | Stage | Condition | Arm | n | Corrected | Published |")
print("|---|---|---|---|---|---|---|")
for row in sorted(agg):
    s, n, o = agg[row]
    print(f"| {row[0]} | {row[1] or '—'} | {row[2] or '—'} | {row[3]} | {n} | {100 * s / n:.1f}% | {100 * o / n:.1f}% |")
