"""Replay only the frozen bn-6yda development pilot. Print counts, never write scores or invoke readers."""

import argparse
import hashlib
import json
from pathlib import Path
import runpy
import shutil
import tempfile


HERE = Path(__file__).resolve().parent
TRIAL = runpy.run_path(str(HERE / "release-trial.py"))
REPORT = runpy.run_path(str(HERE / "trace_report.py"))
FROZEN = "332fd4496d6681af230658b5f1ce5332576735e18b3f542c052b5257842eed8b"


def verify(directory):
    check = TRIAL["verify"](directory)
    if not check["ok"] or check["digest"] != FROZEN:
        raise ValueError("expected the unmodified bn-6yda development pilot")


def facts(grade):
    # Byte offsets change under relabelling. Compare ordered claims, source
    # resolution, quoted strings, grade and attachment using one fixed parser.
    fields = ("claim_id", "document", "start_line", "end_line", "quotes", "valid", "reason")
    return ([c["id"] for c in grade["claims"]],
            [[c[k] for k in fields] for c in grade["citations"]],
            grade["coverage"], grade["accuracy"],
            [(m["id"], m["claim_id"]) for m in grade["overclaims"]["matches"]])


def replay(directory, plan, cases, assignment):
    run = directory / "runs" / assignment["id"]
    trace = json.loads((run / "run.json").read_bytes())["traceability"]
    report = trace["report"]
    raw = (run / report["path"]).read_bytes()
    if hashlib.sha256(raw).hexdigest() != report["sha256"]:
        raise ValueError(f"unexpected report bytes in {run.name}")
    docs = TRIAL["TRACE"]["verified_documents"](plan["traceability"], cases, assignment, TRIAL["DOCUMENTS"])
    with tempfile.TemporaryDirectory() as tmp:
        copy = Path(tmp) / "work"
        shutil.copytree(run / trace["report_phase"]["work"], copy, symlinks=True)
        aliases = REPORT["source_aliases"](copy, docs)
    key = cases.key(assignment["family"])

    def grade(data):
        return REPORT["grade_report"](data, docs, aliases, key, assignment["variant"])

    before = grade(raw)
    blinded, log = REPORT["blind_report"](raw, docs, aliases)
    if blinded is not None and facts(before) != facts(grade(blinded)):
        raise ValueError(f"changed claims or citation facts in {run.name}")
    return {"id": run.name, "model": assignment["model"], "arm": assignment["arm"], "block": assignment["block"],
            "frozen": trace["blinding"]["status"] == "ok", "replay": blinded is not None,
            "reason": log["reason"], "markers": sorted({m["kind"] for m in log["remaining_markers"]}),
            "claims": len(before["claims"]), "citations": len(before["citations"]),
            "invalid": sum(not c["valid"] for c in before["citations"]), "parser_difference": facts(trace) != facts(before)}


def main():
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("trial", type=Path)
    directory = parser.parse_args().trial
    verify(directory)
    plan = json.loads((directory / "plan.json").read_bytes())
    cases = TRIAL["CaseSet"]("development", dev_set="spent-038d6b1f", include_reserve=False)
    rows = [replay(directory, plan, cases, assignment) for assignment in plan["assignments"]]
    verify(directory)
    print(f"Frozen development pilot {FROZEN} verified before and after replay of {len(rows)} reports.")
    for model in sorted({r["model"] for r in rows}):
        selected = [r for r in rows if r["model"] == model]
        for stage in ("frozen", "replay"):
            arms = [{r["block"] for r in selected if r["arm"] == arm and r[stage]} for arm in ("inv", "notes")]
            print(f"{model} {stage} eligible per four blocks: CLI {len(arms[0])}, notes {len(arms[1])}, "
                  f"matched {len(arms[0] & arms[1])}.")
    for r in rows:
        if not r["replay"]:
            print(f"{r['id']} {r['model']} {r['arm']} withheld: {r['reason']} ({', '.join(r['markers'])}).")
    passed = [r for r in rows if r["replay"]]
    claims, citations, invalid = [sum(r[k] for r in passed) for k in ("claims", "citations", "invalid")]
    print(f"{len(passed)} eligible reports retained {claims} claims and {citations} citations with "
          f"{invalid} invalid citations under the same parser.")
    print(f"Current parsing of original bytes differs from frozen grade facts on "
          f"{sum(r['parser_difference'] for r in rows)} reports. No scores replaced or readers run.")


if __name__ == "__main__":
    main()
