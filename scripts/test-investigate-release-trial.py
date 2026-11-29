#!/usr/bin/env python3
"""Tests for scripts/investigate-release-trial.py (bn-jua2) on a small synthetic trial.

    test-investigate-release-trial.py

Covers: the budget a stopped phase reached; CLI help reads, error codes, retries and repeated calls
from a transcript and call log; turn classes; the update retained in a case store and demoted in
handoff notes; the citation anchor and gated answers; the descriptive paired effect with and without
exhausted cells (variant and model averaging, equal domain weight); and that the script leaves the
trial byte-for-byte and mode-for-mode unchanged and refuses an output path inside it.
Run by crates/investigation-cli/tests/release_trial_investigation.rs.
"""

import hashlib
import json
from pathlib import Path
import runpy
import shutil
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
SCRIPT = ROOT / "scripts/investigate-release-trial.py"
S = runpy.run_path(str(SCRIPT))
ITEMS = S["ITEMS"]
BUDGETS = {"investigator": {"input_tokens": 1000, "output_tokens": 500, "seconds": 60, "tool_calls": 10},
           "successor": {"input_tokens": 800, "output_tokens": 300, "seconds": 30, "tool_calls": 5}}
UPDATE_SHA = "ab" * 32


def grade(correct, flagged=()):
    return {"accuracy": correct / 5, "correct": {item: index < correct for index, item in enumerate(ITEMS)},
            "unwarranted": {"old_cause": "old_cause" in flagged, "big_number_9": "big_number_9" in flagged},
            "missed_warranted": 5 - correct, "false_promotion_rate": len(flagged) / 2}


def model_event(content, command=None, out=50, submit=None):
    calls = []
    if command is not None:
        calls.append({"function": {"name": "shell", "arguments": {"command": command}}})
    if submit is not None:
        calls.append({"function": {"name": "submit_answer", "arguments": submit}})
    return {"event": "model", "response": {"message": {"role": "assistant", "content": content, "tool_calls": calls},
                                           "eval_count": out, "prompt_eval_count": 10, "host_usage": []}}


def shell_event(command, output, exit_code=0):
    return {"event": "shell", "command": command, "output": output, "exit": exit_code, "bytes": len(output)}


def finished(status, out, wall_ms, turns, shells):
    return {"event": "finished", "status": status, "elapsed_ms": wall_ms,
            "counters": {"output_tokens": out, "uncached_input_tokens": 100, "model_turns": turns,
                         "shell_calls": shells}}


def write_run(trial, run_id, assignment, status, investigator, successor, calls=(), answer=None, notes=None,
              retained=False, boundary=None):
    run_dir = trial / "runs" / run_id
    run_dir.mkdir(parents=True)
    phases = {}
    for name, events in (("investigator", investigator), ("successor", successor)):
        (run_dir / f"{name}.jsonl").write_text("".join(json.dumps(event) + "\n" for event in events))
        end = events[-1]
        counters = end["counters"]
        phases[name] = {"status": end["status"], "interruption": "marker" if name == "investigator" else "submitted",
                        "transcript": f"{name}.jsonl",
                        "cost": {"wall_ms": end["elapsed_ms"], "output_tokens": counters["output_tokens"],
                                 "uncached_input_tokens": 100, "cached_input_tokens_reported": 0,
                                 "model_turns": counters["model_turns"], "shell_calls": counters["shell_calls"],
                                 "shell_output_bytes": 0, "discovery_calls": 0, "discovery_bytes": 0,
                                 "evidence_bytes": 0, "cli_calls": 0}}
    (run_dir / "calls.jsonl").write_text("".join(json.dumps(call) + "\n" for call in calls))
    if answer is not None:
        (run_dir / "answer.json").write_text(json.dumps(answer))
    handoff = run_dir / "handoff"
    handoff.mkdir()
    names = []
    for name, text in (notes or {}).items():
        (handoff / name).write_text(text)
        names.append(name)
    if retained is not None and assignment["arm"] == "inv":
        blobs = handoff / "casework/state/blobs/sha256/ab"
        blobs.mkdir(parents=True)
        if retained:
            (blobs / UPDATE_SHA).write_text("update bytes")
    run = {"assignment": assignment, "status": status, "phases": phases,
           "boundary": dict({"review_status": "signaled", "update_sha256": UPDATE_SHA,
                             "pre_update_operations": {}, "handoff_operations": {}}, **(boundary or {})),
           "snapshots": {"handoff": {"notes_files": names}}}
    (run_dir / "run.json").write_text(json.dumps(run))


