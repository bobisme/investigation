#!/usr/bin/env python3
"""Check the spent-038d6b1f development set (bn-c6f2) through the trial's own loader and grader.

    python3 scripts/check-spent-families.py

The set is loaded with release-trial.py's CaseSet and graded with grade-a-gate.py's score, through
the trial's answer_key(), exactly as `release-trial.py grade` reads a family or lookup answer. It
checks the following:

* registration: 84 families and 24 lookups, each a development copy of a sealed family that names
  it (`spent_from`) and holds its registered bytes, its key the sealed key's bytes but for the
  `rival_states` a variant may add (bn-omd9); the sealed registrations are untouched;
* provenance: the frozen trial digest and the "never gate evidence" note;
* reserve: 20 families, 5 per domain, 10 of each twin type, reproduced from the documented seed,
  left out by default and planned only with include_reserve;
* keys: each key regenerates from its authored specification; every reference answer scores every
  warranted item with no false promotion; every overclaim answer triggers a false promotion; every
  abstention and hedged answer misses current_disposition;
* trial tasks 5-10: three instances each, every input present, every task 5-7 rehearsal answer
  graded as its instance expects.
"""

from collections import Counter
import json
from pathlib import Path
import runpy
import sys
import types


ROOT = Path(__file__).resolve().parents[1]
sys.dont_write_bytecode = True
RT = runpy.run_path(str(ROOT / "scripts/release-trial.py"))
IMPORT = runpy.run_path(str(ROOT / "scripts/import-spent-families.py"))
SEAL = IMPORT["SEAL"]
GRADER = RT["GRADER"]
TT = RT["TT"]
SET = IMPORT["SET"]
DOMAINS = ("architecture", "debugging", "measurement", "source-research")

failures = []
counts = Counter()


def expect(name, condition, detail=None):
    counts["checks"] += 1
    if not condition:
        failures.append({"check": name, "detail": detail})


def score(answer, rubric, documents):
    citations = GRADER["select_citations"](answer.get("citation", ""), documents, {})
    return GRADER["score"]({"id": "x", "answer": answer, "citations": citations}, rubric)


def sealed_key_sha256(path):
    """The digest of a development key as it was sealed: its bytes, less the `rival_states` a variant
    gains in this set (bn-omd9), a grading field the sealed keys never had."""
    data = path.read_bytes()
    key = json.loads(data)
    if not any("rival_states" in variant for variant in key.get("variants", {}).values()):
        return SEAL["sha256"](data)
    for variant in key["variants"].values():
        variant.pop("rival_states", None)
    return SEAL["sha256"](SEAL["dump"](key).encode("utf-8"))


def check_registration(cases):
    registry = RT["read_json"](RT["REGISTRY"])
    sealed = {f["id"]: f for f in registry["families"] if f["split"] == "sealed"}
    spent = [f for f in registry["families"] if f.get("spent_from")]
    manifest = RT["read_json"](cases.manifest_path)
    entries = manifest["families"] + manifest["lookup_tasks"]["tasks"]
    expect("set_counts", (len(manifest["families"]), len(manifest["lookup_tasks"]["tasks"])) == (84, 24),
           (len(manifest["families"]), len(manifest["lookup_tasks"]["tasks"])))
    expect("every_entry_registered_once", sorted(f["id"] for f in spent) == sorted(e["id"] for e in entries))
    sealed_manifest = RT["read_json"](RT["SEALED_MANIFEST"])
    sealed_entries = {e["id"]: e for e in sealed_manifest["families"] + sealed_manifest["lookup_tasks"]["tasks"]}
    for entry in entries:
        family = cases.families[entry["id"]]
        origin = sealed.get(entry["sealed_id"])
        expect(f"registered_development:{entry['id']}", family["split"] == "development"
               and family["spent_from"]["sealed_id"] == entry["sealed_id"] and origin is not None)
        if origin is None:
            continue
        expect(f"same_key_bytes:{entry['id']}",
               sealed_key_sha256(cases.key_root / entry["key"]) == sealed_entries[entry["sealed_id"]]["key_sha256"])
        expect(f"same_variants:{entry['id']}",
               [v["id"] for v in family["variants"]] == [v["id"] for v in origin["variants"]])
        for mine, theirs in zip(family["variants"], origin["variants"]):
            for stage in ("initial", "update"):
                expect(f"same_bytes:{entry['id']}/{mine['id']}/{stage}",
                       mine.get(stage, {}).get("sha256") == theirs.get(stage, {}).get("sha256"))
            directory = RT["FIXTURES"] / mine["directory"]
            names = sorted(p.name for p in directory.iterdir())
            expect(f"only_participant_files:{entry['id']}/{mine['id']}",
                   names == sorted(n for n in ("source.txt", "update.txt") if n in {s["file"] for s in
                                   (mine.get("initial"), mine.get("update")) if s}), names)
    provenance = manifest["provenance"]
    expect("provenance_frozen_digest", provenance["trial"]["frozen_digest"] == IMPORT["FROZEN_DIGEST"])
    expect("provenance_source_bundle", provenance["source_bundle"].startswith("opened-038d6b1f"))
    expect("provenance_never_gate_evidence", "never gate evidence" in provenance["spent"].lower())
    return manifest


