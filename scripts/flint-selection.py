"""Verify the frozen Flint selection locally, or exercise synthetic cases in CI."""

import argparse
import base64
import hashlib
import json
from pathlib import Path
import shutil
import subprocess
import tempfile


# Case, sequence, head, anchor, revision, status, freshness.
PINS = [
    ("3fq", 209, "8f698edde1cddae9ea6068ccbb0aece58d9f2b63c1b84d5f99a15e7669315dd2", "concl-1ha", 1, "candidate", "current"),
    ("1kb", 44, "8d6a60396f45c80f280af7de6d81df22bac5c64a21722b9385da4e2b09e6b7ce", "concl-3r3", 4, "validated", "current"),
    ("1p0", 56, "f2f9850bfd9f7a136a00c36b671698bf5ee7d9ba9627f6cfeb831096989cd9ad", "concl-2yn", 3, "superseded", "current"),
    ("337", 85, "c46582537c81fdf59f294859a46d983a26f73dfdfd09f957bfc32fc4433946c9", "rpt-3kl", 1, "submitted", "needs_review"),
    ("3eo", 24, "85a626631f76208b381e65fdbebb1f1f397126b029bece2628d9ba2274c4ed84", "concl-j0a", 2, "superseded", "current"),
    ("3ow", 6, "94562328a0352058fbad258498c54e085e521b2fc284f71fccf87817694ed52f", "concl-c4z", 2, "superseded", "current"),
]


def require(ok, label):
    if not ok:
        raise ValueError(label)


def select(cases, guided):
    corrections = []
    reports = set()
    for case, records in sorted(cases.items()):
        for record in records:
            key = record["header"]["id"]
            if key.startswith("rpt-"):
                reports.add((case, key))
            if (case in guided and case not in {"337", "3fq", "1kb"}
                    and key.startswith("concl-") and record["body"]["status"] == "superseded"):
                corrections.append((case, key))
    return sorted(set(corrections)), sorted(reports)


def read_archive(read, size, digest):
    total = hashlib.sha256()
    for start in range(0, size, 32768):
        end = min(start + 32768, size)
        result = read(start, end)
        excerpt = result["excerpt"]
        data = base64.b64decode(excerpt["bytes_base64"], validate=True)
        require(result["selector"]["artifact_digest"] == digest and
                (excerpt["start"], excerpt["end"], len(data)) == (start, end, end - start),
                "range or digest drift")
        total.update(data)
    require("sha256:" + total.hexdigest() == digest, "reassembled bytes differ")


def manifest(root):
    return {p.relative_to(root): hashlib.sha256(p.read_bytes()).digest()
            for p in (root / "state").rglob("*") if p.is_file()}


def check_support(conclusion, observations):
    for key, (record, artifact, first, last) in observations.items():
        revision = record["header"]["revision"]
        require({"id": key, "revision": revision} in conclusion["support_refs"], key)
        basis = record["body"]["basis"]
        selector = basis["selector"]
        lines = selector["selector"]
        require(record["body"]["validity"] == "valid" and selector["validation"] == "verified"
                and basis["artifact_ref"] == {"id": artifact, "revision": 1}
                and (lines["start_line"], lines["end_line"]) == (first, last), key)


