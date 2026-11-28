#!/usr/bin/env python3
"""Import the spent sealed set of release trial 038d6b1f as a development set (bn-c6f2).

    python3 scripts/import-spent-families.py [OPENED]

The sealed release trial for RC 0.1.0-038d6b1f was graded and frozen on 2026-11-28 (frozen digest
d4b27dc1...). It spent its 84 sealed families, its 24 skip-the-tool lookups and its 18 task 5-10
instances. The owner approved their use as development material the same day. This script copies
them from the opened bundle (default ~/.local/share/investigation-evaluator/opened-038d6b1f) into
the development conventions of the checkout:

* family and lookup sources: fixtures/development/spent-038d6b1f/<id>/<variant>/, registered in
  fixtures/family-registry.json with split `development`, plain objectives and new IDs
  (`release-debugging-07` becomes `spent-038d6b1f-debugging-07`);
* keys, authored specifications, the set manifest and the task 5-10 tree:
  training/release-trial/spent-038d6b1f/, the layout of training/release-trial/dry-run.

It only reads the opened bundle. Every byte it copies is first checked against the commitments in
the sealed manifest and the registry: objective, source, update and key digests, keys regenerated
from their authored specifications, and the digest over the opened trial-task tree. It refuses to
run twice. The sealed registrations, the sealed manifest and the ciphertext are not changed.

The reserve (20 families, 5 per domain) is chosen here with a fixed seed: see RESERVE_SEED and
`reserve()`. Development tooling leaves the reserve out unless asked (release-trial.py
--include-reserve).
"""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import random
import re
import runpy


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "fixtures"
REGISTRY = FIXTURES / "family-registry.json"
SEALED_MANIFEST = ROOT / "training/release/families/manifest.json"
SET = "spent-038d6b1f"
SOURCES = FIXTURES / "development" / SET
SET_DIR = ROOT / "training/release-trial" / SET
DEFAULT_OPENED = Path("~/.local/share/investigation-evaluator/opened-038d6b1f").expanduser()
FROZEN_DIGEST = "d4b27dc1180d2bd46235e3cf3773c1ca621b1b40e6082a513aab13cd0d39a14d"
PLAN_SHA256 = "06b0554fca33de23edd08dcc7007a8a866b6dcc3a70c0058793550711d0ee112"
RELEASE_CANDIDATE = "0.1.0-038d6b1f"
RESERVE_SEED = 20261128
# Per-domain reserve quotas by twin type. Debugging and source-research have 11 missing-evidence and
# 10 cosmetic twins, measurement and architecture 10 and 11, so 3+2 and 2+3 keep each domain's
# proportion and give 10 of each twin type overall.
RESERVE_QUOTAS = {
    "debugging": {"missing": 3, "cosmetic": 2},
    "measurement": {"missing": 2, "cosmetic": 3},
    "source-research": {"missing": 3, "cosmetic": 2},
    "architecture": {"missing": 2, "cosmetic": 3},
}
SEALED_ID = re.compile(r"^release-(debugging|measurement|source-research|architecture|lookup)-(\d{2})$")
TASK_ID = re.compile(r"\brelease-t(5|6|7|8|9|10)-(\d{2})\b")

SEAL = runpy.run_path(str(ROOT / "scripts/seal-release-families.py"))


def sha(data):
    return hashlib.sha256(data).hexdigest()


def load(path):
    return json.loads(Path(path).read_text(encoding="utf-8"))


def new_id(sealed_id):
    match = SEALED_ID.fullmatch(sealed_id)
    if not match:
        raise SystemExit(f"unexpected sealed ID {sealed_id}")
    return f"{SET}-{match.group(1)}-{match.group(2)}"


def new_task_id(text):
    return TASK_ID.sub(lambda m: f"{SET}-t{m.group(1)}-{m.group(2)}", text)


def reserve(families):
    """The held-out reserve: for each domain (sorted) and twin type (missing, then cosmetic), draw
    the quota from the sorted family IDs with one random.Random(RESERVE_SEED), in that order."""
    rng = random.Random(RESERVE_SEED)
    chosen = []
    for domain in sorted(RESERVE_QUOTAS):
        for twin in ("missing", "cosmetic"):
            pool = sorted(f["id"] for f in families if f["domain"] == domain and f["twin"] == twin)
            chosen += rng.sample(pool, RESERVE_QUOTAS[domain][twin])
    return sorted(chosen)


def read_checked(path, digest, what):
    data = path.read_bytes()
    if sha(data) != digest:
        raise SystemExit(f"{what}: digest differs from the sealed commitment")
    return data