def plain_phase(status="completed", out=100, wall=1000):
    return [model_event("read", "cat /work/source.txt"), shell_event("cat /work/source.txt", "evidence"),
            finished(status, out, wall, 1, 1)]


def assignment(run_id, family, domain, variant, model, arm):
    return {"id": run_id, "family": family, "domain": domain, "variant": variant, "twin": variant,
            "model": model, "arm": arm, "primary": True, "task_type": "family"}


def build(root):
    """Two domains, one family each, one variant, two models: eight runs. Model m1's CLI run in
    family f1 exhausts its output budget after a positional ingest error and a retry."""
    trial = root / "trial"
    (trial / "grades").mkdir(parents=True)
    (trial / "plan.json").write_text(json.dumps({"budgets": BUDGETS}))
    rows = []
    scores = {("f1", "m1", "notes"): 5, ("f1", "m1", "inv"): 3, ("f1", "m2", "notes"): 4, ("f1", "m2", "inv"): 4,
              ("f2", "m1", "notes"): 5, ("f2", "m1", "inv"): 4, ("f2", "m2", "notes"): 2, ("f2", "m2", "inv"): 5}
    number = 0
    for family, domain in (("f1", "d1"), ("f2", "d2")):
        for model in ("m1", "m2"):
            for arm in ("notes", "inv"):
                number += 1
                run_id = f"r{number:04d}"
                found = assignment(run_id, family, domain, "original", model, arm)
                status = "completed"
                investigator, calls, notes, retained = plain_phase(), [], {"NOTES.md": "plain notes"}, None
                answer = {"answer": "the new cause", "citation": "update.txt line 2", "limitation": "small",
                          "next": "rerun"}
                flagged = ()
                if (family, model, arm) == ("f1", "m1", "inv"):
                    status = "budget_exhausted"
                    bad = '{"ok":false,"error":{"code":"INVALID_INPUT","message":"error: unexpected argument found"}}'
                    investigator = [
                        model_event("help", "/tools/investigation ingest --help", out=150),
                        shell_event("/tools/investigation ingest --help", "Usage: investigation ingest --input"),
                        model_event("try", "/tools/investigation ingest ./update.txt", out=150),
                        shell_event("/tools/investigation ingest ./update.txt", bad, 2),
                        model_event("retry", "/tools/investigation ingest --input ./update.txt", out=150),
                        shell_event("/tools/investigation ingest --input ./update.txt", bad, 2),
                        model_event("notes", "cat > NOTES.md <<'EOF'\nx\nEOF", out=100),
                        shell_event("cat > NOTES.md <<'EOF'\nx\nEOF", ""),
                        finished("budget_exhausted", 550, 50000, 4, 4)]
                    calls = [
                        {"argv": ["investigation", "ingest", "--help"], "phase": "investigator", "shell_call": 1,
                         "stdout_bytes": 900},
                        {"argv": ["investigation", "ingest", "./update.txt"], "phase": "investigator",
                         "shell_call": 2, "stdout_bytes": 80},
                        {"argv": ["investigation", "ingest", "--input", "./update.txt"], "phase": "investigator",
                         "shell_call": 3, "stdout_bytes": 80},
                        {"argv": ["investigation", "ingest", "--help"], "phase": "investigator", "shell_call": 3,
                         "stdout_bytes": 900},
                        {"file": "update.txt", "bytes": 40, "phase": "successor", "shell_call": 1, "via": "trace"}]
                    notes = {"NOTES.md": "update.txt is UNVERIFIED and not ingested into the case."}
                    retained = False
                    answer = {"answer": "the old cause holds", "citation": "source.txt line 3",
                              "limitation": "update.txt is unverified", "next": "verify update.txt provenance"}
                    flagged = ("old_cause",)
                elif arm == "inv":
                    retained = True
                write_run(trial, run_id, found, status, investigator, plain_phase(), calls, answer, notes, retained)
                rows.append({"assignment": found, "status": status,
                             "answer_grade": grade(scores[(family, model, arm)], flagged)})
    (trial / "grades/graded-runs.json").write_text(json.dumps(rows))
    return trial


def features_of(trial):
    features, budgets = S["load"](trial)
    return {feature["id"]: feature for feature in features}, features, budgets