def verify(root, binary, copy):
    live = root / "casework"
    require(not any(p.is_symlink() for p in live.rglob("*")), "unexpected symlink")
    before = manifest(live)
    shutil.copytree(live, copy, symlinks=True)
    require(not any(p.is_symlink() for p in copy.rglob("*")) and manifest(copy) == before,
            "copy differs")
    topics = json.loads((root / "reading-guide.json").read_bytes())["topics"]
    entries = [e["case"].removeprefix("case-") for t in topics for e in t["entries"]]
    cases = {d.name[5:]: [r for f in sorted(d.glob("events/*.json"))
                           for r in json.loads(f.read_bytes())["accepted_operations"]["records"]]
             for d in (copy / "state/cases").glob("case-*") if d.is_dir()}
    counts = len(cases), len(topics), len(entries), len(list((root / "casework-briefs").glob("*.md")))
    require(counts == (115, 12, 78, 4), "inventory drift")
    require(select(cases, set(entries)) == (
        [("1p0", "concl-2yn"), ("3eo", "concl-j0a"), ("3ow", "concl-c4z")],
        [("337", "rpt-3kl")]), "selection drift")
    print("cases, topics, entries, handoff files:", *counts)

    def run(case, *args):
        return json.loads(subprocess.check_output([
            binary, "--read-only", "--workspace", copy, "--case", "case-" + case,
            "--format", "json", *args]))

    for case, seq, head, key, revision, status, freshness in PINS:
        record = run(case, "show", key, "--depth", "full")
        require(record["snapshot"] == {"sequence": seq, "head_hash": "sha256:" + head}
                and record["record"]["header"]["revision"] == revision
                and record["effective_status"]["recorded"] == status
                and record["freshness"]["effective"] == freshness, case)
        print(case, seq, key, revision, status, freshness)
    decision = run("1kb", "show", "dec-2ld")
    require(decision["freshness"]["effective"] == "needs_review", "decision")
    for case, key, observations in [
        ("3fq", "1ha", [("yot", "yyd3", 6, 7), ("2ut", "2hix", 1, 10), ("1zp", "yyd3", 2, 5)]),
        ("1kb", "3r3", [("1jjp", "1q0lu", 1, 7)]),
        ("1p0", "2yn", [("3iuj", "17760", 1, 18)]),
        ("1p0", "fju", [("2lwl", "3rolj", 4, 6), ("1dqr", "1pads", 17, 19)]),
        ("3eo", "6kk", [("oi3m", "2zz5", 97, 97), ("ijk8", "2zz5", 5, 5)]),
        ("3ow", "2vu", [("3hii", "2ltv7", 1, 13)]),
    ]:
        conclusion = run(case, "show", "concl-" + key, "--depth", "full")["record"]["body"]
        check_support(conclusion, {
            "obs-" + obs: (run(case, "show", "obs-" + obs, "--depth", "full")["record"],
                           "art-" + art, first, last)
            for obs, art, first, last in observations
        })
    for obs in ("2jc", "2qa", "llg", "dco", "3jg"):
        body = run("337", "show", "obs-" + obs, "--depth", "full", "--snapshot", "21")["record"]["body"]
        checks = body["measurement_assessment"]["judgments"][0]["verification"]
        require(any({"id": "art-25p", "revision": 1} in v["request"].get("evidence_refs", [])
                    for v in checks), obs)
    digest = "sha256:867326d02cc8199174f086c8dbcb8a227ffbb86783f1c107e18fc3423981350e"
    read_archive(lambda a, b: run("337", "source", "read", "art-25p", "--bytes", f"{a}:{b}"),
                 174799, digest)
    require(before == manifest(live) == manifest(copy), "canonical state drift")
    print("Five measurement links, six ranges, archive digest and unchanged state verified.")


def synthetic():
    def row(key, status):
        return {"header": {"id": key}, "body": {"status": status}}

    cases = {"z": [row("concl-a", "candidate"), row("concl-a", "superseded")],
             "b": [row("dec-a", "accepted"), row("concl-b", "validated")],
             "a": [row("rpt-c", "submitted")] * 2, "x": [row("concl-x", "superseded")]}
    require(select(cases, {"b", "z"}) == ([("z", "concl-a")], [("a", "rpt-c")]), "selection")
    conclusion = {"support_refs": [{"id": "obs-a", "revision": 1}]}
    record = {"header": {"revision": 1}, "body": {"validity": "valid", "basis": {
        "artifact_ref": {"id": "art-a", "revision": 1},
        "selector": {"validation": "verified", "selector": {"start_line": 3, "end_line": 5}}
    }}}
    observations = {"obs-a": (record, "art-a", 3, 5)}
    check_support(conclusion, observations)
    record["header"]["revision"] = 2
    try:
        check_support(conclusion, observations)
    except ValueError:
        pass
    else:
        raise AssertionError("accepted a later observation with the same selector")
    data = bytes(32768) + b"\xff"
    digest = "sha256:" + hashlib.sha256(data).hexdigest()

    def read(a, b):
        return {"selector": {"artifact_digest": digest},
                "excerpt": {"start": a, "end": b, "bytes_base64": base64.b64encode(data[a:b])}}

    read_archive(read, len(data), digest)
    data = bytes(len(data))
    try:
        read_archive(read, len(data), digest)
    except ValueError as error:
        require(str(error) == "reassembled bytes differ", "unexpected failure")
    else:
        raise AssertionError("accepted changed final byte")


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    parser.add_argument("--flint", type=Path)
    parser.add_argument("--bin", default="investigation")
    args = parser.parse_args()
    synthetic()
    if args.flint:
        with tempfile.TemporaryDirectory() as temp:
            verify(args.flint, args.bin, Path(temp) / "copy")
