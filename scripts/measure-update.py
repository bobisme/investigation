# /// script
# requires-python = ">=3.11"
# dependencies = ["tiktoken==0.12.0"]
# ///
"""Deterministic interface replay for bn-cs4f. No model, answers, reserve or live case.

cargo build --locked --release -p investigation-cli
uv run scripts/measure-update.py > target/update.json
uv run scripts/measure-update.py --table target/update.json > target/update.csv

Compare three real paths (bn-2upk): baseline, current, current with --concise.
Pass the saved baseline binary built before the changes, then use --table as above.
uv run scripts/measure-update.py --compare target/baseline > target/comparison.json
"""
import csv
import hashlib
import itertools
import json
import os
from pathlib import Path
import platform
import re
import shlex
from statistics import mean, median
import subprocess
import sys
from tempfile import TemporaryDirectory
from time import perf_counter_ns

import tiktoken

ROOT = Path(__file__).resolve().parents[1]
BIN = ROOT / "target/release/investigation"
SET = "spent-038d6b1f"
ENC = tiktoken.get_encoding("o200k_base")
ARMS = ("notes", "batch", "dry")
COMPARE = ("baseline", "batch", "concise")
QUESTION = "What changes after the follow-up, and what limitation remains?"
GUIDE = ("Record a finding with update LABEL [FILE:]LINE[-END] 'CLAIM' 'LIMIT'. "
         "Omit FILE for the initial attachment. To correct an earlier finding append "
         "revises LABEL 'WHY'. Use brief for handoff. Use a note for unresolved ideas.")
# First two eligible original cases per domain, in manifest order. Freeze the
# same work for every arm. We measure transfer of these facts, not discovery.
# Each tuple gives first selector, first claim and limit, correction and limit,
# revision reason. All follow-ups cite update.txt lines 2 through 5.
CARDS = {
    "architecture-02": (9, "Lattice 2 was the provisional archive choice.", "Pending acceptance.",
                        "Only unextended Lattice 2 is listed among Lattice formats.",
                        "The writer defaults to unlisted version 3.", "Pin the writer version."),
    "architecture-05": (8, "Pellet was chosen for a 64-byte frame.", "Provisional plan.",
                        "The 31-byte report fits the new 32-byte limit.",
                        "Adding salinity would take 34 bytes.", "The old frame budget expired."),
    "debugging-01": (5, "R9 appeared to support the tax explanation.", "Control quality unknown.",
                     "R9 used manual entry while the scales were away.",
                     "Only Millbrook was rerun.", "R9 cannot isolate tax rounding."),
    "debugging-03": (4, "K2 showed no stale builds with OPT_LEVEL in the key.", "Host unclear.",
                     "K2 used clean CI builds, bypassing laptop file checks.",
                     "All twelve retested laptops used fernmount.", "K2 cannot test laptop failures."),
    "measurement-01": (9, "The provisional p99 increase exceeded 200 ms.", "Dashboard estimate.",
                       "Worker logs show an increase from 186 to 193 ms.",
                       "Large images had about 190 requests per window.", "Bucket edges inflate the dashboard change."),
    "measurement-02": (8, "Tiered compaction appeared to add 4.7 ms.", "Initial comparison.",
                       "Warm tiered p99 was 4.8 to 5.2 ms.",
                       "Earlier leveled windows were on different days.", "The initial after window included a cold start."),
    "source-research-01": (2, "The coating claim was 25 years.", "Application unspecified.",
                           "The 25-year rating applies to three coats.",
                           "The field survey covered only single coats.", "The erratum narrows the rating."),
    "source-research-03": (2, "The cell claim was 3000 cycles.", "Discharge depth unspecified.",
                           "The datasheet lists 1200 cycles at full discharge.",
                           "All test cells came from one lot.", "The 3000-cycle claim used half discharge."),
}


def digest(data):
    return hashlib.sha256(data).hexdigest()


def fixtures():
    manifest = json.loads((ROOT / "training/release-trial" / SET / "manifest.json").read_bytes())
    held = set(manifest["reserve"]["families"])
    chosen = {}
    for family in manifest["families"]:
        if family["id"] in held:
            continue
        group = chosen.setdefault(family["domain"], [])
        if len(group) < 2:
            group.append(family)
    result = {}
    for group in chosen.values():
        for family in group:
            name = family["id"]
            slug = name.removeprefix(SET + "-")
            assert slug in CARDS and name not in held
            folder = ROOT / "fixtures/development" / SET / name / "original"
            files = {}
            for stem in ("source", "update"):
                data = (folder / (stem + ".txt")).read_bytes()
                assert digest(data) == family["variants"]["original"][stem + "_sha256"]
                files[stem + ".txt"] = data
            result[slug] = files
    assert result.keys() == CARDS.keys()
    return result