def with_trial(test):
    def run():
        root = Path(tempfile.mkdtemp(prefix="investigate-trial-"))
        try:
            test(build(root))
        finally:
            shutil.rmtree(root)
    run.__name__ = test.__name__
    return run


@with_trial
def test_limit_and_exhaustion(trial):
    by_id, features, budgets = features_of(trial)
    phase = by_id["r0002"]["phases"]["investigator"]
    assert phase["status"] == "budget_exhausted" and phase["limit"] == ["output_tokens"], phase["limit"]
    report = S["investigate"](features, budgets)
    summary = report["exhausted"]["summary"]
    assert summary["runs"] == 1 and summary["by_limit"] == {"output_tokens": 1}, summary
    assert summary["by_model_arm_phase"] == {"m1 inv investigator": 1}
    row = report["exhausted"]["runs"][0]
    assert row["match_id"] == "r0001" and row["match_accuracy"] == 1.0, row


@with_trial
def test_cli_help_errors_and_retries(trial):
    check_old_and_new_command_names_count_alike()
    by_id, _, _ = features_of(trial)
    phase = by_id["r0002"]["phases"]["investigator"]
    assert phase["cli_calls"] == 4 and phase["help_calls"] == 2 and phase["help_bytes"] == 1800, phase
    assert phase["error_codes"] == {"INVALID_INPUT": 2} and phase["error_shells"] == 2, phase["error_codes"]
    assert phase["retries"] == 1, phase["retries"]  # the first failed ingest is retried, the second is not
    assert phase["repeated_cli"] == 1 and phase["repeated_cli_bytes"] == 900
    assert phase["ingest_calls"] == 2 and phase["ingest_positional"] == 1
    classes = phase["turn_classes"]
    assert classes["cli help/schema/docs"]["turns"] == 1 and classes["cli retain source"]["turns"] == 2, classes
    assert classes["file write"]["output_tokens"] == 100, classes
    assert by_id["r0002"]["phases"]["successor"]["files_read"] == ["update.txt"]


@with_trial
def test_retention_demotion_anchor_and_gating(trial):
    by_id, features, budgets = features_of(trial)
    stuck, kept = by_id["r0002"], by_id["r0004"]
    assert stuck["handoff"]["case_store"] and stuck["handoff"]["update_retained"] is False
    assert stuck["handoff"]["update_demoted"] and stuck["handoff"]["notes_update_not_retained"]
    assert kept["handoff"]["update_retained"] is True and not kept["handoff"]["update_demoted"]
    assert by_id["r0001"]["handoff"]["case_store"] is False and by_id["r0001"]["handoff"]["update_retained"] is None
    assert stuck["anchor"] == "source.txt" and stuck["gated"] and stuck["update_doubted"]
    assert kept["anchor"] == "update.txt" and not kept["gated"]
    report = S["investigate"](features, budgets)
    demotion = report["demotion"]
    assert demotion["m1 | inv demotes | notes neutral"]["cells"] == 1
    assert abs(demotion["m1 | inv demotes | notes neutral"]["sum d"] + 0.4) < 1e-9
    flagged = report["false_promotions"]["m1 inv"]
    assert flagged["runs_flagged"] == 1 and flagged["by_update_demoted"] == {"True": 1}, flagged


@with_trial
def test_effect_with_and_without_exhausted_cells(trial):
    _, features, budgets = features_of(trial)
    splits = S["investigate"](features, budgets)["effect_splits"]
    # m1: d1 cell -0.4 (exhausted), d2 cell -0.2. Domain-weighted: (-0.4 + -0.2) / 2.
    assert abs(splits["m1"]["all"]["estimate"] + 0.3) < 1e-9, splits["m1"]["all"]
    excluded = splits["m1"]["excluding cells whose inv run exhausted a budget"]
    assert abs(excluded["estimate"] + 0.2) < 1e-9 and excluded["families"] == 1, excluded
    assert abs(splits["m1"]["cell_sum_of_d_exhausted"] + 0.4) < 1e-9
    # m2: d1 0.0, d2 +0.6.
    assert abs(splits["m2"]["all"]["estimate"] - 0.3) < 1e-9
    items = S["investigate"](features, budgets)["items"]
    assert items["m1 inv-notes"]["items_total"] == -3, items["m1 inv-notes"]