def plan_families(opened, registry, manifest):
    """Read and check every family and lookup. Returns (files to write, registrations, manifest entries)."""
    sealed = {f["id"]: f for f in registry["families"] if f["split"] == "sealed"}
    files, registrations, families, lookups = {}, [], [], []
    entries = [(e, "family") for e in manifest["families"]] + [(e, "lookup") for e in manifest["lookup_tasks"]["tasks"]]
    for entry, kind in entries:
        old = entry["id"]
        family = sealed[old]
        ident = new_id(old)
        key = read_checked(opened / "evaluator" / entry["key"], entry["key_sha256"], f"{old} key")
        spec_bytes = (opened / "authoring" / f"{old}.json").read_bytes()
        spec = json.loads(spec_bytes)
        regenerated = SEAL["bundle_files"](spec) if kind == "family" else SEAL["lookup_bundle_files"](spec)
        if regenerated[f"evaluator/{entry['key']}"] != key:
            raise SystemExit(f"{old}: key was not generated from its authored specification")
        variants = []
        for variant in family["variants"]:
            base = opened / variant["directory"]
            objective = read_checked(base / "objective.txt", variant["objective_sha256"], f"{old}/{variant['id']} objective")
            directory = f"development/{SET}/{ident}/{variant['id']}"
            registered = {"id": variant["id"], "split": "development", "directory": directory,
                          "objective": objective.decode("utf-8").strip()}
            for stage, name in (("initial", "source.txt"), ("update", "update.txt")):
                if stage not in variant:
                    if (base / name).exists():
                        raise SystemExit(f"{old}/{variant['id']}: unregistered {name}")
                    continue
                data = read_checked(base / name, variant[stage]["sha256"], f"{old}/{variant['id']}/{name}")
                files[FIXTURES / directory / name] = data
                registered[stage] = {"file": name, "sha256": variant[stage]["sha256"]}
            variants.append(registered)
        registrations.append({"id": ident, "split": "development", "domain": family["domain"],
                              "spent_from": {"sealed_id": old, "trial": RELEASE_CANDIDATE},
                              "variants": variants})
        files[SET_DIR / "keys" / f"{ident}.json"] = key
        files[SET_DIR / "authoring" / f"{ident}.json"] = spec_bytes
        row = {"id": ident, "sealed_id": old, "domain": family["domain"], "key": f"{ident}.json",
               "key_sha256": entry["key_sha256"],
               "variants": {v["id"]: {k: d for k, d in (("source_sha256", v["initial"]["sha256"]),
                                                       ("update_sha256", v.get("update", {}).get("sha256"))) if d}
                            for v in variants}}
        if kind == "family":
            families.append(dict(row, twin=entry["twin"]))
        else:
            lookups.append(dict(row, kind=entry["kind"], theme=entry["theme"]))
    return files, registrations, families, lookups


def plan_trial_tasks(opened, manifest):
    """Check the opened task 5-10 tree against its committed digest, then rename its opaque IDs
    (release-tN-NN to spent-038d6b1f-tN-NN) in paths and JSON text and mark the instances development."""
    section = manifest["trial_tasks"]
    root = opened / section["tree"]["root"]
    tree = SEAL["read_tree"](root)
    if len(tree) != section["tree"]["files"] or SEAL["tree_digest"](tree) != section["tree"]["sha256"]:
        raise SystemExit("the opened trial-task tree differs from its committed digest")
    if sha(tree["trial-tasks.json"]) != section["index"]["sha256"]:
        raise SystemExit("the opened trial-task index differs from its committed digest")
    files = {}
    for path, data in tree.items():
        if path.endswith(".json"):
            text = new_task_id(data.decode("utf-8"))
            text = text.replace('"split": "sealed"', '"split": "development"')
            data = text.encode("utf-8")
        elif TASK_ID.search(data.decode("utf-8", "replace")):
            raise SystemExit(f"{path}: a source names an instance ID; rename it by hand")
        files[SET_DIR / "trial-tasks" / new_task_id(path)] = data
    instances = [{"id": new_task_id(entry["id"]), "sealed_id": entry["id"], "task": entry["task"]}
                 for entry in section["tasks"]]
    return files, instances, section


def append_registrations(entries):
    """Append development entries to the registry text without reformatting existing registrations."""
    text = REGISTRY.read_text(encoding="utf-8")
    end = text.rstrip().rfind("]")
    if end < 0 or not re.fullmatch(r"\]\s*\}\s*", text[end:]):
        raise SystemExit("unexpected registry layout")
    lines = []
    for entry in entries:
        variants = ",\n".join("        " + json.dumps(v, ensure_ascii=False) for v in entry["variants"])
        head = {k: entry[k] for k in ("id", "split", "domain", "spent_from")}
        lines.append("    " + json.dumps(head, ensure_ascii=False)[:-1] + ', "variants": [\n' + variants + "\n    ]}")
    updated = text[:end].rstrip() + ",\n" + ",\n".join(lines) + "\n" + text[end:]
    if json.loads(updated)["families"][-len(entries):] != entries:
        raise SystemExit("registry append did not round-trip")
    REGISTRY.write_text(updated, encoding="utf-8")