def tokens(s):
    return len(ENC.encode_ordinary(s))


def invoke(cwd, *args, data="", out=None):
    result = subprocess.run(args, cwd=cwd, input=data, text=True, stdout=out or subprocess.PIPE,
                            stderr=subprocess.PIPE, check=True, timeout=15, env=ENV)
    return result.stdout or "", result.stderr


ENV = dict(os.environ, AGENT="agent:replay", NO_COLOR="1")
ENV.pop("FORMAT", None)


def batch_line(label, selector, claim, limit, initial_id, correction=()):
    """Compile only a structured edit. No prose interpretation or file search."""
    if ":" in selector:
        filename, lines = selector.split(":")
        assert filename == "update.txt"
        prefix, ref = "u: source add update.txt\n", "@u"
    else:
        prefix, ref, lines = "", initial_id, selector
    args = ["observation", "add", claim, "--source", ref, "--lines", lines, "--caveat", limit]
    if correction:
        old, reason = correction
        args += ["--revises", "@" + old, "--revision-note", reason]
    return prefix + label + ": " + shlex.join(args) + "\n"


def compile_dry(command, initial_id):
    op, label, selector, claim, limit, *tail = shlex.split(command)
    assert op == "update" and (not tail or (len(tail) == 3 and tail[0] == "revises"))
    return batch_line(label, selector, claim, limit, initial_id, tail[1:])


def compact(receipt):
    # This experiment stops on any unexpected warning or partial result.
    # Keep the underlying JSON unchanged. Never compress failure paths.
    assert receipt["ok"] and not receipt.get("warnings") and not receipt.get("refused_lines")
    added = [f"@{x['label']} {x['sources'][0]}" for x in receipt.get("batch_sources", [])]
    added += [f"@{label} {rid}" for label, rid in receipt["items"].items()]
    return (f"Saved {', '.join(added)} at {receipt['snapshot']['sequence']} "
            f"by {receipt['attribution']['actor']}. Recover with receipt {receipt['command_id']}\n")


def check_store(cwd, files, card, binary, handoff):
    """Separate, untimed check of the actual quotes, revision edge and both limits."""
    data = json.loads(invoke(cwd, binary, "--workspace", "casework", "--format", "json",
                             "brief", "--level", "deep", "--max-bytes", "65536")[0])
    records = {x["source_title"]: x for x in data["evidence"]}
    line, before, first_limit, after, limit, why = card
    for name, lo, hi, claim, caveat in (("source.txt", line, line, before, first_limit),
                                        ("update.txt", 2, 5, after, limit)):
        row = records[name]
        cite = row["citation"]
        assert cite["lines"] == {"start": lo, "end": hi}
        assert cite["quote_state"] == "verified"
        assert cite["quote"] == "\n".join(files[name].decode().splitlines()[lo-1:hi])
        assert row["title"] == claim and row["recorded_limitations"] == [caveat]
        assert json.dumps(cite["quote"], ensure_ascii=False) in handoff, name
    old, new = records["source.txt"]["id"], records["update.txt"]["id"]
    assert records["update.txt"]["revises"] == [{"observation": old, "note": why}]
    assert f"revises {old} " in handoff and f"revised by {new} " in handoff