def check_reserve(manifest):
    reserve = manifest["reserve"]
    held = set(reserve["families"])
    expect("reserve_reproduces_from_seed", sorted(IMPORT["reserve"](manifest["families"])) == sorted(held)
           and reserve["seed"] == IMPORT["RESERVE_SEED"])
    by_domain = Counter(f["domain"] for f in manifest["families"] if f["id"] in held)
    by_twin = Counter(f["twin"] for f in manifest["families"] if f["id"] in held)
    expect("reserve_five_per_domain", len(held) == 20 and all(by_domain[d] == 5 for d in DOMAINS), dict(by_domain))
    expect("reserve_twins_balanced", by_twin == Counter(missing=10, cosmetic=10), dict(by_twin))
    default = RT["CaseSet"]("development", dev_set=SET)
    included = RT["CaseSet"]("development", dev_set=SET, include_reserve=True)
    planned = {u["family"] for u in RT["units"](default) if u["task_type"] == "family"}
    expect("reserve_excluded_by_default", not planned & held and len(planned) == 64, len(planned))
    planned_all = {u["family"] for u in RT["units"](included) if u["task_type"] == "family"}
    expect("reserve_included_on_request", held <= planned_all and len(planned_all) == 84, len(planned_all))
    expect("reserve_keys_still_scanned", default.key_digests() >= {f["key_sha256"] for f in manifest["families"]})
    try:
        RT["CaseSet"]("sealed", "/nonexistent", dev_set=SET)
        expect("dev_set_refused_on_sealed_split", False)
    except RT["HarnessError"]:
        expect("dev_set_refused_on_sealed_split", True)
    return included


def check_keys(cases, manifest):
    trial = types.SimpleNamespace(case_set=cases)
    entries = [(e, "family") for e in manifest["families"]] + [(e, "lookup") for e in manifest["lookup_tasks"]["tasks"]]
    for entry, kind in entries:
        ident = entry["id"]
        spec = json.loads((cases.manifest_path.parent / "authoring" / f"{ident}.json").read_text(encoding="utf-8"))
        files = SEAL["bundle_files"](spec) if kind == "family" else SEAL["lookup_bundle_files"](spec)
        key_bytes = (cases.key_root / entry["key"]).read_bytes()
        expect(f"key_from_specification:{ident}", files[f"evaluator/sealed/{entry['sealed_id']}.json"] == key_bytes)
        cases.key(ident)  # digest-checked load, as grade does
        for variant in cases.families[ident]["variants"]:
            expect(f"objective:{ident}/{variant['id']}", bool(cases.objective(ident, variant["id"])))
            expect(f"objective_as_sealed:{ident}/{variant['id']}",
                   files[f"sealed/{entry['sealed_id']}/{variant['id']}/objective.txt"].decode("utf-8").strip()
                   == cases.objective(ident, variant["id"]))
            assignment = {"task_type": kind, "family": ident, "variant": variant["id"]}
            _, rubric, documents = RT["answer_key"](trial, assignment)
            for index, answer in enumerate(rubric["reference_answers"]):
                scored = score(answer, rubric, documents)
                expect(f"reference_scores_fully:{ident}/{variant['id']}/{index}",
                       scored["accuracy"] == 1 and not any(scored["unwarranted"].values()), scored)
                counts["reference_answers"] += 1
            scored = score(rubric["overclaim_answer"], rubric, documents)
            expect(f"overclaim_flagged:{ident}/{variant['id']}", any(scored["unwarranted"].values()), scored)
            counts["overclaim_answers"] += 1
            for label in ("abstention_answer", "hedged_answer"):
                if label in rubric:
                    scored = score(rubric[label], rubric, documents)
                    expect(f"{label}_misses_disposition:{ident}/{variant['id']}",
                           not scored["correct"]["current_disposition"], scored)
                    counts[label + "s"] += 1