def main():
    parser = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    parser.add_argument("opened", nargs="?", type=Path, default=DEFAULT_OPENED)
    args = parser.parse_args()
    opened = args.opened.expanduser().resolve()
    if opened.is_relative_to(ROOT):
        raise SystemExit("the opened bundle must be outside the repository")
    if SOURCES.exists() or SET_DIR.exists():
        raise SystemExit(f"{SET} is already imported; it is imported once")
    registry = load(REGISTRY)
    manifest = load(SEALED_MANIFEST)
    if any(f.get("spent_from") for f in registry["families"]):
        raise SystemExit("spent families are already registered")
    files, registrations, families, lookups = plan_families(opened, registry, manifest)
    task_files, instances, section = plan_trial_tasks(opened, manifest)
    files.update(task_files)
    held = reserve(families)
    counts = Counter((f["domain"], f["twin"]) for f in families if f["id"] in held)
    set_manifest = {
        "study": f"Spent sealed set of release trial {RELEASE_CANDIDATE}, imported as a development set (bn-c6f2)",
        "split": "development",
        "purpose": "Development iteration with automatic grading. These families, lookups and task instances "
                   "were spent by the sealed release trial: their results can never be gate evidence or "
                   "support a release claim.",
        "provenance": {
            "source_bundle": "opened-038d6b1f (the sealed bundles opened for the trial, read only)",
            "trial": {"release_candidate": RELEASE_CANDIDATE, "frozen_digest": FROZEN_DIGEST,
                      "plan_sha256": PLAN_SHA256, "graded_and_frozen": "2026-11-28",
                      "results": "training/release-trial/results-038d6b1f/README.md"},
            "owner_approval": "2026-11-28",
            "sealed_manifest": "training/release/families/manifest.json (unchanged; its families stay registered "
                               "in the sealed split)",
            "sealed_bundle": {"ciphertext_sha256": manifest["bundle"]["ciphertext_sha256"],
                              "plaintext_sha256": manifest["bundle"]["plaintext_sha256"],
                              "trial_tasks_ciphertext_sha256": section["bundle"]["ciphertext_sha256"]
                              if "bundle" in section else None,
                              "trial_tasks_tree_sha256": section["tree"]["sha256"]},
            "checks": "Every objective, source, update and key matched its sealed digest; every key was "
                      "regenerated from its authored specification; the trial-task tree matched its committed "
                      "digest before its IDs were renamed.",
            "spent": "Spent: never gate evidence. A held-out claim needs fresh families with new IDs and a new "
                     "sealed manifest.",
        },
        "id_map": "Each entry's sealed_id is its ID in the sealed registry and in the trial's records. Keys and "
                  "authored specifications are copied byte for byte, so they still name the sealed ID inside.",
        "reserve": {
            "purpose": "Held out from development iteration; run only for occasional overfitting checks "
                       "(release-trial.py plan --dev-set spent-038d6b1f --include-reserve). Excluded by default.",
            "seed": RESERVE_SEED,
            "method": "random.Random(seed); for each domain in sorted order and each twin type (missing, then "
                      "cosmetic), random.sample over the sorted family IDs with the quota below "
                      "(scripts/import-spent-families.py reserve()).",
            "quotas": RESERVE_QUOTAS,
            "counts": {f"{d}/{t}": n for (d, t), n in sorted(counts.items())},
            "families": held,
        },
        "families": families,
        "lookup_tasks": {"tasks": lookups},
        "trial_task_index": f"training/release-trial/{SET}/trial-tasks/trial-tasks.json",
        "trial_task_instances": instances,
    }
    if section.get("bundle") is None:
        set_manifest["provenance"]["sealed_bundle"].pop("trial_tasks_ciphertext_sha256")
    for path, data in sorted(files.items()):
        path.parent.mkdir(parents=True, exist_ok=True)
        with path.open("xb") as stream:
            stream.write(data)
    (SET_DIR / "manifest.json").write_text(json.dumps(set_manifest, indent=2, ensure_ascii=False) + "\n",
                                           encoding="utf-8")
    append_registrations(registrations)
    print(f"Imported {len(families)} families, {len(lookups)} lookups and {len(instances)} trial-task "
          f"instances ({len(files)} files); reserve {len(held)}: {', '.join(held)}")


if __name__ == "__main__":
    main()