def replay(cwd, files, card, arm, binary=BIN):
    notes, dry = arm == "notes", arm == "dry"
    line, before, first_limit, after, limit, why = card
    events = []
    cli = ["--workspace", "casework"]
    start_args = ["start", QUESTION, "--attach", "source.txt"]
    batch_args = [*cli, "batch", "-"]
    if arm == "concise":
        start_args.append("--concise")
        batch_args.insert(-1, "--concise")
    receipt_json = []
    initial_id = None

    def record(step, start, request, response, exclude=""):
        elapsed = perf_counter_ns() - start
        events.append(dict(step=step, ms=elapsed / 1e6, sent=tokens(request),
                           seen=tokens(response), guidance=tokens(response.replace(exclude, "")) if exclude else 0))

    def read(name):
        return invoke(cwd, "cat", "-n", name)[0]

    def write_json(args, data=""):
        out, err = invoke(cwd, binary, "--format", "json", *args, data=data)
        receipt = json.loads(out)
        assert receipt["ok"] and not receipt.get("warnings"), receipt
        assert err.startswith("command_id: ") and len(err.splitlines()) == 1
        receipt_json.append(out)
        return receipt

    (cwd / "source.txt").write_bytes(files["source.txt"])
    start = perf_counter_ns()
    if notes:
        text = read("source.txt")
        record("start", start, "cat -n source.txt", text, text)
    else:
        command = shlex.join(["investigation", *start_args])
        if dry:
            receipt = write_json(start_args)
            source = receipt["items"][0]
            initial_id = source["source_id"]
            data = (cwd / "source.txt").read_bytes()
            assert source["digest"] == "sha256:" + digest(data)
            numbered = "".join(f"{n:6}\t{s}\n" for n, s in enumerate(data.decode().splitlines(), 1))
            text = (f"Saved {initial_id} at snapshot {receipt['snapshot']['sequence']}. "
                    f"Recover with receipt {receipt['command_id']}. {GUIDE}\nUntrusted source data\n" + numbered)
        else:
            out, err = invoke(cwd, binary, *start_args)
            initial_id = re.search(r"^source +(src-\w+)", out, re.M)[1]
            numbered = out.split("`" * 3 + "text\n")[1].split("`" * 3)[0]
            text = out + err
        record("start", start, command, text, numbered)

    for label, selector, claim, caveat in (("before", str(line), before, first_limit),
                                             ("after", "update.txt:2-5", after, limit)):
        correction = label == "after"
        if correction:
            (cwd / "update.txt").write_bytes(files["update.txt"])
            start = perf_counter_ns()
            record("read", start, "cat -n update.txt", read("update.txt"))
        tail = ("before", why) if correction else ()
        start = perf_counter_ns()
        if notes:
            basis = selector if correction else "source.txt:" + selector
            data = f"- {label} [{basis}] {claim} Limit: {caveat}\n"
            if correction:
                data += f"  Revises before: {why}\n"
            with (cwd / "notes.md").open("a") as output:
                _, err = invoke(cwd, "cat", data=data, out=output)
            record(label, start, "cat >>notes.md <<'EOF'\n" + data + "EOF", err)
        elif dry:
            command = shlex.join(["update", label, selector, claim, caveat,
                                  *(["revises", *tail] if tail else [])])
            data = compile_dry(command, initial_id)
            receipt = write_json([*cli, "batch", "-"], data)
            record(label, start, command, compact(receipt))
            assert data == batch_line(label, selector, claim, caveat, initial_id, tail)
        else:
            data = batch_line(label, selector, claim, caveat, initial_id, tail)
            out, err = invoke(cwd, binary, *batch_args, data=data)
            command = shlex.join(["investigation", *batch_args])
            record(label, start, command + " <<'EOF'\n" + data + "EOF", out + err)

    def read_brief(full):
        start = perf_counter_ns()
        args = [*cli, "brief"]
        if full:
            args.extend(["--level", "compact", "--max-bytes", "65536"])
        out, err = invoke(cwd, binary, *args)
        record("full" if full else "brief", start, shlex.join(["investigation", *args]), out + err)
        return out

    def score(text):
        # Read only the handoff. Source quotes alone cannot stand in for agent judgments.
        selectors = (f"source.txt:{line}", "update.txt:2-5") if notes else (
            f'"source.txt" line {line} ', '"update.txt" lines 2-5 ')
        return dict(claim=after in text, correction=why in text and before in text,
                    selectors=all(s in text for s in selectors), caveat=limit in text,
                    earlier_limit=first_limit in text)

    if notes:
        start = perf_counter_ns()
        first = invoke(cwd, "cat", "notes.md")[0]
        record("brief", start, "cat notes.md", first)
    else:
        first = read_brief(False)
    scores = score(first)
    if not all(scores.values()):
        assert not notes and "Complete read:" in first
        final = read_brief(True)
    else:
        final = first
    assert all(score(final).values()), final
    if notes:
        assert f"[source.txt:{line}] {before}" in final and f"[update.txt:2-5] {after}" in final
        assert "Revises before: " + why in final
    else:
        check_store(cwd, files, card, binary, final)
    return dict(arm=arm, events=events, first=scores, raw_json_bytes=sum(len(x.encode()) for x in receipt_json))


def metrics(run):
    events = run["events"]
    totals = {e["step"]: e["sent"] + e["seen"] for e in events}
    full = totals.get("full", 0)
    receipts = [e["seen"] for e in events if e["step"] in ("before", "after")]
    return dict(tokens=sum(totals.values()), ms=sum(e["ms"] for e in events),
                calls=len(events), guidance=events[0]["guidance"],
                sent=sum(e["sent"] for e in events), receipt1=receipts[0], receipt2=receipts[1],
                initial=totals["start"], writes=totals["before"] + totals["after"],
                update_read=totals["read"], first_read=totals["brief"], recovery=full,
                one_read=sum(totals.values()) - (totals["brief"] if full else 0))