def tree_state(root):
    state = {}
    for path in sorted(root.rglob("*")):
        info = path.lstat()
        content = hashlib.sha256(path.read_bytes()).hexdigest() if path.is_file() else None
        state[str(path.relative_to(root))] = (info.st_mode, info.st_mtime_ns, content)
    return state


def test_read_only_and_outputs_outside():
    root = Path(tempfile.mkdtemp(prefix="investigate-trial-"))
    try:
        trial = build(root)
        for path in [trial, *trial.rglob("*")]:
            path.chmod(path.stat().st_mode & ~0o222)  # frozen trials are read-only
        before = tree_state(trial)
        output, markdown = root / "report.json", root / "report.md"
        done = subprocess.run([sys.executable, "-B", str(SCRIPT), str(trial), "--output", str(output),
                               "--markdown", str(markdown)], capture_output=True, text=True)
        assert done.returncode == 0, done.stderr
        report = json.loads(output.read_text())
        assert report["primary_runs"] == 8 and report["verify"]["ok"] is False
        assert "Budget exhaustion" in markdown.read_text()
        inside = subprocess.run([sys.executable, "-B", str(SCRIPT), str(trial), "--no-verify", "--output",
                                 str(trial / "report.json")], capture_output=True, text=True)
        assert inside.returncode == 2 and "outside the frozen trial" in inside.stderr, inside.stderr
        assert tree_state(trial) == before
    finally:
        for path in [root, *root.rglob("*")]:
            path.chmod(path.stat().st_mode | 0o200)
        shutil.rmtree(root)


def check_old_and_new_command_names_count_alike():
    """bn-3dri renamed commands; a trial of either tree gets the same help, retain and ingest counts."""
    pairs = [
        (["ingest", "--input", "m.json"], ["source", "ingest", "--input", "m.json"]),
        (["ingest", "./update.txt"], ["source", "ingest", "./update.txt"]),
        (["source", "add", "./update.txt"], ["--workspace", "w", "source", "add", "./update.txt"]),
        (["evidence", "read", "art-1", "--whole"], ["source", "read", "src-1", "--whole"]),
        (["guide", "stalled"], ["method", "show", "stalled"]),
        (["tldr"], ["docs", "tldr"]),
        (["frontier"], ["gaps", "list"]),
        (["blindspots"], ["--case", "c", "gaps", "audit"]),
        (["check"], ["workspace", "check"]),
        (["observe", "t", "--source", "s"], ["observation", "add", "t", "--source", "s"]),
    ]
    for old, new in pairs:
        old, new = ["investigation", *old], ["investigation", *new]
        assert S["legacy_subcommand"](old) == S["legacy_subcommand"](new), (old, new)
        assert S["is_help"](old) == S["is_help"](new), (old, new)
    for argv in (["source", "read", "src-1"], ["source", "list"], ["source", "withdraw", "src-1"], ["case", "list"]):
        assert S["legacy_subcommand"](["investigation", *argv]) not in ("ingest", "source"), argv
    calls = [{"argv": ["investigation", *argv], "phase": "investigator", "shell_call": number}
             for number, argv in enumerate([["source", "add", "u.txt"], ["source", "read", "src-1"],
                                            ["source", "list"], ["source", "withdraw", "src-1"],
                                            ["source", "ingest", "--input", "m.json"]], start=1)]
    phase = S["phase_features"]([], calls, "investigator", {})
    assert phase["retain_calls"] == 2 and phase["source_add_calls"] == 1 and phase["ingest_calls"] == 1, phase
    assert S["turn_class"]("/tools/investigation method show stalled") == "cli help/schema/docs"
    assert S["turn_class"]("/tools/investigation docs tldr") == S["turn_class"]("/tools/investigation tldr")
    assert S["turn_class"]("/tools/investigation hypothesis add 'x'") == "cli write"
    assert S["turn_class"]("/tools/investigation source read src-1") == "cli read"


TESTS = (test_limit_and_exhaustion, test_cli_help_errors_and_retries, test_retention_demotion_anchor_and_gating,
         test_effect_with_and_without_exhausted_cells, test_read_only_and_outputs_outside)


def main():
    failed = []
    for case in TESTS:
        try:
            case()
            print(f"ok    {case.__name__}")
        except Exception as error:  # noqa: BLE001 - report every failing case
            failed.append(case.__name__)
            print(f"FAIL  {case.__name__}: {type(error).__name__}: {error}")
    print(f"{len(TESTS) - len(failed)} of {len(TESTS)} investigation tests passed.")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