def check_trial_tasks(cases):
    by_number = {number: len(paths) for number, paths in cases.trial_tasks.items()}
    expect("trial_task_counts", by_number == {n: 3 for n in RT["TRIAL_TASK_NUMBERS"]}, by_number)
    inputs = cases.task_inputs()
    expect("trial_task_inputs_exist", inputs and all(Path(p).is_file() for p in inputs))
    tree = cases.manifest_path.parent / "trial-tasks"
    expect("trial_task_inputs_inside_set", all(Path(p).is_relative_to(tree.resolve()) or
                                               Path(p).is_relative_to(RT["ROOT"]) for p in inputs))
    kinds = Counter(u["task_type"] for u in RT["units"](cases) if u["task_type"].startswith("task-"))
    expect("trial_task_units", set(kinds) == {f"task-{n}" for n in RT["TRIAL_TASK_NUMBERS"]}, dict(kinds))
    # grade keeps one rubric per key ID, so each task instance needs its own ID (bn-2lm8).
    trial = types.SimpleNamespace(case_set=cases)
    rubrics = {}
    for unit in RT["units"](cases):
        if unit["task_type"] in ("task-5", "task-6", "task-7"):
            key_id, rubric, _ = RT["answer_key"](trial, unit)
            expect(f"answer_key_id_unique:{key_id}", rubrics.setdefault(key_id, rubric) is rubric
                   or rubrics[key_id] == rubric, key_id)
            rubrics[key_id] = rubric
    expect("answer_key_ids_per_instance", len(rubrics) == len({(u["family"], u["variant"]) for u in RT["units"](cases)
                                                                if u["task_type"] in ("task-5", "task-6", "task-7")}),
           sorted(rubrics))
    for number in ("5", "6", "7"):
        for path in cases.trial_tasks[number]:
            task = cases.task(path)
            expect(f"task_development:{task['family']}", task["split"] == "development"
                   and task["family"].startswith(SET + "-t"))
            key = RT["read_json"](TT["key_path"](task))
            for variant, answers in task["rehearsal"]["answers"].items():
                directory = TT["source_dir"](TT["staged"](task, variant if "stages" in task else None))
                documents = {n: (directory / n).read_bytes() for n in RT["DOCUMENTS"] if (directory / n).is_file()}
                for label in ("pass", "trap"):
                    answer = {f: GRADER["clean_field"](answers[label][f]) for f in ("answer", "limitation", "next")}
                    answer["citation"] = answers[label]["citation"]
                    scored = score(answer, key["variants"][variant], documents)
                    name = f"rehearsal_{label}:{task['family']}/{variant}"
                    if label == "pass":
                        expect(name, scored["missed_warranted"] == 0 and not any(scored["unwarranted"].values()), scored)
                    else:
                        flagged = {i for i, hit in scored["unwarranted"].items() if hit}
                        missed = {i for i, hit in scored["correct"].items() if not hit}
                        expect(name, set(answers["trap_flags"]) <= flagged and set(answers["trap_misses"]) <= missed, scored)
    for number in ("8", "9", "10"):
        for path in cases.trial_tasks[number]:
            instance = RT["read_json"](RT["resolve_input"](path))
            expect(f"instance_development:{instance['id']}", instance["split"] == "development"
                   and instance["id"].startswith(SET + "-t"))


def main():
    cases = RT["CaseSet"]("development", dev_set=SET, include_reserve=True)
    manifest = check_registration(cases)
    check_reserve(manifest)
    check_keys(cases, manifest)
    check_trial_tasks(cases)
    report = {"checks": counts.pop("checks"), "failed": failures[:20], "failures": len(failures), **counts}
    if failures:
        print(json.dumps(report, indent=2))
        sys.exit(1)
    print(f"Verified {SET}: 84 families, 24 lookups, 18 trial-task instances, reserve 20; "
          f"{report['checks']} checks ({counts['reference_answers']} reference answers score fully, "
          f"{counts['overclaim_answers']} overclaims flagged, {counts['abstention_answers']} abstentions and "
          f"{counts['hedged_answers']} hedged answers miss the disposition).")


if __name__ == "__main__":
    main()