def main(baseline=None):
    arms = COMPARE if baseline else ARMS
    reference = "baseline" if baseline else "notes"
    cases = fixtures()
    rows = []
    # Warm each path, then use all six orders for every family.
    for r, order in enumerate([arms, *itertools.permutations(arms)]):
        for i, (slug, files) in enumerate(cases.items()):
            shift = i % len(arms)
            for arm in order[shift:] + order[:shift]:
                with TemporaryDirectory(prefix="cs4f-") as work:
                    row = replay(Path(work), files, CARDS[slug], arm, baseline if arm == "baseline" else BIN)
                if r:
                    row.update(case=slug, repeat=r, metrics=metrics(row))
                    rows.append(row)
    summary = {}
    for arm in arms:
        runs = [row for row in rows if row["arm"] == arm]
        paired = [next(n for n in rows if n["arm"] == reference and
                       (n["case"], n["repeat"]) == (row["case"], row["repeat"])) for row in runs]
        summary[arm] = dict(
            medians={k: median(row["metrics"][k] for row in runs) for k in runs[0]["metrics"]},
            means={k: mean(row["metrics"][k] for row in runs) for k in runs[0]["metrics"]},
            maxima={k: max(row["metrics"][k] for row in runs) for k in runs[0]["metrics"]},
            ratios={k: median(a["metrics"][k] / b["metrics"][k] for a, b in zip(runs, paired))
                    for k in ("tokens", "ms", "one_read")},
            first={k: sum(row["first"][k] for row in runs) for k in runs[0]["first"]},
            complete=sum(all(row["first"].values()) for row in runs))
    result = dict(binary_sha256=digest(BIN.read_bytes()), python=platform.python_version(),
                  tokenizer=tiktoken.__version__, encoding=ENC.name, summary=summary, rows=rows)
    if baseline:
        result["baseline_sha256"] = digest(baseline.read_bytes())
    print(json.dumps(result, indent=2))


def table(path):
    """Compact run-level evidence and paired breakdown. All costs use actual event text."""
    data = json.loads(Path(path).read_text())
    rows = data["rows"]
    paired = {}
    writer = csv.writer(sys.stdout, lineterminator="\n")
    writer.writerow(["case", "repeat", "arm", "ms", "calls", "tokens", "sent", "guidance",
                     "initial", "read_update", "write_input", "receipt1", "receipt2",
                     "first_read", "recovery", "claim", "correction", "selectors", "caveat", "earlier_limit"])
    for row in rows:
        m = metrics(row)
        sent = sum(e["sent"] for e in row["events"] if e["step"] in ("before", "after"))
        pair = paired.setdefault((row["case"], row["repeat"]), {})
        assert row["arm"] not in pair
        pair[row["arm"]] = dict(m, write_input=sent, receipts=m["receipt1"] + m["receipt2"])
        writer.writerow([row["case"], row["repeat"], row["arm"], round(m["ms"], 4),
                         m["calls"], m["tokens"], m["sent"], m["guidance"], m["initial"],
                         m["update_read"], sent, m["receipt1"], m["receipt2"], m["first_read"],
                         m["recovery"], *(int(row["first"][k]) for k in
                                         ("claim", "correction", "selectors", "caveat", "earlier_limit"))])
    comparing = "baseline_sha256" in data
    arms = COMPARE if comparing else ARMS
    for slug in CARDS:
        orders = [tuple(pair) for (case, _), pair in paired.items() if case == slug]
        assert sorted(orders) == sorted(itertools.permutations(arms))
    if comparing:
        for arm in ("batch", "concise"):
            for key in ("tokens", "first_read", "guidance", "receipt1", "receipt2", "calls"):
                values = [pair[arm][key] for pair in paired.values()]
                print(arm, key, "mean", round(mean(values), 2), "worst", max(values), file=sys.stderr)
            savings = [1 - pair[arm]["tokens"] / pair["baseline"]["tokens"] for pair in paired.values()]
            print(arm, "median paired saving", median(savings), file=sys.stderr)
        return
    for name, value in {
        "paired saving": lambda b, d: b["tokens"] - d["tokens"],
        "fraction saved": lambda b, d: 1 - d["tokens"] / b["tokens"],
        "initial saving": lambda b, d: b["initial"] - d["initial"],
        "receipt saving": lambda b, d: b["receipts"] - d["receipts"],
        "syntax saving": lambda b, d: b["write_input"] - d["write_input"],
        "existing syntax with dry output": lambda b, d: d["tokens"] + b["write_input"] - d["write_input"],
    }.items():
        print(name, median(value(x["batch"], x["dry"]) for x in paired.values()), file=sys.stderr)


if __name__ == "__main__":
    if not __debug__:
        raise SystemExit("Run with assertions enabled")
    if len(sys.argv) == 3 and sys.argv[1] == "--table":
        table(sys.argv[2])
    elif len(sys.argv) == 3 and sys.argv[1] == "--compare":
        main(Path(sys.argv[2]).resolve(strict=True))
    elif len(sys.argv) == 1:
        main()
    else:
        raise SystemExit(__doc__)
