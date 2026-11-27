#!/usr/bin/env python3
"""Prototype: write one read-only, self-contained HTML page for one case.

The page is built only from the JSON output of read-only `investigation`
commands (brief, next, frontier, blindspots, retrospective, search, show,
explain, evidence read). It never opens the workspace's state/ or cache/ files
and never writes to the workspace. Standard library only.

    python3 generate.py --workspace CASEWORK --out case.html
    python3 generate.py --workspace CASEWORK --dump dump.json --out case.html
    python3 generate.py --from-dump dump.json --out case.html   # re-render, no binary

Everything the viewer works out for itself (test grouping, lesson labels,
plain-language next steps) is marked "derived" on the page. See README.md and
DATA-GAPS.md beside this file.
"""

import argparse
import datetime
import hashlib
import html
import json
import math
import re
import shlex
import subprocess
import sys
from pathlib import Path

DEFAULT_BINARY = Path.home() / ".local/share/investigation-rc/0.1.0-2c599aff/investigation"
DEFAULT_SHA256 = "f2e89133b9a829bf4f0a8325bd0723ee8555dd2d122e712a4524e424836fca37"
ID_RE = re.compile(r"\b([a-z]+_[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12})\b")
FULL_ID_RE = re.compile(r"^[a-z]+_[0-9a-f]{8}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{4}-[0-9a-f]{12}$")


# --------------------------------------------------------------------------
# Collection: run read-only commands and keep their JSON.
# --------------------------------------------------------------------------

class RC:
    def __init__(self, binary, workspace):
        self.binary = str(binary)
        self.workspace = str(workspace)
        self.commands = []
        self.pin = []

    def run(self, *args, stdin=None, pin=True, check=True):
        argv = [self.binary, "--workspace", self.workspace, "--read-only", *args]
        if pin and self.pin:
            argv += self.pin
        argv += ["--format", "json"]
        proc = subprocess.run(argv, input=stdin, capture_output=True, text=True)
        self.commands.append({"argv": argv[1:], "exit": proc.returncode})
        if proc.returncode and check:
            raise SystemExit(f"command failed ({proc.returncode}): {shlex.join(argv)}\n{proc.stdout[:2000]}{proc.stderr[:2000]}")
        try:
            return json.loads(proc.stdout) if proc.stdout.strip() else None
        except json.JSONDecodeError:
            return None


def ids_in(obj):
    return set(ID_RE.findall(json.dumps(obj)))


def collect(binary, workspace, expect_sha):
    digest = hashlib.sha256(Path(binary).read_bytes()).hexdigest()
    if expect_sha and digest != expect_sha:
        raise SystemExit(f"binary digest {digest} does not match the expected {expect_sha}")
    version = subprocess.run([str(binary), "--version"], capture_output=True, text=True).stdout.strip()
    rc = RC(binary, workspace)
    brief = rc.run("brief", "--level", "deep", "--max-bytes", "8000000")
    snap = brief["snapshot"]
    rc.pin = ["--snapshot", str(snap["sequence"]), "--head-hash", snap["head_hash"]]
    dump = {
        "meta": {
            "binary": str(binary), "sha256": digest, "version": version,
            "workspace": str(workspace), "snapshot": snap,
            "generated_at": datetime.datetime.now(datetime.timezone.utc).strftime("%Y-%m-%d %H:%M UTC"),
        },
        "brief": brief,
        "next": rc.run("next"),
        "blindspots": rc.run("blindspots"),
        "retrospective": rc.run("retrospective"),
    }
    gaps, cursor = [], None
    while True:
        page = rc.run("frontier", "--limit", "500", *(["--cursor", cursor] if cursor else []), pin=not cursor)
        gaps += page.get("gaps", [])
        cursor = page.get("next_cursor")
        if not cursor:
            break
    dump["frontier"] = {"gaps": gaps, "limits": page.get("limits", [])}
    # There is no "list every record" command. Discover records by following every
    # ID the reads mention, plus broad text searches as a second net (DATA-GAPS.md).
    searches = [rc.run("search", word, "--limit", "100", pin=False, check=False) for word in ("the", "a", "of")]
    seen = set()
    for part in (brief, dump["next"], dump["blindspots"], dump["retrospective"], dump["frontier"], searches):
        seen |= ids_in(part)
    # explain walks reverse links too (the assessments that name a record), which
    # show does not list, so walk conclusions and explanations until nothing new turns up.
    records, explained, queue = {}, {}, sorted(seen)
    while queue:
        while queue:
            rid = queue.pop()
            shown = rc.run("show", rid, "--depth", "full", check=False)
            if not shown or not shown.get("ok"):
                continue
            records[rid] = shown
            for new in ids_in(shown) - seen:
                seen.add(new)
                queue.append(new)
        for rid in sorted(records):
            if rid.split("_")[0] in ("concl", "hyp") and rid not in explained:
                explained[rid] = rc.run("explain", rid, "--depth", "12", "--max-nodes", "500", "--max-bytes", "8000000")
                for new in ids_in(explained[rid]) - seen:
                    seen.add(new)
                    queue.append(new)
    dump["records"] = records
    dump["explain"] = explained
    # Older revisions that a stale synopsis was written against, to say what changed.
    history = {}
    for rid, rec in records.items():
        for binding in synopsis_bindings(rec):
            ref = binding.get("subject_ref") or {}
            cur = binding.get("subject_current") or {}
            if ref.get("id") and ref.get("revision") != cur.get("revision"):
                key = f"{ref['id']}@{ref['revision']}"
                if key not in history:
                    history[key] = rc.run("show", ref["id"], "--at", str(ref["revision"]), "--depth", "full", pin=False, check=False)
    dump["history"] = history
    # Exact excerpts for every observation selector, and the header row of CSV sources.
    excerpts, headers = {}, {}
    for rid, rec in records.items():
        basis = body(rec).get("basis") or {}
        sel = basis.get("selector")
        art = (basis.get("artifact_ref") or {}).get("id")
        if not (rid.startswith("obs_") and sel and art):
            continue
        request = {k: sel[k] for k in ("artifact_digest", "schema_version", "selector") if k in sel}
        excerpts[rid] = rc.run("evidence", "read", art, "--selector-file", "-", stdin=json.dumps(request), pin=False, check=False)
        if art not in headers and is_csv(records, art):
            headers[art] = rc.run("evidence", "read", art, "--lines", "1:10", pin=False, check=False)
    dump["excerpts"] = excerpts
    dump["csv_headers"] = headers
    dump["meta"]["commands"] = rc.commands
    return dump


def body(rec):
    return ((rec or {}).get("record") or {}).get("body") or {}


def header(rec):
    return ((rec or {}).get("record") or {}).get("header") or {}


def synopsis_bindings(rec):
    out = []
    if rec.get("synopsis_binding"):
        out.append(rec["synopsis_binding"])
    syn = rec.get("authored_synopsis") or {}
    if syn.get("latest"):
        out.append(syn["latest"])
    out += syn.get("history") or []
    return out


def is_csv(records, art_id):
    for rid in (art_id, *(o.get("artifact_ref", {}).get("id") for o in origins(records.get(art_id)))):
        fmt = str(body(records.get(rid)).get("format", ""))
        if fmt.startswith("text/csv"):
            return True
    return False


def origins(rec):
    return ((rec or {}).get("lineage") or {}).get("origins") or []


# --------------------------------------------------------------------------
# Vocabulary: every status in words, with a shape and a one-line meaning.
# --------------------------------------------------------------------------

# key: (label, glyph, tone, meaning)
STATUS = {
    "current": ("Current", "●", "good", "Up to date with the record it describes."),
    "stale": ("Stale", "◐", "warn", "What it describes has changed since it was written; read the record itself."),
    "needs_review": ("Needs review", "◐", "warn", "Something it relies on changed; it may no longer hold as written."),
    "superseded": ("Superseded", "↷", "muted", "Replaced by a newer version; kept only as history."),
    "rejected": ("Rejected", "✕", "bad", "Ruled out by the recorded evidence."),
    "rejected_within_scope": ("Rejected (within scope)", "✕", "bad", "Ruled out by the recorded evidence, for the stated scope only."),
    "retracted": ("Retracted", "✕", "muted", "Withdrawn by its author; it no longer counts."),
    "validated": ("Validated", "✔", "good", "A review accepted it on the recorded evidence. It can still change if the evidence does."),
    "proposed": ("Proposed", "?", "info", "An explanation still in play: not yet ruled in or out."),
    "open": ("Open", "○", "info", "Not answered yet."),
    "answered": ("Answered", "✔", "good", "Answered by a recorded conclusion."),
    "active": ("Active", "●", "good", "In use as evidence."),
    "valid": ("Valid", "✔", "good", "The reading was judged sound, so it counts as evidence."),
    "invalid": ("Invalid measurement", "⊘", "bad", "The reading cannot be trusted, so it is not evidence either way."),
    "unknown": ("Unknown", "…", "muted", "Not recorded."),
    "recorded": ("Recorded", "·", "muted", "Recorded; this kind of record has no further status."),
    "submitted": ("Submitted", "✎", "info", "A review someone recorded; it is not a vote and changes nothing by itself."),
    "frozen": ("Locked plan", "■", "good", "The plan's predictions and controls were locked before the results."),
    "draft": ("Draft plan", "□", "warn", "Not locked yet: its predictions and controls could still change after results arrive."),
    "supports": ("Supports", "▲", "good", "This assessment reads the evidence as in favour."),
    "contradicts": ("Contradicts", "▼", "bad", "This assessment reads the evidence as against."),
    "inconclusive": ("Inconclusive", "◇", "muted", "This assessment reads the evidence as saying nothing either way."),
    "gaps_identified": ("Found gaps", "◈", "warn", "The challenge found weaknesses; each is listed."),
    "completed": ("Completed", "✔", "good", "The attempt ran to the end."),
    "failed": ("Failed", "⚠", "bad", "The attempt did not work, so it says nothing either way."),
    "blocked": ("Blocked", "⏸", "warn", "Waiting on something outside the case."),
    "missing": ("Missing", "∅", "muted", "No evidence came back."),
    "complete": ("Complete", "✔", "good", "All the evidence the attempt was meant to produce came back."),
    "proposed_unreviewed": ("Unreviewed proposal", "?", "info", "Written by the investigator; nobody has reviewed it yet."),
    "verified": ("Verified", "✔", "good", "The quoted text was found in the retained file, byte for byte."),
    "not_applicable": ("No quote", "–", "muted", "The record names exact bytes instead of quoting text."),
    # Statuses of evaluative records (decisions, options, comparisons, assumptions).
    "accepted": ("Accepted", "✔", "good", "The decision was accepted."),
    "conditional": ("Accepted on conditions", "◑", "warn", "Accepted, but only while the recorded hard conditions hold."),
    "eligible": ("Eligible", "○", "info", "Still a valid option; nothing has ruled it out."),
    "challenged": ("Challenged", "◈", "warn", "Recorded as challenged: something recorded casts doubt on it."),
    "meets": ("Meets", "▲", "good", "The option meets this criterion."),
    "partially_meets": ("Partly meets", "◇", "warn", "The option meets this criterion only in part."),
    "fails": ("Fails", "▼", "bad", "The option does not meet this criterion."),
    "hard": ("Hard criterion", "■", "info", "A must-have: an option that fails it cannot be chosen."),
    "soft": ("Soft criterion", "□", "muted", "Weighed against the others; an option can fall short of it."),
    "uncertain": ("Uncertain", "?", "warn", "The decision was accepted although this comparison is uncertain, as the product lists it. "
                  "In these cases that means its result is unknown, or the reading it cites was recorded but never assessed (inferred by this viewer)."),
    "chosen": ("Chosen", "★", "good", "Derived: the option the decision's choice names."),
    "not_chosen": ("Not chosen", "☆", "muted", "Derived: compared in the decision but not the option its choice names. The option's own recorded status is on its screen."),
    "s_stalled": ("Stalled", "⧖", "warn", "Derived from the stall the product records: these blockers have not changed while later work was accepted."),
    # The stop-or-defer option of next.
    "s_stop": ("Stop or defer", "■", "muted", "The product's next output offers stopping or deferring as an alternative to the ranked steps."),
    # Groups of test results, derived by this viewer.
    "t_positive": ("Valid positive", "▲", "good", "The test worked and found the effect it looked for."),
    "t_negative": ("Valid negative", "▽", "info", "The test worked and found no effect. That is a real result: it counts against an explanation."),
    "t_invalid": ("Invalid measurement", "⊘", "bad", "The test ran but its reading cannot be trusted, so it is not evidence either way."),
    "t_failed": ("Failed", "⚠", "bad", "The test did not work (nothing usable came back), so it says nothing either way."),
    "t_blocked": ("Blocked", "⏸", "warn", "The test is waiting on something outside the case and has no result yet."),
    "t_other": ("Valid, not classified", "◇", "muted", "The test worked, but the record does not say whether it found an effect."),
    # Lesson labels, derived by this viewer.
    "l_valid": ("Rests on valid tests", "✔", "good", "Every record this lesson cites is a test that worked and gave a valid result."),
    "l_unverified": ("Rests on unavailable or unverified sources", "⚠", "warn", "At least one record this lesson cites is not a valid test result, so the lesson is speculative."),
}

GAP_STATUS = {
    "ready_to_analyze": ("Ready to do", "Can be done now from what is already recorded."),
    "requires_source": ("Needs evidence", "Nothing recorded yet bears on it; it needs new evidence."),
    "requires_external_action": ("Needs action outside the case", "Someone has to do or obtain something in the world first."),
    "blocked_by_quality": ("Blocked by a bad measurement", "A reading it depends on is invalid."),
    "stale_due_to_revision": ("Stale", "Something it relied on was revised."),
    "deferred": ("Deferred", "Put aside on purpose; still visible."),
    "resolved": ("Resolved", "No longer open."),
}

KIND_NAME = {
    "case": "Case", "q": "Question", "hyp": "Explanation", "concl": "Conclusion", "assess": "Assessment",
    "obs": "Observation", "run": "Test", "inq": "Plan", "src": "Source", "art": "File", "rev": "Review",
    "retro": "Retrospective", "ann": "Annotation", "dec": "Decision", "opt": "Option", "cmp": "Comparison",
    "crit": "Criterion", "asm": "Assumption", "obj": "Objection",
}

FIELD_PHRASE = {
    "support_refs": "cites it as support",
    "contradiction_refs": "cites it as a contradiction",
    "causal_test.baseline": "uses it as the before reading of its test",
    "causal_test.treatment": "uses it as the with-change reading of its test",
    "causal_test.reversal": "uses it as the change-undone reading of its test",
    "causal_test.factor_ref": "tests it as a cause",
    "causal_factors.hypothesis_ref": "names it as a cause",
    "evidence_refs": "weighs it as evidence",
    "disposition_evidence_refs": "was rejected using it",
    "subject_ref": "is about it",
    "subject_refs": "is about it",
    "run_ref": "came from this test",
    "materials_examined": "examined it",
    "rival_refs": "names it as a rival",
    "alternative_to": "is an alternative to it",
    "question_ref": "addresses this question",
    "review_ref": "was validated by this review",
    "successor_ref": "was replaced by it",
    "effective_steps.support_refs": "cites it for a step that worked",
    "invalid_or_misleading_steps.support_refs": "cites it for a step that misled",
    "lessons.support_refs": "cites it for a lesson",
    "novel_gaps.record_refs": "raised it as a new gap",
    "artifact_refs": "attached this file",
    "basis.artifact_ref": "quotes this file",
    "methods_attempted.inquiry_ref": "names this plan as a method",
    "rival_expectations.rival_ref": "weighed it against this rival",
    "coverage_plan.links.record_refs": "places it in a coverage cell",
    "comparison_refs": "weighs this comparison",
    "acceptance_challenges.uncertain_comparisons": "was accepted although this is uncertain",
    "acceptance_challenges.conditional_hard_criteria": "was accepted with this criterion met only on conditions",
    "criterion_ref": "judges on this criterion",
    "option_ref": "judges this option",
    "compared_alternatives": "compared this option",
    "choice.option_ref": "chose this option",
    "hard_conditions.criterion_ref": "makes this a hard condition",
    "assumption_refs": "rests on this assumption",
    "reversal_conditions.assumption_ref": "would be reversed if this fails",
    "reversal_conditions.comparison_ref": "would be reversed by a change here",
    "reversal_conditions.criterion_ref": "would be reversed by a change here",
    "reversal_conditions.option_ref": "would be reversed by a change here",
    "supersedes": "replaces it",
    "superseded_by": "was replaced by it",
    "transforms.input": "was made from it",
    "inquiry.confirmatory.predictions.rival_ref": "predicts against this rival",
}
SKIP_FIELDS = ("read_set", "memberships", "evidence_links", "case_ref", "related_refs", "audited_subject_refs",
               "source", "lineage", "gate_policy")


# --------------------------------------------------------------------------
# Model: titles, links, derived groupings.
# --------------------------------------------------------------------------

class Case:
    def __init__(self, dump, display_workspace):
        self.d = dump
        self.recs = dump["records"]
        self.display_workspace = display_workspace
        self.case_id = dump["brief"]["case"]["id"]
        self.edges = []  # (from_id, field, to_id)
        for rid, rec in self.recs.items():
            self._walk(rid, body(rec), "")
        self.incoming = {}
        for src, field, dst in self.edges:
            self.incoming.setdefault(dst, []).append((src, field))
        self.retro_by_id = {r["id"]: r for r in dump["retrospective"].get("retrospectives", [])}
        self.coverage = [r for rid, r in self.recs.items() if rid.startswith("ann_") and r.get("coverage")]
        self.test_kinds = {rid: self.test_kind(rid) for rid in self.ids("run")}

    def _walk(self, rid, node, path):
        if isinstance(node, dict):
            if isinstance(node.get("id"), str) and FULL_ID_RE.match(node["id"]) and path:
                self.edges.append((rid, path, node["id"]))
                return
            for k, v in node.items():
                self._walk(rid, v, f"{path}.{k}" if path else k)
        elif isinstance(node, list):
            for v in node:
                self._walk(rid, v, path)
        elif isinstance(node, str) and FULL_ID_RE.match(node) and path:
            self.edges.append((rid, path, node))

    def ids(self, kind):
        return sorted((r for r in self.recs if r.startswith(kind + "_")), key=self.seq)

    def seq(self, rid):
        return header(self.recs.get(rid)).get("acceptance_sequence") or 0

    def kind(self, rid):
        return rid.split("_", 1)[0]

    def state(self, rid):
        rec = self.recs.get(rid) or {}
        return (rec.get("effective_status") or {}).get("state") or "unknown"

    def title(self, rid, short=False):
        rec = self.recs.get(rid)
        if not rec:
            return f"{KIND_NAME.get(self.kind(rid), 'Record')} (not readable)"
        b, k = body(rec), self.kind(rid)
        text = None
        if k == "obs":
            v = b.get("value") or {}
            if v.get("kind") == "measurement":
                run = (b.get("run_ref") or {}).get("id")
                what = body(self.recs.get(run)).get("intent", {}).get("intent") if run else None
                text = f"{v.get('value')} {v.get('unit', '')}".strip() + f" — {what or b.get('extraction_method') or 'measured value'}"
            else:
                text = v.get("statement")
        elif k == "run":
            text = (b.get("intent") or {}).get("intent")
        elif k == "inq":
            text = b.get("purpose")
        elif k == "ann":
            text = ((b.get("content") or {}).get("text"))
        elif k == "art":
            src = (b.get("source") or {}).get("id")
            role = "original file" if b.get("role") == "original" else "text copy"
            text = f"{self.title(src)} ({role})" if src else None
        elif k == "src":
            text = b.get("identity")
        elif k == "assess":
            text = b.get("rationale")
        elif k == "retro":
            r = self.retro_by_id.get(rid, {})
            text = f"Retrospective written at step {((r.get('snapshot') or {}).get('sequence'))}" if r else None
        elif k == "q":
            text = b.get("wording")
        elif k == "hyp" or k == "concl":
            text = b.get("statement")
        elif k == "opt":
            text = b.get("description")
        elif k == "crit":
            text = b.get("name")
        elif k == "asm" or k == "obj":
            text = b.get("claim") or b.get("statement")
        elif k == "dec":
            opt = ((b.get("choice") or {}).get("option_ref") or {}).get("id")
            text = self.title(opt) if opt and opt in self.recs else None
        elif k == "cmp":
            opt, crit = (b.get("option_ref") or {}).get("id"), (b.get("criterion_ref") or {}).get("id")
            if opt and crit:
                text = f"{self.title(opt, short=True)} — {self.title(crit, short=True)}: {str(b.get('outcome') or 'not recorded').replace('_', ' ')}"
        text = text or rec.get("title") or rid
        if short and len(text) > 110:
            text = text[:107].rstrip() + "…"
        return text

    def kind_name(self, rid):
        k = self.kind(rid)
        if k == "ann":
            rec = self.recs.get(rid) or {}
            if rec.get("coverage"):
                return "Coverage plan"
            return {"synopsis": "Synopsis"}.get(body(rec).get("role"), "Note")
        name = KIND_NAME.get(k, "Record")
        status = (self.retro_by_id.get(rid) or {}).get("status") if k == "retro" else None
        return f"{name} (superseded)" if status == "superseded" else name

    def anchor(self, rid):
        return "r-" + rid

    # ---- tests ---------------------------------------------------------
    def attached(self, run_id):
        return {a.get("id") for a in body(self.recs.get(run_id)).get("artifact_refs") or []}

    def run_observations(self, run_id):
        """Observations produced by a test: by run_ref or, for an observation with no
        run_ref, by quoting a file that this test, and no other, attached (derived)."""
        mine = self.attached(run_id)
        out = []
        for oid in self.ids("obs"):
            ob = body(self.recs[oid])
            run = (ob.get("run_ref") or {}).get("id")
            if run == run_id:
                out.append((oid, "run_ref"))
                continue
            if run:
                continue
            art = (ob.get("basis") or {}).get("artifact_ref", {}).get("id")
            arts = {art} | {o.get("artifact_ref", {}).get("id") for o in origins(self.recs.get(art))}
            owners = [r for r in self.recs if r.startswith("run_") and self.attached(r) & arts]
            if owners == [run_id]:
                out.append((oid, "attached_file"))
        return out

    def cells_for(self, ids):
        out = []
        for cov in self.coverage:
            for cell in cov["coverage"].get("cells", []):
                refs = {r.get("id") for r in cell.get("record_refs") or []}
                if refs & set(ids):
                    out.append((cov, cell))
        return out

    def assessments_citing(self, ids):
        out = []
        for aid in self.ids("assess"):
            refs = {r.get("id") for r in body(self.recs[aid]).get("evidence_refs") or []}
            if refs & set(ids):
                out.append(aid)
        return out

    def test_kind(self, run_id):
        b = body(self.recs[run_id])
        es, ev = b.get("execution_status"), b.get("evidence_validity")
        obs = [o for o, _ in self.run_observations(run_id)]
        facts = f"execution status “{es}”, evidence validity “{ev}”, evidence completeness “{b.get('evidence_completeness')}”"
        if es == "failed":
            return "t_failed", f"The product records {facts}."
        if es and es != "completed":
            return "t_blocked", f"The product records {facts}."
        bad = [o for o in obs if (self.recs[o].get("measurement_validity") or {}).get("state") == "invalid"
               or body(self.recs[o]).get("validity") == "invalid"]
        if ev == "invalid" or bad:
            return "t_invalid", f"The product records {facts}" + (f"; its reading is marked invalid." if bad else ".")
        if ev != "valid":
            return "t_other", f"The product records {facts}."
        cells = self.cells_for([run_id]) or self.cells_for(obs)
        states = {c["state"] for _, c in cells}
        if "observed_positive" in states:
            return "t_positive", f"The product records {facts}, and a coverage cell it fills says “observed positive”."
        if "observed_negative_within_scope" in states:
            return "t_negative", f"The product records {facts}, and a coverage cell it fills says “observed negative within scope”."
        rel = {}
        for aid in self.assessments_citing([run_id, *obs]):
            ab = body(self.recs[aid])
            rel.setdefault(ab.get("relation"), []).append((ab.get("subject_ref") or {}).get("id"))
        if rel.get("contradicts") and not rel.get("supports"):
            names = "; ".join(self.title(h, short=True) for h in rel["contradicts"])
            return "t_negative", f"The product records {facts}. An assessment cites its result as contradicting: {names}."
        if rel.get("supports"):
            names = "; ".join(self.title(h, short=True) for h in rel["supports"])
            return "t_positive", f"The product records {facts}. An assessment cites its result as supporting: {names}."
        return "t_other", f"The product records {facts}, and nothing says whether it found an effect."

    # ---- lessons -------------------------------------------------------
    def lesson_label(self, lesson):
        rows, ok = [], True
        for ref in lesson.get("support_refs") or []:
            k = self.kind(ref)
            if k == "run":
                tk, _ = self.test_kinds.get(ref, ("t_other", ""))
                good = tk in ("t_positive", "t_negative")
                rows.append((ref, tk, "a test" + (" that worked" if good else " without a valid result")))
            elif k == "obs":
                ob = body(self.recs.get(ref))
                validity = (self.recs.get(ref, {}).get("measurement_validity") or {}).get("state") or ob.get("validity")
                run = (ob.get("run_ref") or {}).get("id")
                if run and self.test_kinds.get(run, ("",))[0] in ("t_positive", "t_negative") and validity == "valid":
                    rows.append((ref, "valid", "an observation from a test that worked"))
                    good = True
                else:
                    good = False
                    rows.append((ref, validity or "unknown", "an observation that is not a test result"
                                 + (f" ({'; '.join(ob.get('limitations') or [])})" if ob.get("limitations") else "")))
            else:
                good = False
                rows.append((ref, self.state(ref), "a record that is not a test"))
            ok = ok and good
        if not rows:
            ok = False
        return ("l_valid" if ok else "l_unverified"), rows

    def argv(self, argv):
        out = list(argv)
        for i, a in enumerate(out):
            if a == self.d["meta"]["workspace"]:
                out[i] = self.display_workspace
        return shlex.join(out)

    def cmd(self, *args):
        return shlex.join(["investigation", "--workspace", self.display_workspace, *args])


# --------------------------------------------------------------------------
# Rendering helpers.
# --------------------------------------------------------------------------

def e(text):
    return html.escape("" if text is None else str(text), quote=True)


def badge(key, label=None):
    lab, glyph, tone, meaning = STATUS.get(key, (str(key).replace("_", " ").capitalize(), "·", "muted", "No explanation is defined for this label."))
    return (f'<span class="badge tone-{tone}" tabindex="0"><span aria-hidden="true" class="glyph">{glyph}</span> '
            f'{e(label or lab)}<span class="tip"> — {e(meaning)}</span></span>')


def derived(note="Worked out by this viewer from the product's fields; the product does not state it."):
    return f'<span class="derived" tabindex="0">derived<span class="tip"> — {e(note)}</span></span>'


def copy_line(text, label="Copy"):
    return (f'<div class="cmd"><code>{e(text)}</code> '
            f'<button type="button" class="copy" data-copy="{e(text)}">{e(label)}</button></div>')


class Page:
    def __init__(self, case):
        self.c = case
        self.out = []

    def w(self, *parts):
        self.out.extend(parts)

    def link(self, rid, text=None, short=True):
        if rid not in self.c.recs:
            return e(text or self.c.title(rid, short=short))
        return f'<a href="#{self.c.anchor(rid)}">{e(text or self.c.title(rid, short=short))}</a>'

    def linkify(self, text):
        """Escape product text and turn the record IDs in it into titled links."""
        parts = ID_RE.split(text or "")
        return "".join(self.link(p) if i % 2 else e(p) for i, p in enumerate(parts))

    def ids_box(self, rid, extra=()):
        c = self.c
        rev = header(c.recs.get(rid)).get("revision")
        lines = [f'<details class="ids"><summary>ID and commands</summary>',
                 f'<p>{e(KIND_NAME.get(c.kind(rid), "Record"))} ID, revision {e(rev)}:</p>', copy_line(rid, "Copy ID"),
                 '<p>Read it in full:</p>', copy_line(c.cmd("show", rid, "--depth", "full")),
                 '<p>Add a note to it (notes have no evidentiary standing; regenerate this page to see it here):</p>',
                 copy_line(c.cmd("note", "YOUR NOTE", "--on", rid))]
        for label, text in extra:
            lines += [f"<p>{e(label)}</p>", copy_line(text)]
        lines.append("</details>")
        return "".join(lines)

    def synopsis_box(self, rid):
        rec = self.c.recs.get(rid) or {}
        syn = rec.get("authored_synopsis") or {}
        latest = syn.get("latest")
        if not latest:
            return ""
        state = latest.get("state") or latest.get("freshness")
        key = "current" if state == "current" else "stale"
        ann = (latest.get("annotation_ref") or {}).get("id")
        parts = [f'<aside class="synopsis {key}" aria-label="Authored synopsis"><p class="label">Synopsis '
                 f'{badge(key)} <a href="#{self.c.anchor(ann)}">(in the synopsis list)</a></p>',
                 f'<blockquote>{e(latest.get("text"))}</blockquote>']
        if key != "current":
            parts.append(f"<p>{self.stale_reason(latest)}</p>")
        parts.append("</aside>")
        return "".join(parts)

    def stale_reason(self, binding):
        c = self.c
        ref, cur = binding.get("subject_ref") or {}, binding.get("subject_current") or {}
        out = []
        for reason in binding.get("reasons") or []:
            trig = (reason.get("trigger") or {}).get("kind", "").replace("_", " ")
            cause = (reason.get("cause") or {}).get("id")
            if cause == ref.get("id"):
                out.append(f"Stale because the {e(c.kind_name(cause).lower())} it summarizes had a {e(trig)}.")
            else:
                out.append(f"Stale because of a {e(trig)} of {self.link(cause)}.")
        if ref.get("id") and ref.get("revision") != cur.get("revision"):
            out.append(f"It was written about revision {e(ref.get('revision'))}; the record is now at revision {e(cur.get('revision'))}.")
            old = c.d["history"].get(f"{ref['id']}@{ref['revision']}")
            new = c.recs.get(ref["id"])
            if old and new:
                ob, nb = body(old), body(new)
                rows = [k for k in sorted(set(ob) | set(nb)) if ob.get(k) != nb.get(k)]
                if rows:
                    out.append(f'<details><summary>What changed ({e(", ".join(r.replace("_", " ") for r in rows))})</summary><dl class="diff">')
                    for k in rows:
                        out.append(f"<dt>{e(k.replace('_', ' '))}</dt><dd><span class='was'>Was:</span> {self.plain(ob.get(k))}<br>"
                                   f"<span class='now'>Now:</span> {self.plain(nb.get(k))}</dd>")
                    out.append("</dl></details>")
        if binding.get("replaced_by"):
            out.append(f"Replaced by {self.link(binding['replaced_by'].get('id'))}.")
        return " ".join(out) or "The product marks it stale but gives no reason."

    def plain(self, value):
        if value in (None, [], ""):
            return "<em>nothing</em>"
        if isinstance(value, list):
            return "; ".join(self.plain(v) for v in value)
        if isinstance(value, dict) and value.get("id"):
            return self.link(value["id"])
        if isinstance(value, dict):
            return e(json.dumps(value))
        return e(value)

    def backlinks(self, rid, exclude=()):
        rows = []
        for src, field in self.c.incoming.get(rid, []):
            if (self.c.retro_by_id.get(src) or {}).get("status") == "superseded":
                continue  # history; shown under Retrospectives
            if src in exclude or any(field == s or field.startswith(s + ".") or field.endswith("." + s) for s in SKIP_FIELDS):
                continue
            phrase = FIELD_PHRASE.get(field) or FIELD_PHRASE.get(field.split(".")[-1]) or f"refers to it ({field.replace('_', ' ')})"
            kind = self.c.kind_name(src)
            lead = "" if self.c.title(src).lower().startswith(kind.lower()) else e(kind) + " "
            rows.append(f"<li>{lead}{self.link(src)} {e(phrase)}.</li>")
        if not rows:
            return ""
        return f'<div class="backlinks"><p class="label">Where this is used</p><ul>{"".join(dict.fromkeys(rows))}</ul></div>'

    def excerpt(self, oid, compact=False):
        c = self.c
        ob = body(c.recs.get(oid))
        basis = ob.get("basis") or {}
        art = (basis.get("artifact_ref") or {}).get("id")
        src = (body(c.recs.get(art)).get("source") or {}).get("id")
        read = c.d["excerpts"].get(oid) or {}
        text = (read.get("excerpt") or {}).get("text")
        quote = (basis.get("text_quote") or {})
        qstate = quote.get("state")
        lines = None
        for cit in c.d["brief"].get("citations", []):
            if cit.get("observation") == oid:
                lines = cit.get("lines")
        where = f"line {lines['start']}" if lines and lines["start"] == lines["end"] else (f"lines {lines['start']}–{lines['end']}" if lines else None)
        out = [f'<figure class="excerpt"><figcaption>Exact text from {self.link(src) if src else "the source"}'
               f'{", " + e(where) if where else ""}</figcaption>']
        if text is not None:
            out.append(f"<pre>{e(text)}</pre>")
        else:
            out.append("<p><em>The bytes could not be read back.</em></p>")
        head = ((c.d["csv_headers"].get(art) or {}).get("excerpt") or {}).get("text") if art else None
        # The column names are the first line that is not a # comment.
        hdr = next((ln for ln in (head or "").splitlines() if ln.strip() and not ln.lstrip().startswith("#")), None)
        if hdr and text and hdr.strip() != text.strip():
            out.append(f'<p class="secondary">Column names in that file: <code>{e(hdr.strip())}</code></p>')
        if not compact:
            sel = (basis.get("selector") or {})
            s = sel.get("selector") or {}
            out.append('<details class="secondary"><summary>Selector and file</summary><ul>'
                       f"<li>Selector: {e(s.get('type'))} {e(s.get('start'))}–{e(s.get('end'))}, check {badge(sel.get('validation') or 'unknown')}</li>"
                       f"<li>Quote: {badge(qstate or 'unknown')}</li>"
                       f"<li>File: {self.link(art)}</li>"
                       f"<li>Read the bytes yourself:</li></ul>"
                       + copy_line(f"echo {shlex.quote(json.dumps({k: sel[k] for k in ('artifact_digest', 'schema_version', 'selector') if k in sel}))} | "
                                   + c.cmd("evidence", "read", art or "", "--selector-file", "-"))
                       + "</details>")
        out.append("</figure>")
        return "".join(out)

    def obs_line(self, oid, role=None):
        c = self.c
        rec = c.recs.get(oid) or {}
        validity = (rec.get("measurement_validity") or {}).get("state") or body(rec).get("validity") or "unknown"
        role_txt = f'<span class="role">{e(role)}:</span> ' if role else ""
        return (f'<li class="obs-line">{role_txt}{badge(validity)} {self.link(oid)}'
                f'{self.excerpt(oid, compact=True)}</li>')

    # ---- sections ------------------------------------------------------
    def render(self):
        c = self.c
        brief = c.d["brief"]
        title = brief["case"].get("title") or "Case"
        self.w("<!doctype html><html lang='en'><head><meta charset='utf-8'>",
               "<meta name='viewport' content='width=device-width, initial-scale=1'>",
               f"<title>{e(title)}</title><style>{CSS}</style></head><body>",
               "<a class='skip' href='#summary'>Skip to the summary</a>",
               f"<header class='top'><p class='kicker'>Case viewer prototype · read only</p><h1>{e(title)}</h1>",
               f"<p class='snapshot'>As recorded at step {e(brief['snapshot']['sequence'])} of the case journal. "
               f"This page is a snapshot: it does not change when the case does. <a href='#about'>About this page</a></p></header>",
               "<nav aria-label='Sections'><ul>")
        for anchor, name in SECTIONS:
            self.w(f"<li><a href='#{anchor}'>{e(name)}</a></li>")
        self.w("</ul></nav><main>")
        self.summary()
        self.conclusions()
        self.explanations()
        self.tests()
        self.evidence()
        self.synopses()
        self.reviews()
        self.retrospectives()
        self.next_steps()
        self.sources()
        self.glossary()
        self.about()
        self.w(f"</main><script>{JS}</script></body></html>")
        return "".join(self.out)

    def current_conclusions(self):
        return [r for r in self.c.ids("concl") if self.c.state(r) not in ("rejected", "superseded", "retracted")]

    def summary(self):
        c, brief = self.c, self.c.d["brief"]
        case = brief["case"]
        cb = body(c.recs.get(c.case_id))
        self.w("<section id='summary' aria-labelledby='h-summary'><h2 id='h-summary'>Summary</h2>")
        # The question
        self.w("<div class='card lead'><h3>The question</h3>",
               f"<p class='big'>{e(cb.get('objective') or case.get('summary'))}</p>",
               f"<p>Scope: {e((case.get('scope') or {}).get('value'))}</p><ul>")
        for q in c.ids("q"):
            qb = body(c.recs[q])
            self.w(f"<li>{badge(qb.get('disposition') or c.state(q))} {self.link(q, short=False)}</li>")
        self.w("</ul></div>")
        # Current conclusion
        cur = self.current_conclusions()
        self.w("<div class='card lead'><h3>Current conclusion</h3>")
        if not cur:
            self.w("<p>No current conclusion is recorded.</p>")
        for rid in cur:
            rec, b = c.recs[rid], body(c.recs[rid])
            fresh = (rec.get("freshness") or {}).get("effective") or "unknown"
            self.w(f"<p class='big'>{e(b.get('statement'))}</p>",
                   f"<p>{badge(c.state(rid))} {badge(fresh)}</p>",
                   f"<p><strong>Scope:</strong> {e(b.get('scope'))}</p>",
                   f"<p><strong>What it means in practice:</strong> {e(b.get('significance'))}</p>",
                   f"<p><a href='#{c.anchor(rid)}'>Follow the evidence for this conclusion</a></p>")
        open_q = [q for q in c.ids("q") if body(c.recs[q]).get("disposition") == "open"]
        if cur and open_q:
            self.w(f"<p class='note'>{derived()} The case still records {len(open_q)} question(s) as open, "
                   "although a conclusion is validated; nothing links the conclusion to the question it answers.</p>")
        rejected = [r for r in c.ids("concl") if r not in cur]
        if rejected:
            self.w(f"<p class='secondary'>{len(rejected)} earlier conclusion(s) were rejected or superseded; "
                   "they are listed, collapsed, under <a href='#conclusions'>Conclusions</a>.</p>")
        self.w("</div>")
        # Strongest contradiction / caveat
        self.w("<div class='card lead warn'><h3>Strongest contradiction or caveat</h3>")
        mc = (brief.get("material_caveat") or {}).get("value")
        if mc:
            self.w(f"<p class='big'>{e(mc)}</p>")
        refs = [r.get("id") for r in (brief.get("contradiction") or {}).get("references") or []]
        if refs:
            self.w("<p>The recorded contradiction:</p><ul class='plain'>")
            for r in refs:
                self.w(self.obs_line(r) if r.startswith("obs_") else f"<li>{self.link(r)}</li>")
            self.w("</ul>")
        if not mc and not refs:
            self.w("<p>No contradiction or material caveat is recorded.</p>")
        self.w("</div>")
        # Blocked
        self.w("<div class='card lead'><h3>What is blocked, and why</h3><ul>")
        any_blocked = False
        for rid in c.ids("run"):
            tk, why = c.test_kinds[rid]
            if tk in ("t_blocked", "t_failed"):
                any_blocked = True
                rb = body(c.recs[rid])
                self.w(f"<li>{badge(tk)} <a href='#{c.anchor(rid)}'>{e(c.title(rid))}</a>")
                if rb.get("environment"):
                    self.w(f" <span class='secondary'>({e(rb['environment'])})</span>")
                reasons = [o for o, _ in c.run_observations(rid)]
                if reasons:
                    self.w("<br>What the record says: " + "; ".join(f"“{e(c.title(o))}”" for o in reasons))
                self.w("</li>")
        for g in c.d["frontier"]["gaps"]:
            if g.get("status") == "blocked_by_quality":
                any_blocked = True
                subj = [s.get("id") for s in g.get("subject_refs") or []]
                self.w(f"<li>{badge('invalid')} " + ", ".join(self.link(s) for s in subj)
                       + f"<br>{e(plain_gap(c, g))}</li>")
        if not any_blocked:
            self.w("<li>Nothing is recorded as blocked.</li>")
        self.w("</ul></div>")
        # Next
        self.w(f"<div class='card lead'><h3>What to do next {derived('Translated by this viewer from the product next and frontier output; the commands are the product own.')}</h3><ol>")
        for rec in (c.d["next"] or {}).get("recommendations", []):
            self.w(f"<li>{plain_next(self, rec)}</li>")
        self.w("</ol>")
        sod = (c.d["next"] or {}).get("stop_or_defer")
        if sod:
            self.w(f"<p><strong>Or stop here.</strong> {e(sod.get('reason'))} You could:</p><ul>")
            for alt in sod.get("alternatives", []):
                self.w(f"<li>{e(alt.get('purpose'))}<details class='ids'><summary>Command</summary>"
                       f"{copy_line(c.argv(alt.get('schema_argv', [])))}</details></li>")
            self.w("</ul>")
        self.w("<p><a href='#next'>All open gaps</a></p>")
        self.w("<details class='ids'><summary>The product's own next command</summary>"
               f"{copy_line(c.cmd('next'))}</details></div>")
        fr = brief.get("freshness") or {}
        if fr.get("effective") and fr.get("effective") != "current":
            affected = [a.get("id") for a in (fr.get("overview") or {}).get("affected", [])]
            self.w(f"<p class='note'>Case freshness: {badge(fr['effective'])}. Affected: "
                   + ", ".join(self.link(a) for a in affected) + ".</p>")
        self.w("</section>")

    def conclusions(self):
        c = self.c
        self.w("<section id='conclusions' aria-labelledby='h-concl'><h2 id='h-concl'>Conclusions and their evidence</h2>",
               "<p class='intro'>Each conclusion leads to what supports or contradicts it, then to the exact text of each observation. "
               "Every name is a link; your browser's Back button returns here.</p>")
        cur = self.current_conclusions()
        for rid in cur:
            self.conclusion_card(rid)
        old = [r for r in c.ids("concl") if r not in cur]
        if old:
            self.w("<h3>Rejected or superseded conclusions</h3>")
        for rid in old:
            b = body(c.recs[rid])
            succ = (b.get("successor_ref") or {}).get("id")
            self.w(f"<details class='old' id='{c.anchor(rid)}'><summary>{badge(c.state(rid))} {e(c.title(rid))}</summary>")
            if succ:
                self.w(f"<p>Replaced by {self.link(succ)}.</p>")
            elif cur:
                self.w(f"<p>{derived('The product records no successor for this conclusion; the viewer points to the current one.')} "
                       f"The product names no replacement. The current conclusion is {self.link(cur[0])}.</p>")
            if b.get("change_reason"):
                self.w(f"<p><strong>Why it changed:</strong> {e(b['change_reason'])}</p>")
            if b.get("disposition_evidence_refs"):
                self.w("<p>Evidence used to reject it:</p><ul class='plain'>")
                for r in b["disposition_evidence_refs"]:
                    self.w(self.obs_line(r["id"]))
                self.w("</ul>")
            self.conclusion_body(rid)
            self.w(self.ids_box(rid), "</details>")
        self.w("</section>")

    def conclusion_card(self, rid):
        c = self.c
        rec = c.recs[rid]
        fresh = (rec.get("freshness") or {}).get("effective") or "unknown"
        self.w(f"<article class='card' id='{c.anchor(rid)}'><h3>{e(c.title(rid))}</h3>",
               f"<p>{badge(c.state(rid))} {badge(fresh)}</p>", self.synopsis_box(rid))
        self.conclusion_body(rid)
        self.w(self.ids_box(rid, [("Walk its evidence chain:", c.cmd("explain", rid))]), "</article>")

    def conclusion_body(self, rid):
        c = self.c
        rec, b = c.recs[rid], body(c.recs[rid])
        self.w(f"<p><strong>Scope:</strong> {e(b.get('scope'))}</p>")
        if b.get("significance"):
            self.w(f"<p><strong>What it means in practice:</strong> {e(b['significance'])}</p>")
        ct = b.get("causal_test")
        if ct:
            fb = ct.get("failure_boundary") or {}
            self.w(f"<h4>The deciding test</h4><p>Changed one thing ({e(str(ct.get('variable', '')).replace('_', ' '))}) and read the result "
                   f"before, with the change, and after undoing it. It counts as an effect if the reading is {e(str(fb.get('operator', '')).replace('_', ' '))} "
                   f"{e(fb.get('value'))} {e(fb.get('unit'))}. The cause tested: {self.link((ct.get('factor_ref') or {}).get('id'))}.</p><ul class='plain'>")
            for role, name in (("baseline", "Before"), ("treatment", "With the change"), ("reversal", "Change undone")):
                if ct.get(role):
                    self.w(self.obs_line(ct[role]["id"], name))
            self.w("</ul>")
        sup = [r["id"] for r in b.get("support_refs") or []]
        causal = {(ct or {}).get(k, {}).get("id") for k in ("baseline", "treatment", "reversal")}
        rest = [r for r in sup if r not in causal]
        if rest:
            self.w(f"<h4>{'Other supporting evidence' if ct else 'Supporting evidence'}</h4><ul class='plain'>")
            for r in rest:
                self.w(self.obs_line(r))
            self.w("</ul>")
        con = [r["id"] for r in b.get("contradiction_refs") or []]
        self.w(f"<h4 id='caveats-{rid}'>Contradictions and caveats</h4>")
        if con:
            self.w("<ul class='plain'>")
            for r in con:
                self.w(self.obs_line(r, "Contradiction"))
            self.w("</ul>")
        caveats = b.get("caveats") or []
        if caveats:
            self.w("<ul>" + "".join(f"<li>{e(x)}</li>" for x in caveats) + "</ul>")
        if not con and not caveats:
            self.w("<p>None recorded.</p>")
        conf = rec.get("confidence") or {}
        concerns = conf.get("computed_concerns") or []
        if concerns:
            self.w(f"<p>Confidence: <strong>{e(str(conf.get('level', 'unknown')).replace('_', ' '))}</strong>. Concerns the product computed:</p><ul>"
                   + "".join(f"<li>{e(x.get('detail'))}</li>" for x in concerns) + "</ul>")
        rev = (b.get("review_ref") or {}).get("id")
        reviews = [s for s, f in c.incoming.get(rid, []) if s.startswith("rev_") and f == "subject_ref"]
        if rev or reviews:
            self.w("<h4>Reviews</h4><ul>")
            for r in dict.fromkeys(([rev] if rev else []) + reviews):
                self.w(f"<li>{badge(body(c.recs.get(r)).get('verdict') or c.state(r))} {self.link(r)}</li>")
            self.w("</ul>")

    def explanations(self):
        c = self.c
        self.w("<section id='explanations' aria-labelledby='h-hyp'><h2 id='h-hyp'>Explanations considered</h2>",
               "<p class='intro'>The product calls these hypotheses. Live ones first; ruled-out ones are collapsed.</p>")
        live = [h for h in c.ids("hyp") if not str(c.state(h)).startswith("rejected")]
        dead = [h for h in c.ids("hyp") if h not in live]
        for h in live:
            self.w(f"<article class='card' id='{c.anchor(h)}'>")
            self.hyp_body(h)
            self.w("</article>")
        if dead:
            self.w("<h3>Ruled out</h3>")
        for h in dead:
            repl = [s for s, f in c.incoming.get(h, []) if s.startswith("hyp_") and f in ("alternative_to", "rival_refs") and s in live]
            self.w(f"<details class='old' id='{c.anchor(h)}'><summary>{badge(c.state(h))} {e(c.title(h))}</summary>")
            if repl:
                self.w(f"<p>{derived('The product names this as a rival; the viewer treats the live rival as its replacement.')} "
                       f"The explanation still in play instead: {self.link(sorted(set(repl))[0])}.</p>")
            self.hyp_body(h, heading=False)
            self.w("</details>")
        self.w("</section>")

    def hyp_body(self, h, heading=True):
        c = self.c
        b = body(c.recs[h])
        if heading:
            self.w(f"<h3>{e(c.title(h))}</h3><p>{badge(c.state(h))}</p>")
        self.w(self.synopsis_box(h))
        if b.get("applicability"):
            self.w(f"<p><strong>Applies to:</strong> {e(b['applicability'])}</p>")
        if b.get("possible_falsifiers"):
            self.w("<p><strong>What would rule it out:</strong></p><ul>" + "".join(f"<li>{e(x)}</li>" for x in b["possible_falsifiers"]) + "</ul>")
        assess = [a for a in c.ids("assess") if (body(c.recs[a]).get("subject_ref") or {}).get("id") == h]
        if assess:
            self.w("<h4>How the evidence was weighed</h4>")
            for a in assess:
                ab = body(c.recs[a])
                self.w(f"<div class='assess' id='{c.anchor(a)}'><p>{badge(ab.get('relation'))} {badge(ab.get('status') or c.state(a))} {e(ab.get('rationale'))}</p>")
                ev = [r["id"] for r in ab.get("evidence_refs") or []]
                if ev:
                    self.w(f"<details><summary>The {len(ev)} piece(s) of evidence it weighs</summary><ul class='plain'>")
                    for r in ev:
                        self.w(self.obs_line(r) if r.startswith("obs_") else f"<li>{self.link(r)}</li>")
                    self.w("</ul></details>")
                self.w(self.ids_box(a), "</div>")
        else:
            self.w("<p class='note'>No assessment weighs any evidence for or against this explanation yet.</p>")
        self.w(self.ids_box(h))

    def tests(self):
        c = self.c
        self.w("<section id='tests' aria-labelledby='h-tests'><h2 id='h-tests'>Tests, grouped by kind of result</h2>",
               f"<p class='intro'>{derived()} The product calls these runs and records, for each, whether it ran, whether evidence came back and whether that evidence is valid. "
               "This viewer groups them by combining those fields with the coverage plan and the assessments that cite each result. "
               "The reason for each placement is shown with it.</p>")
        order = ["t_positive", "t_negative", "t_invalid", "t_failed", "t_blocked", "t_other"]
        for key in order:
            members = [r for r in c.ids("run") if c.test_kinds[r][0] == key]
            if not members:
                continue
            lab, _, _, meaning = STATUS[key]
            self.w(f"<h3>{badge(key)} <span class='count'>{len(members)}</span></h3><p class='definition'>{e(lab)}: {e(meaning)}</p>")
            for r in members:
                rb = body(c.recs[r])
                self.w(f"<article class='card' id='{c.anchor(r)}'><h4>{e(c.title(r))}</h4>",
                       f"<p class='why'>Why this group: {e(c.test_kinds[r][1])}</p>",
                       f"<p class='secondary'>Ran: {badge(rb.get('execution_status') or 'unknown')} Evidence: {badge(rb.get('evidence_completeness') or 'unknown')} "
                       f"Validity: {badge(rb.get('evidence_validity') or 'unknown')}</p>")
                if rb.get("environment"):
                    self.w(f"<p class='secondary'>Where: {e(rb['environment'])}</p>")
                obs = c.run_observations(r)
                if obs:
                    self.w("<p>What it produced:</p><ul class='plain'>")
                    for o, how in obs:
                        self.w(self.obs_line(o, None if how == "run_ref" else "From a file attached to this test"))
                    self.w("</ul>")
                for cov, cell in c.cells_for([r, *[o for o, _ in obs]]):
                    at = ", ".join(f"{k}: {v.replace('_', ' ')}" for k, v in (cell.get("at") or {}).items())
                    self.w(f"<p class='secondary'>Coverage cell ({e(at)}): {e(cell.get('state', '').replace('_', ' '))}. {e(cell.get('result'))}</p>")
                self.w(self.backlinks(r, exclude=[o for o, _ in obs]), self.ids_box(r), "</article>")
        # Coverage plans
        for cov in c.coverage:
            cv = cov["coverage"]
            aid = cov["id"]
            self.w(f"<article class='card' id='{c.anchor(aid)}'><h3>Coverage plan: {e(cv.get('title'))}</h3>",
                   f"<p>{e((cv.get('percentage') or {}).get('statement'))}</p>")
            self.coverage_table(cv)
            self.w(self.ids_box(aid), "</article>")
        # Plans
        self.w("<h3>Plans</h3><p class='intro'>The product calls these inquiries.</p>")
        for q in c.ids("inq"):
            qb = body(c.recs[q])
            self.w(f"<article class='card' id='{c.anchor(q)}'><h4>{e(c.title(q))}</h4><p>{badge(qb.get('lifecycle') or 'unknown')} "
                   f"({e((qb.get('inquiry') or {}).get('mode'))})</p><p><strong>Method:</strong> {e(qb.get('method'))}</p>")
            if qb.get("controls"):
                self.w(f"<p><strong>Controls:</strong> {e('; '.join(qb['controls']))}</p>")
            if qb.get("limits"):
                self.w(f"<p><strong>Limits:</strong> {e('; '.join(qb['limits']))}</p>")
            self.w(self.backlinks(q), self.ids_box(q), "</article>")
        self.w("</section>")

    def coverage_table(self, cv):
        cells = cv.get("cells") or []
        dims = {}
        for cell in cells:
            for k, v in (cell.get("at") or {}).items():
                dims.setdefault(k, [])
                if v not in dims[k]:
                    dims[k].append(v)
        for s in cv.get("untested_sample") or []:
            for k, v in s.items():
                dims.setdefault(k, [])
                if v not in dims[k]:
                    dims[k].append(v)
        if len(dims) != 2:
            self.w("<ul>" + "".join(f"<li>{e(cell.get('at'))}: {e(cell.get('state'))}</li>" for cell in cells) + "</ul>")
            return
        (rk, rows), (ck, cols) = list(dims.items())
        lookup = {(cell["at"].get(rk), cell["at"].get(ck)): cell for cell in cells}
        self.w(f"<div class='scroll'><table><caption>Rows: {e(rk)}. Columns: {e(ck)}.</caption><thead><tr><th scope='col'>{e(rk)}</th>")
        for col in cols:
            self.w(f"<th scope='col'>{e(col.replace('_', ' '))}</th>")
        self.w("</tr></thead><tbody>")
        for row in rows:
            self.w(f"<tr><th scope='row'>{e(row.replace('_', ' '))}</th>")
            for col in cols:
                cell = lookup.get((row, col))
                if not cell:
                    self.w("<td>untested</td>")
                    continue
                refs = " ".join(self.link(r["id"], "→ record") for r in cell.get("record_refs") or [])
                why = cell.get("exclusion_reason")
                self.w(f"<td>{e(cell.get('state', '').replace('_', ' '))}{(' (' + e(why) + ')') if why else ''} {refs}</td>")
            self.w("</tr>")
        self.w("</tbody></table></div>")

    def evidence(self):
        c = self.c
        self.w("<section id='evidence' aria-labelledby='h-ev'><h2 id='h-ev'>Evidence: every observation</h2>",
               "<p class='intro'>Each observation with the exact text it cites and where it is used. Invalid readings come last.</p>")
        def validity(o):
            return (c.recs[o].get("measurement_validity") or {}).get("state") or body(c.recs[o]).get("validity") or "unknown"
        obs = sorted(c.ids("obs"), key=lambda o: (validity(o) == "invalid", c.seq(o)))
        for o in obs:
            rec, ob = c.recs[o], body(c.recs[o])
            self.w(f"<article class='card' id='{c.anchor(o)}'><h3>{e(c.title(o))}</h3>",
                   f"<p>{badge(validity(o))} {badge(c.state(o))} <span class='secondary'>{e(ob.get('evidence_kind'))}</span></p>",
                   self.excerpt(o))
            if ob.get("extraction_method"):
                self.w(f"<p><strong>How it was read:</strong> {e(ob['extraction_method'])}</p>")
            if ob.get("limitations"):
                self.w(f"<p><strong>Limits:</strong> {e('; '.join(ob['limitations']))}</p>")
            for j in ((ob.get("measurement_assessment") or {}).get("judgments") or []):
                self.w(f"<p><strong>Judged {e(j.get('validity'))}:</strong> {e(j.get('rationale'))}</p>")
            run = (ob.get("run_ref") or {}).get("id")
            if run:
                self.w(f"<p>From the test {self.link(run)} ({badge(c.test_kinds.get(run, ('t_other',))[0])}).</p>")
            for concl, field in c.incoming.get(o, []):
                if field == "contradiction_refs" and concl.startswith("concl_"):
                    self.w(f"<p class='note'>This is a contradiction of {self.link(concl)}. <a href='#caveats-{concl}'>Back to the caveats it bears on</a>.</p>")
            self.w(self.backlinks(o), self.ids_box(o), "</article>")
        self.w("</section>")

    def synopses(self):
        c = self.c
        self.w("<section id='synopses' aria-labelledby='h-syn'><h2 id='h-syn'>All synopses</h2>",
               "<p class='intro'>Short summaries someone wrote about a record. They are editorial, not evidence. "
               "A stale one no longer describes its record; read the record instead.</p>")
        anns = [a for a in c.ids("ann") if body(c.recs[a]).get("role") == "synopsis"]
        if not anns:
            self.w("<p>No synopses are recorded.</p>")
        for a in anns:
            sb = c.recs[a].get("synopsis_binding") or {}
            key = "current" if sb.get("state") == "current" else "stale"
            subj = (sb.get("subject_ref") or {}).get("id")
            self.w(f"<article class='card' id='{c.anchor(a)}'><p>{badge(key)} About {e(KIND_NAME.get(c.kind(subj), ''))} {self.link(subj)}</p>",
                   f"<blockquote>{e(body(c.recs[a]).get('content', {}).get('text'))}</blockquote>",
                   f"<p class='secondary'>Written by {e(sb.get('recorded_by'))}.</p>")
            if key != "current":
                self.w(f"<p>{self.stale_reason(sb)}</p>")
            self.w(self.ids_box(a), "</article>")
        notes = [a for a in c.ids("ann") if body(c.recs[a]).get("role") not in ("synopsis",) and not c.recs[a].get("coverage")]
        self.w("<h3>Notes</h3>")
        if notes:
            for a in notes:
                nb = body(c.recs[a])
                subj = [s.get("id") for s in nb.get("subject_refs") or []]
                self.w(f"<article class='card' id='{c.anchor(a)}'><blockquote>{e((nb.get('content') or {}).get('text'))}</blockquote>"
                       f"<p class='secondary'>On {', '.join(self.link(s) for s in subj) or 'the case'}; by {e(header(c.recs[a]).get('recorded_by'))}.</p>"
                       f"{self.ids_box(a)}</article>")
        else:
            self.w("<p>No notes were found at this snapshot.</p>")
        self.w("<p class='secondary'>To add a note, run the command below, then regenerate this page; this page does not update by itself.</p>",
               copy_line(c.cmd("note", "YOUR NOTE", "--on", "RECORD_ID")), "</section>")

    def reviews(self):
        c = self.c
        self.w("<section id='reviews' aria-labelledby='h-rev'><h2 id='h-rev'>Reviews and blindspot challenges</h2>",
               "<p class='intro'>Most recent first, by the order the case journal accepted them.</p>")
        revs = sorted(c.ids("rev"), key=c.seq, reverse=True)
        latest_bs = next((r for r in revs if body(c.recs[r]).get("kind") == "blindspot"), None)
        for r in revs:
            rb = body(c.recs[r])
            kind = rb.get("kind")
            tag = " <span class='latest'>Latest blindspot challenge</span>" if r == latest_bs else ""
            self.w(f"<article class='card' id='{c.anchor(r)}'><h3>{e('Blindspot challenge' if kind == 'blindspot' else str(kind).capitalize() + ' review')}: {e(c.title(r))}{tag}</h3>",
                   f"<p>{badge(rb.get('verdict') or 'unknown')} {badge(c.state(r))} on {self.link((rb.get('subject_ref') or {}).get('id'))}</p>")
            if rb.get("scope_examined"):
                self.w(f"<p><strong>Looked at:</strong> {e(rb['scope_examined'])}</p>")
            for g in rb.get("gaps") or []:
                self.w(f"<p><strong>Gap found:</strong> {e(g)}</p>")
            for g in rb.get("novel_gaps") or []:
                refs = ", ".join(self.link(x["id"]) for x in g.get("record_refs") or [])
                self.w(f"<p><strong>New gap raised:</strong> {e(g.get('statement'))} {('Recorded as ' + refs) if refs else ''}</p>")
            if rb.get("caveats"):
                self.w("<p><strong>Reviewer caveats:</strong></p><ul>" + "".join(f"<li>{e(x)}</li>" for x in rb["caveats"]) + "</ul>")
            disp = rb.get("gap_dispositions") or []
            if disp:
                self.w(f"<details><summary>Audit findings it accepted ({len(disp)})</summary><ul>"
                       + "".join(f"<li>{e(d.get('check_id'))}: {e(d.get('disposition'))}</li>" for d in disp) + "</ul></details>")
            ctx = rb.get("context") or {}
            if ctx:
                yn = {True: "yes", False: "no", None: "not recorded"}
                self.w(f"<p class='secondary'>Independence: saw the original conclusion: {yn.get((ctx.get('saw_original_conclusion') or {}).get('value'))}; "
                       f"gathered new evidence: {yn.get((ctx.get('gathered_new_evidence') or {}).get('value'))}; shares material with the author: {e(ctx.get('dependencies'))}.</p>")
            self.w(self.ids_box(r), "</article>")
        bs = c.d["blindspots"] or {}
        self.w("<h3>Structural audit at this snapshot</h3>", f"<p>{e(bs.get('limits'))}</p><ul>")
        for chk in bs.get("checks") or []:
            subj = [s.get("id") for s in chk.get("subject_refs") or []]
            self.w(f"<li>{e(chk.get('why') or chk.get('check_id'))} <span class='secondary'>({e(chk.get('severity'))}; on "
                   + ", ".join(self.link(s) for s in subj) + ")</span></li>")
        self.w("</ul>", "<details class='ids'><summary>Command</summary>", copy_line(c.cmd("blindspots")), "</details></section>")

    def retrospectives(self):
        c = self.c
        self.w("<section id='retros' aria-labelledby='h-retro'><h2 id='h-retro'>Retrospectives and lessons</h2>",
               f"<p class='intro'>{e((c.d['retrospective'] or {}).get('notice'))}</p>")
        retros = (c.d["retrospective"] or {}).get("retrospectives", [])
        current = [r for r in retros if r.get("status") != "superseded"]
        old = [r for r in retros if r.get("status") == "superseded"]
        for r in current:
            self.w(f"<article class='card' id='{c.anchor(r['id'])}'><h3>Current retrospective</h3>")
            self.retro_body(r)
            self.w("</article>")
        for r in old:
            succ = (r.get("successor_ref") or {}).get("id")
            self.w(f"<details class='old' id='{c.anchor(r['id'])}'><summary>{badge('superseded')} Older retrospective (step {e((r.get('snapshot') or {}).get('sequence'))})</summary>",
                   f"<p>Replaced by {self.link(succ, 'the current retrospective') if succ else 'a newer one'}. {e(r.get('superseded_reason'))}</p>")
            self.retro_body(r)
            self.w("</details>")
        self.w("</section>")

    def retro_body(self, r):
        c = self.c
        self.w(f"<p class='secondary'>Describes the case at step {e((r.get('snapshot') or {}).get('sequence'))}.</p>")
        for name, key in (("What worked", "effective_steps"), ("What misled or failed", "invalid_or_misleading_steps")):
            steps = r.get(key) or []
            if steps:
                self.w(f"<h4>{name}</h4><ul>")
                for s in steps:
                    self.w(f"<li>{e(s.get('description'))} <span class='secondary'>(cites "
                           + ", ".join(self.link(x) for x in s.get("support_refs") or []) + ")</span></li>")
                self.w("</ul>")
        if r.get("residual_unknowns"):
            self.w("<h4>Still unknown</h4><ul>" + "".join(f"<li>{e(x)}</li>" for x in r["residual_unknowns"]) + "</ul>")
        lessons = r.get("lessons") or []
        if lessons:
            self.w(f"<h4>Lessons {derived('The product labels each lesson only as an unreviewed proposal. The supported or speculative label is worked out by this viewer from the status of each record the lesson cites.')}</h4>")
        for les in lessons:
            key, rows = c.lesson_label(les)
            self.w(f"<div class='lesson'><p class='big'>{e((les.get('guidance') or {}).get('text'))}</p>",
                   f"<p>{badge(key)} {badge(les.get('review_status') or 'unknown')}</p>",
                   f"<p><strong>Applies when:</strong> {e((les.get('applies_when') or {}).get('text'))}</p>",
                   f"<p><strong>Limits stated by its author:</strong> {e((les.get('transfer_limits') or {}).get('text'))}</p>",
                   "<p>It rests on:</p><ul>")
            for ref, st, what in rows:
                self.w(f"<li>{badge(st)} {self.link(ref)} <span class='secondary'>({e(what)})</span></li>")
            self.w("</ul></div>")
        if r.get("costs_or_constraints"):
            self.w(f"<p class='secondary'>Costs and constraints: {e(r['costs_or_constraints'])}</p>")
        self.w(self.ids_box(r["id"], [("Read all retrospectives:", c.cmd("retrospective"))]))

    def next_steps(self):
        c = self.c
        self.w("<section id='next' aria-labelledby='h-next'><h2 id='h-next'>Open gaps</h2>",
               f"<p class='intro'>{derived('Plain wording by this viewer; the product reason is shown beneath each one.')} Every gap the product's rules found, grouped by what it needs. "
               "These describe missing or stale records; they are not assignments.</p>")
        groups = {}
        for g in c.d["frontier"]["gaps"]:
            groups.setdefault(g.get("status"), []).append(g)
        for st in GAP_STATUS:
            if st not in groups:
                continue
            name, meaning = GAP_STATUS[st]
            self.w(f"<h3>{e(name)} <span class='count'>{len(groups[st])}</span></h3><p class='definition'>{e(meaning)}</p><ul>")
            for g in groups[st]:
                self.w(f"<li><p>{e(plain_gap(c, g))}</p><p class='secondary'>Product's wording: {self.linkify(g.get('reason'))}</p>")
                self.w("<p>About: " + ", ".join(self.link(s.get("id")) for s in g.get("subject_refs") or []) + "</p>")
                self.w("<details class='ids'><summary>Commands</summary>")
                for argv in g.get("inspect_argvs") or []:
                    self.w("<p>Inspect:</p>", copy_line(c.argv(argv)))
                if g.get("schema_argv"):
                    self.w(f"<p>How to record the fix ({e(g.get('suggested_operation'))}): read the schema, then submit with <code>record --input FILE</code>:</p>",
                           copy_line(c.argv(g["schema_argv"])))
                self.w(copy_line(f"{c.cmd('frontier', '--explain', g.get('gap_id'))}"), "</details></li>")
            self.w("</ul>")
        for lim in c.d["frontier"].get("limits") or []:
            self.w(f"<p class='secondary'>{e(lim)}</p>")
        self.w("</section>")

    def sources(self):
        c = self.c
        self.w("<section id='sources' aria-labelledby='h-src'><h2 id='h-src'>Sources and files</h2><ul class='plain'>")
        for s in c.ids("src"):
            sb = body(c.recs[s])
            arts = [a for a in c.ids("art") if (body(c.recs[a]).get("source") or {}).get("id") == s]
            self.w(f"<li class='card' id='{c.anchor(s)}'><h3>{e(c.title(s))}</h3><p class='secondary'>Produced by {e(sb.get('producer'))}; "
                   f"acquired by {e((sb.get('acquisition') or {}).get('method'))}.</p>")
            for lim in sb.get("verification_limits") or []:
                self.w(f"<p>Limit: {e(lim)}</p>")
            for a in arts:
                ab = body(c.recs[a])
                self.w(f"<div id='{c.anchor(a)}' class='file'><p>{e(c.title(a))}: {e(ab.get('format'))}, {e(ab.get('size_bytes'))} bytes, "
                       f"integrity {e(ab.get('integrity'))}.</p>{self.ids_box(a, [('Read the whole file:', c.cmd('evidence', 'read', a, '--whole'))])}</div>")
            self.w(self.ids_box(s), "</li>")
        self.w("</ul></section>")

    def glossary(self):
        self.w("<section id='key' aria-labelledby='h-key'><h2 id='h-key'>Status key</h2>",
               "<p class='intro'>Every status is shown as a word and a shape, never by colour alone.</p><dl class='key'>")
        for key, (lab, glyph, tone, meaning) in STATUS.items():
            self.w(f"<dt>{badge(key)}</dt><dd>{e(meaning)}{' (derived by this viewer)' if key[:2] in ('t_', 'l_') else ''}</dd>")
        self.w("</dl><h3>Words used here and in the product</h3><dl class='key'>")
        for ours, theirs in (("Test", "Run"), ("Plan", "Inquiry"), ("Explanation", "Hypothesis"), ("Step", "journal sequence number"),
                             ("Note", "annotation (narrative note)"), ("Synopsis", "annotation with the synopsis role")):
            self.w(f"<dt>{e(ours)}</dt><dd>{e(theirs)}</dd>")
        self.w("</dl></section>")

    def about(self):
        c, m = self.c, self.c.d["meta"]
        snap = m["snapshot"]
        self.w("<section id='about' aria-labelledby='h-about'><h2 id='h-about'>About this page</h2>",
               "<p>A read-only prototype. It was generated from the JSON output of read-only <code>investigation</code> commands; it reads no case files directly and can change nothing.</p>",
               f"<ul><li>Generated {e(m.get('generated_at'))} by {e(m.get('version'))}, binary sha256 <code>{e(m.get('sha256'))}</code>.</li>",
               f"<li>Case snapshot: step {e(snap['sequence'])}, head <code>{e(snap['head_hash'])}</code>.</li>",
               f"<li>Records read: {len(c.recs)}.</li></ul>",
               f"<p>Labels marked {derived()} are worked out by this viewer, not stated by the product: the test groups, the lesson labels, "
               "the plain wording of next steps and gaps, the link from a rejected conclusion or explanation to its replacement when the product records none, "
               "and the remark about open questions. Everything else is the product's own field, put into words.</p>",
               "<details class='ids'><summary>Every command this page was built from</summary><ol class='commands'>")
        for cmd in m.get("commands", []):
            self.w(f"<li><code>{e(c.argv(['investigation', *cmd['argv']]))}</code></li>")
        self.w("</ol></details></section>")


SECTIONS = [("summary", "Summary"), ("conclusions", "Conclusions"), ("explanations", "Explanations"), ("tests", "Tests"),
            ("evidence", "Evidence"), ("synopses", "Synopses & notes"), ("reviews", "Reviews"), ("retros", "Retrospectives"),
            ("next", "Open gaps"), ("sources", "Sources"), ("key", "Status key"), ("about", "About")]


def subjects(g):
    return [s.get("id") for s in g.get("subject_refs") or []]


def plain_gap(c, g):
    rule = g.get("rule_id") or ""
    subj = subjects(g)
    names = ", ".join(f"“{c.title(s, short=True)}”" for s in subj)
    if rule == "run.outcome_incomplete_or_unknown":
        rb = body(c.recs.get(subj[0])) if subj else {}
        status = {"failed": "failed", "blocked": "is blocked"}.get(rb.get("execution_status"), "is unfinished")
        return (f"The test {names} {status} and has no recorded final result. "
                "Record what became of it, or record that its result stays unknown (that is how you defer it).")
    if rule == "case.blockers_unchanged":
        items = [x for x in re.findall(ID_RE, g.get("reason", "")) if x != c.case_id]
        return ("These blockers have not moved while other work went on: "
                + "; ".join(f"“{c.title(x, short=True)}”" for x in items)
                + ". Decide whether to keep going, defer, or stop with an honest inconclusive result.")
    if rule == "hypothesis.no_assessment":
        return f"Nobody has yet weighed any evidence for or against the explanation {names}."
    if rule == "inquiry.confirmatory_plan_unfrozen":
        return f"The planned check {names} is still a draft. Lock its predictions and controls before running it, so the results cannot reshape them."
    if rule == "observation.invalid_or_missing_source_match":
        return f"The reading {names} is marked invalid, so it cannot count as evidence. Correct it only after checking the source file."
    # Rules of evaluative cases (decisions over options).
    if rule == "decision.accepted_with_unresolved_hard_cell":
        return f"The accepted decision {names} still has a must-have criterion whose comparison is unresolved. Settle that comparison, or keep the decision conditional."
    if rule == "decision.hard_criterion_cell_unknown":
        return f"The result of the comparison {names} is unknown, and it is a must-have criterion. Do not count it as a pass or a fail; find evidence that settles it."
    if rule == "decision.option_criterion_cell_missing" and len(subj) == 2:
        return f"No comparison is recorded for the option “{c.title(subj[0], short=True)}” on the criterion “{c.title(subj[1], short=True)}”."
    if rule == "review.stale_read_set":
        return f"The review {names} read records that have changed since. Re-read them and record whether its verdict still holds."
    return f"{g.get('reason')} ({names})"


# Round 5: a short imperative heading for each gap, built from its rule and subjects.
# The long plain sentence (plain_gap) stays on the gap's own screen.
def brief_name(text, words=9):
    """A short name for a record: its title cut at the first qualifier after three words."""
    t = (text or "").strip().rstrip(".")
    cuts = [i for sep in (" for ", " from ", " before ", " on ", " during ", ", ")
            for i in [t.find(sep)] if i > 0 and len(t[:i].split()) >= 3]
    if cuts:
        t = t[:min(cuts)]
    parts = t.split()
    return " ".join(parts[:words]) + ("…" if len(parts) > words else "")


def stall_info(g):
    """N blockers and the M+ steps they have stayed unchanged, from the gap's stall record."""
    items = (g.get("stall") or {}).get("journal_items") or []
    ids = list(dict.fromkeys(r.get("id") for it in items for r in it.get("refs") or [] if r.get("id")))
    since = [int(m.group(1)) for it in items for m in [re.search(r"transactions_since:(\d+)", it.get("fact") or "")] if m]
    if not ids:
        ids = [x for x in ID_RE.findall(g.get("reason") or "") if not x.startswith("case_")]
    if not since:
        m = re.search(r"at least (\d+) later", g.get("reason") or "")
        since = [int(m.group(1))] if m else []
    return {"ids": ids, "steps": min(since) if since else None}


def first_words(text, n=5):
    """The first few words of a title, with an ellipsis when it is longer."""
    parts = (text or "").strip().rstrip(".").split()
    return " ".join(parts[:n]) + ("…" if len(parts) > n else "")


def place_name(env):
    """A short place or instrument name from a test's environment field (derived), e.g.
    "Trail camera TC-40 on the pavilion roof, night of 13 October 2026" -> "trail camera"."""
    t = re.sub(r"\([^)]*\)", "", (env or "").split(",")[0]).strip()
    for sep in (" on ", " by ", " for ", " at ", " in "):
        i = t.find(sep)
        if i > 0:
            t = t[:i]
    words = [w for w in t.split() if not re.search(r"\d", w)]
    if not words:
        return None
    if len(words) == 1 or words[1][:1].islower():
        words[0] = words[0][:1].lower() + words[0][1:]
    return " ".join(words[:5])


def test_day(c, run):
    """The day a test names, e.g. "10 November", from its environment or intent."""
    b = body(c.recs.get(run))
    months = "January|February|March|April|May|June|July|August|September|October|November|December"
    for text in (b.get("environment"), (b.get("intent") or {}).get("intent")):
        m = re.search(rf"\b(\d{{1,2}} (?:{months}))\b", text or "")
        if m:
            return m.group(1)
    return None


def short_name(c, rid):
    """A short noun phrase for a record in a heading, and whether the viewer derived it from a place field."""
    k = c.kind(rid)
    b = body(c.recs.get(rid))
    names = getattr(c, "_test_names", None)
    if names is None:
        # Place, then place and day, whichever first tells the tests apart; otherwise no short name.
        names = c._test_names = {}
        runs = c.ids("run")
        place = {r: place_name(body(c.recs[r]).get("environment")) for r in runs}
        day = {r: test_day(c, r) for r in runs}
        for r in runs:
            if not place[r]:
                continue
            if sum(place[x] == place[r] for x in runs) == 1:
                names[r] = place[r]
            elif day[r] and sum(place[x] == place[r] and day[x] == day[r] for x in runs) == 1:
                names[r] = f"{place[r]}|{day[r]}"
    if k == "run" and rid in names:
        return "the {} test{}".format(*names[rid].split("|")[:1], f" on {names[rid].split('|')[1]}" if "|" in names[rid] else ""), True
    if k == "obs":
        run = (b.get("run_ref") or {}).get("id")
        if run in names:
            return "the {} reading{}".format(*names[run].split("|")[:1], f" on {names[run].split('|')[1]}" if "|" in names[run] else ""), True
    if k == "opt":
        return grid_label(c, rid, noun=True)
    if k == "crit":
        label, derived = grid_label(c, rid)
        return (label[:1].lower() + label[1:] if derived else label.lower()), derived
    return f"“{first_words(c.title(rid))}”", False


GRID_PREPS = ("through", "during", "per", "on", "for", "at", "in", "to", "from", "with", "by")
GRID_FILLER = {"a", "an", "the", "every", "each", "all", "two", "three", "four", "both"}


def grid_label(c, rid, noun=False):
    """A 2-3 word header for the comparison grid, and whether the viewer had to shorten the title (derived).
    Criteria: the measure's head word with its context, e.g. "Peak air temperature through a 4-hour power cut"
    -> "Power-cut temperature", "Volunteer handling time per session" -> "Handling time".
    Options: the verb and the last two words of its object, e.g. "Lease a reconditioned commercial reach-in
    cooler from Polar Lease" -> "Lease reach-in cooler". Falls back to the first three words."""
    full = c.title(rid)
    t = re.sub(r"\([^)]*\)", "", (full or "").split(",")[0]).strip().rstrip(".")
    words = t.split()
    if len(words) <= 3:
        return t, t != full
    keep = lambda ws: [w for w in ws if w.lower() not in GRID_FILLER and not re.search(r"\d", w)]
    cut = next((i for i, w in enumerate(words) if i and w.lower() in GRID_PREPS), None)
    label = None
    if c.kind(rid) in ("opt", "dec"):
        obj = keep(words[1:cut] if cut else words[1:])
        if obj and noun:
            return "the " + " ".join(obj[-2:]), True
        if obj:
            label = " ".join([words[0]] + obj[-2:])
    elif cut is not None:
        measure, prep = words[:cut], words[cut].lower()
        ctx = keep(words[cut + 1:])
        nxt = next((i for i, w in enumerate(words[cut + 1:]) if w.lower() in GRID_PREPS), None)
        if len(measure) == 1:
            # "Open to pantry volunteers on every distribution day": the verb and its last phrase.
            last = max(i for i, w in enumerate(words) if w.lower() in GRID_PREPS)
            tail = keep(words[last + 1:])
            label = " ".join([measure[0], words[last].lower()] + tail[-2:]) if tail else None
            if label and not label.endswith("s") and words[last].lower() == "on" and t.split()[last + 1].lower() == "every":
                label += "s"
        elif prep == "per" or not ctx:
            label = " ".join(measure[-2:])
        else:
            if nxt is not None:
                ctx = keep(words[cut + 1:cut + 1 + nxt])
            mod = "-".join([ctx[0], ctx[-1]] if len(ctx) > 1 else ctx).lower()
            label = f"{mod} {measure[-1]}"
    label = label or first_words(t, 3)
    return label[:1].upper() + label[1:], True


def gap_heading(c, g):
    """A short imperative heading for a gap, from its rule and subjects. None when no wording is written for the rule."""
    rule = g.get("rule_id") or ""
    subj = subjects(g)
    name = lambda i: short_name(c, subj[i])[0] if len(subj) > i else "it"
    if rule == "case.blockers_unchanged":
        s = stall_info(g)
        n = len(s["ids"])
        return f"Stalled: {n} blocker{'' if n == 1 else 's'} unchanged" + (f" for {s['steps']}+ steps" if s["steps"] else "")
    if rule == "run.outcome_incomplete_or_unknown" and subj:
        es = body(c.recs.get(subj[0])).get("execution_status")
        n = name(0)
        if es == "failed":
            return f"Settle the failed {n[4:]}" if n.startswith("the ") else f"Settle the failed test {n}"
        if es == "blocked":
            return f"Unblock {n}, or defer it"
        return f"Record the result of {n}"
    if rule == "hypothesis.no_assessment":
        return f"Weigh the evidence on {name(0)}"
    if rule == "inquiry.confirmatory_plan_unfrozen":
        return f"Lock the plan {name(0)} before running it"
    if rule == "observation.invalid_or_missing_source_match":
        n = name(0)
        return f"Check the invalid {n[4:]}" if n.startswith("the ") else f"Check the invalid reading {n}"
    if rule == "decision.accepted_with_unresolved_hard_cell":
        return "Settle the open must-have in the accepted decision"
    if rule == "decision.hard_criterion_cell_unknown" and subj:
        b = body(c.recs.get(subj[0]))
        crit, opt = (b.get("criterion_ref") or {}).get("id"), (b.get("option_ref") or {}).get("id")
        if crit and opt:
            return f"Settle {short_name(c, crit)[0]} for {short_name(c, opt)[0]}"
        return f"Settle the comparison {name(0)}"
    if rule == "decision.option_criterion_cell_missing" and len(subj) == 2:
        return f"Compare {short_name(c, subj[0])[0]} on {short_name(c, subj[1])[0]}"
    if rule == "review.stale_read_set":
        return f"Recheck the review {name(0)}"
    return None


def when(ts):
    """A recorded_at timestamp as people read it: 26 Nov 2026, 18:34 UTC."""
    m = re.match(r"(\d{4})-(\d{2})-(\d{2})T(\d{2}):(\d{2})", ts or "")
    if not m:
        return None
    y, mo, d, hh, mm = m.groups()
    months = "Jan Feb Mar Apr May Jun Jul Aug Sep Oct Nov Dec".split()
    return f"{int(d)} {months[int(mo) - 1]} {y}, {hh}:{mm} UTC"


def ordinal(i, n):
    if i == n - 1 and n > 1:
        return "latest"
    k = i + 1
    return f"{k}{'th' if 10 <= k % 100 <= 20 else {1: 'st', 2: 'nd', 3: 'rd'}.get(k % 10, 'th')}"


def plain_next(page, rec):
    c = page.c
    rule = rec.get("rule_id")
    gap = next((g for g in c.d["frontier"]["gaps"] if g.get("gap_id") == rec.get("gap_id")), {"rule_id": rule, "subject_refs": rec.get("subject_refs"), "reason": rec.get("purpose")})
    text = e(plain_gap(c, gap))
    subj = ", ".join(page.link(s.get("id")) for s in rec.get("subject_refs") or [])
    effect = (rec.get("decision_value") or {}).get("decision_effect")
    effect_txt = {"could_discriminate": "Doing it could change which explanation wins.",
                  "context_only": "It adds context; it would not change the conclusion by itself."}.get(effect, "")
    guide = rec.get("guide") or {}
    out = [f"<p>{text} {e(effect_txt)}</p><p class='secondary'>About: {subj}</p>"]
    out.append("<details class='ids'><summary>Exact commands</summary>")
    if rec.get("inspect_argv"):
        out += ["<p>Look at it:</p>", copy_line(c.argv(rec["inspect_argv"]))]
    if guide.get("argv"):
        out += [f"<p>Method card “{e(guide.get('title'))}” ({e(guide.get('summary'))}):</p>", copy_line(c.argv(guide["argv"]))]
    if rec.get("schema_argv"):
        out += [f"<p>How to record it ({e(rec.get('schema_operation'))}); submit with <code>record --input FILE</code>:</p>", copy_line(c.argv(rec["schema_argv"]))]
    out.append(f"<p class='secondary'>Product's wording: {page.linkify(rec.get('purpose'))}</p></details>")
    return "".join(out)


CSS = """
:root{--bg:#fbfaf7;--fg:#1d1d1b;--muted:#5d5b55;--card:#fff;--line:#d9d5cc;--link:#0b57a4;
--good:#1f6b3a;--bad:#a1261b;--warn:#8a5a00;--info:#1f4f8a;--mutedtone:#5d5b55;--hl:#fff4d6;--code:#f1efe9}
@media (prefers-color-scheme:dark){:root{--bg:#161614;--fg:#ecebe6;--muted:#aaa79e;--card:#1f1f1c;--line:#3a3934;--link:#8cc2ff;
--good:#7fd19b;--bad:#ff9a8f;--warn:#f0c36a;--info:#9cc3ff;--mutedtone:#aaa79e;--hl:#3a3220;--code:#2a2a26}}
*{box-sizing:border-box}
body{margin:0;background:var(--bg);color:var(--fg);font:16px/1.55 system-ui,-apple-system,"Segoe UI",Roboto,sans-serif}
a{color:var(--link)} a:focus-visible,button:focus-visible,summary:focus-visible,.badge:focus-visible,.derived:focus-visible{outline:3px solid var(--link);outline-offset:2px}
.skip{position:absolute;left:-999px}.skip:focus{left:8px;top:8px;background:var(--card);padding:8px;z-index:9}
header.top,main,nav{max-width:52rem;margin:0 auto;padding:0 16px}
header.top{padding-top:16px}.kicker{color:var(--muted);margin:0;font-size:.85rem;text-transform:uppercase;letter-spacing:.05em}
h1{font-size:1.7rem;line-height:1.25;margin:.2em 0}h2{font-size:1.35rem;margin-top:2.2em;border-bottom:2px solid var(--line);padding-bottom:.2em}
h3{font-size:1.1rem}h4{font-size:1rem;margin-bottom:.3em}
nav ul{list-style:none;padding:0;display:flex;flex-wrap:wrap;gap:.25em .9em;border-top:1px solid var(--line);border-bottom:1px solid var(--line);padding:.5em 0}
.card{background:var(--card);border:1px solid var(--line);border-radius:6px;padding:12px 14px;margin:12px 0}
.card.lead{border-left:5px solid var(--info)}.card.warn{border-left-color:var(--warn)}
:target{box-shadow:0 0 0 3px var(--link)}
.big{font-size:1.08rem;font-weight:600}
.intro,.definition{color:var(--muted)}.secondary{color:var(--muted);font-size:.9rem}
.note{background:var(--hl);padding:6px 10px;border-radius:4px}
.badge{display:inline-block;position:relative;border:1.5px solid currentColor;border-radius:3px;padding:0 .4em;font-size:.85rem;font-weight:600;white-space:nowrap;cursor:help;margin:1px 0}
.badge .glyph{font-weight:700}
.tone-good{color:var(--good)}.tone-bad{color:var(--bad);border-style:double;border-width:3px}.tone-warn{color:var(--warn);border-style:dashed}
.tone-info{color:var(--info)}.tone-muted{color:var(--mutedtone);border-style:dotted}
.tip{position:absolute;left:0;top:100%;z-index:5;width:max-content;max-width:min(22rem,80vw);white-space:normal;background:var(--fg);color:var(--bg);font-weight:400;padding:4px 8px;border-radius:4px;display:none}
.badge:hover .tip,.badge:focus .tip,.derived:hover .tip,.derived:focus .tip{display:block}
.derived{position:relative;font-size:.75rem;font-weight:600;border:1px dashed var(--muted);color:var(--muted);border-radius:8px;padding:0 .45em;cursor:help;vertical-align:middle}
.derived::before{content:"\\2731 "}
.excerpt{margin:.4em 0 .6em;border-left:4px solid var(--line);padding:2px 10px}
.excerpt figcaption{font-size:.85rem;color:var(--muted)}
pre{white-space:pre-wrap;word-break:break-word;background:var(--code);padding:6px 8px;border-radius:4px;margin:.3em 0;font-size:.92rem}
code{background:var(--code);padding:0 .25em;border-radius:3px;word-break:break-all;font-size:.88rem}
ul.plain{list-style:none;padding-left:0}.obs-line{margin:.5em 0}.role{font-weight:600}
details{margin:.4em 0}summary{cursor:pointer}
details.old{border:1px dashed var(--line);border-radius:6px;padding:6px 12px;margin:10px 0;color:var(--muted)}
details.old[open]{color:var(--fg)}
details.ids>summary{font-size:.85rem;color:var(--muted)}
.cmd{display:flex;gap:6px;align-items:flex-start;margin:4px 0}.cmd code{flex:1;display:block;padding:4px 6px}
button.copy{font:inherit;font-size:.8rem;padding:2px 8px;border:1px solid var(--line);background:var(--card);color:var(--fg);border-radius:4px;cursor:pointer}
.synopsis{border:1px solid var(--line);border-radius:6px;padding:6px 10px;margin:8px 0}.synopsis.stale{border-style:dashed}
.synopsis .label{margin:0;font-size:.9rem}blockquote{margin:.4em 0;padding-left:10px;border-left:3px solid var(--line);font-style:italic}
.backlinks .label{font-weight:600;margin-bottom:0}
.assess{border-top:1px solid var(--line);padding-top:6px}
.lesson{border-top:1px solid var(--line);padding-top:6px;margin-top:6px}
.count{font-size:.85rem;color:var(--muted);font-weight:400}.count::before{content:"("}.count::after{content:")"}
.latest{font-size:.8rem;border:1.5px solid var(--fg);border-radius:3px;padding:0 .4em;margin-left:.4em}
.scroll{overflow-x:auto}table{border-collapse:collapse;font-size:.9rem}th,td{border:1px solid var(--line);padding:4px 6px;text-align:left;vertical-align:top}
caption{text-align:left;color:var(--muted);font-size:.85rem}
dl.key dt{margin-top:.5em}dl.key dd{margin-left:1.2em;color:var(--muted)}
dl.diff dd{margin-left:1em}.was{color:var(--bad);font-weight:600}.now{color:var(--good);font-weight:600}
ol.commands code{font-size:.78rem}
@media (max-width:480px){body{font-size:15px}h1{font-size:1.4rem}.cmd{flex-direction:column}}
@media print{nav,.copy{display:none}details{display:block}}
"""

JS = """
(function(){
function openTarget(){var id=decodeURIComponent(location.hash.slice(1));if(!id)return;var el=document.getElementById(id);
 for(var p=el;p;p=p.parentElement){if(p.tagName==='DETAILS')p.open=true;}if(el)el.scrollIntoView();}
window.addEventListener('hashchange',openTarget);openTarget();
document.addEventListener('click',function(ev){var b=ev.target.closest('button.copy');if(!b)return;var t=b.getAttribute('data-copy');
 function done(){var o=b.textContent;b.textContent='Copied';setTimeout(function(){b.textContent=o},1500);}
 if(navigator.clipboard&&window.isSecureContext){navigator.clipboard.writeText(t).then(done,fallback);}else{fallback();}
 function fallback(){var a=document.createElement('textarea');a.value=t;document.body.appendChild(a);a.select();try{document.execCommand('copy');done();}catch(e){}a.remove();}
});
})();
"""

# --------------------------------------------------------------------------
# Variants A and B: one JSON view model, rendered in the browser by app.js.
# Record text goes into the model as plain strings; app.js sets it with
# textContent only.
# --------------------------------------------------------------------------

GAP_BADGE = {
    "ready_to_analyze": ("g_ready", "▶"), "requires_source": ("g_source", "∅"),
    "requires_external_action": ("g_external", "⏸"), "blocked_by_quality": ("g_quality", "⊘"),
    "stale_due_to_revision": ("g_stale", "◐"), "deferred": ("g_deferred", "⇥"), "resolved": ("g_resolved", "✔"),
}
for _st, (_key, _glyph) in GAP_BADGE.items():
    STATUS[_key] = (GAP_STATUS[_st][0], _glyph, "warn" if _key in ("g_external", "g_quality", "g_stale") else "info", GAP_STATUS[_st][1])


# Short display handles, a prototype of the owner's terseid crate (~/src/terseid).
# The product still uses full IDs, so commands on the page keep them.
BASE36 = "0123456789abcdefghijklmnopqrstuvwxyz"
HANDLE_KIND = {"assumption": "asm", "option": "opt", "criterion": "crit", "comparison": "cmp",
               "decision": "dec", "objection": "obj"}
HANDLES = {}


def terse_hash(text, length):
    """Port of terseid::hash: SHA-256, first 8 bytes as a big-endian u64, base36,
    truncated or left-padded with zeros; at 4+ characters at least one digit."""
    value = int.from_bytes(hashlib.sha256(text.encode()).digest()[:8], "big")
    enc, v = "", value
    while v:
        enc = BASE36[v % 36] + enc
        v //= 36
    enc = enc or "0"
    out = enc[:length] if len(enc) >= length else enc.rjust(length, "0")
    if length >= 4 and not any(ch.isdigit() for ch in out):
        out = out[:-1] + str(value % 10)
    return out


def birthday_length(count, minimum=3, maximum=8, max_prob=0.25):
    """terseid's optimal_length: the shortest length whose collision chance is below max_prob."""
    for length in range(minimum, maximum + 1):
        if 1.0 - math.exp(-(count ** 2) / (2.0 * 36 ** length)) < max_prob:
            return length
    return maximum


def make_handles(ids):
    """One hash length for the whole case: the shortest from 3 at which every
    handle is unique, and never shorter than the birthday threshold."""
    length = birthday_length(len(ids))
    while True:
        handles = {rid: f"{HANDLE_KIND.get(rid.split('_')[0], rid.split('_')[0])}-{terse_hash(rid, length)}" for rid in ids}
        if len(set(handles.values())) == len(handles):
            return handles, length
        length += 1


def hid(rid):
    """A record's route and display handle: letters, digits and hyphens only."""
    return HANDLES.get(rid) or rid.replace("_", "-")


class AppModel:
    def __init__(self, case, variant):
        self.c = case
        self.variant = variant
        self.records = {}
        self.gap_ids = {}

    # ---- block helpers --------------------------------------------------
    @staticmethod
    def text(h, v):
        return {"t": "text", "h": h, "v": v} if v else None

    @staticmethod
    def items(h, values):
        values = [v for v in values or [] if v]
        return {"t": "list", "h": h, "v": values} if values else None

    def refs(self, h, ids, roles=None, ex=False, empty=None):
        rows = []
        for i, rid in enumerate(ids):
            if not rid:
                continue
            rows.append({"id": hid(rid), "role": (roles[i] if roles else None), "ex": ex})
        if not rows:
            return {"t": "text", "h": h, "v": empty} if empty else None
        return {"t": "refs", "h": h, "v": rows}

    def rich(self, text):
        parts = ID_RE.split(text or "")
        return [{"id": hid(p)} if i % 2 else p for i, p in enumerate(parts) if p]

    def derived(self, h, v, note):
        return {"t": "derived", "h": h, "v": v, "note": note}

    def build(self):
        c = self.c
        handles, self.handle_length = make_handles(sorted(c.recs))
        HANDLES.clear()
        HANDLES.update(handles)
        for rid in c.recs:
            self.records[hid(rid)] = self.record(rid)
        for i, g in enumerate(c.d["frontier"]["gaps"], 1):
            self.gap_ids[g["gap_id"]] = f"gap-{i}"
        for g in c.d["frontier"]["gaps"]:
            self.records[self.gap_ids[g["gap_id"]]] = self.gap_record(g)
        stop = self.stop_record()
        if stop:
            self.records["stop-or-defer"] = stop
        for rec in self.records.values():
            rec["blocks"] = [b for b in rec["blocks"] if b]
        return {
            "variant": self.variant,
            "meta": self.meta(),
            "status": {k: list(v) for k, v in STATUS.items()},
            "records": self.records,
            "sections": self.sections(),
            "summary": self.summary(),
        }

    def meta(self):
        m, c = self.c.d["meta"], self.c
        return {"title": c.d["brief"]["case"].get("title") or "Case", "sequence": m["snapshot"]["sequence"],
                "head": m["snapshot"]["head_hash"], "version": m.get("version"), "sha256": m.get("sha256"),
                "generated": m.get("generated_at"), "records": len(c.recs),
                "handleLength": self.handle_length,
                "words": [[ours, theirs] for kind, ours, theirs in WORDS if kind is None or c.ids(kind)],
                "recordedAt": when(max((header(r).get("recorded_at") or "" for r in c.recs.values()), default="")),
                "commands": [c.argv(["investigation", *x["argv"]]) for x in m.get("commands", [])]}

    # ---- records --------------------------------------------------------
    def badges(self, rid):
        c, k = self.c, self.c.kind(rid)
        rec, b = c.recs.get(rid) or {}, body(c.recs.get(rid))
        if k == "concl":
            return [c.state(rid), (rec.get("freshness") or {}).get("effective") or "unknown"]
        if k == "obs":
            return [(rec.get("measurement_validity") or {}).get("state") or b.get("validity") or "unknown"]
        if k == "run":
            return [c.test_kinds[rid][0]]
        if k == "assess":
            return [b.get("relation") or "unknown"]
        if k == "inq":
            return [b.get("lifecycle") or "unknown"]
        if k == "q":
            return [b.get("disposition") or c.state(rid)]
        if k == "rev":
            return [b.get("verdict") or c.state(rid)]
        if k == "retro":
            return ["superseded" if (c.retro_by_id.get(rid) or {}).get("status") == "superseded" else "current"]
        if k == "ann" and b.get("role") == "synopsis":
            return ["current" if (rec.get("synopsis_binding") or {}).get("state") == "current" else "stale"]
        if k == "opt":
            # Chosen / Not chosen (derived) as on the decision screen, unless the product rules the option out.
            role = self.choice_role(rid)[1]
            return [c.state(rid) if c.state(rid) in OPT_OUT or not role else role]
        if k in ("hyp", "case", "dec", "asm", "obj"):
            return [c.state(rid)]
        if k == "cmp":
            return [b.get("outcome") or "unknown"]
        if k == "crit":
            return [b.get("kind") if b.get("kind") in ("hard", "soft") else c.state(rid)]
        return []

    def excerpt(self, oid):
        c = self.c
        ob = body(c.recs.get(oid))
        basis = ob.get("basis") or {}
        art = (basis.get("artifact_ref") or {}).get("id")
        src = (body(c.recs.get(art)).get("source") or {}).get("id")
        text = ((c.d["excerpts"].get(oid) or {}).get("excerpt") or {}).get("text")
        lines = next((cit.get("lines") for cit in c.d["brief"].get("citations", []) if cit.get("observation") == oid), None)
        where = None
        if lines:
            where = f"line {lines['start']}" if lines["start"] == lines["end"] else f"lines {lines['start']}–{lines['end']}"
        head = ((c.d["csv_headers"].get(art) or {}).get("excerpt") or {}).get("text") if art else None
        hdr = next((ln for ln in (head or "").splitlines() if ln.strip() and not ln.lstrip().startswith("#")), None)
        sel = basis.get("selector") or {}
        s = sel.get("selector") or {}
        request = {k: sel[k] for k in ("artifact_digest", "schema_version", "selector") if k in sel}
        return {"src": hid(src) if src else None, "srcTitle": c.title(src) if src else "the source", "where": where,
                "text": text, "header": hdr if hdr and text and hdr.strip() != text.strip() else None,
                "selector": f"{s.get('type')} {s.get('start')}–{s.get('end')}", "check": sel.get("validation") or "unknown",
                "quote": (basis.get("text_quote") or {}).get("state") or "unknown", "art": hid(art) if art else None,
                "cmd": f"echo {shlex.quote(json.dumps(request))} | " + c.cmd("evidence", "read", art or "", "--selector-file", "-")}

    def backlinks(self, rid, exclude=()):
        c = self.c
        ids, roles = [], []
        for src, field in c.incoming.get(rid, []):
            if (c.retro_by_id.get(src) or {}).get("status") == "superseded" or src in exclude:
                continue
            if any(field == s or field.startswith(s + ".") or field.endswith("." + s) for s in SKIP_FIELDS):
                continue
            phrase = FIELD_PHRASE.get(field) or FIELD_PHRASE.get(field.split(".")[-1]) or "refers to it"
            if src not in ids:
                ids.append(src)
                roles.append([phrase])
            elif phrase not in roles[ids.index(src)]:
                roles[ids.index(src)].append(phrase)
        return self.refs("Where this is used", ids, [f"{c.kind_name(x)}: {'; '.join(r)}" for x, r in zip(ids, roles)])

    def synopsis_block(self, rid):
        syn = (self.c.recs.get(rid) or {}).get("authored_synopsis") or {}
        latest = syn.get("latest")
        if not latest:
            return None
        key = "current" if (latest.get("state") or latest.get("freshness")) == "current" else "stale"
        return {"t": "synopsis", "h": "Synopsis", "state": key, "v": latest.get("text"),
                "ann": hid((latest.get("annotation_ref") or {}).get("id") or ""),
                "why": None if key == "current" else self.stale_reason(latest), "diff": self.diff(latest)}

    def stale_reason(self, binding):
        c = self.c
        ref, cur = binding.get("subject_ref") or {}, binding.get("subject_current") or {}
        out = []
        for reason in binding.get("reasons") or []:
            trig = (reason.get("trigger") or {}).get("kind", "").replace("_", " ")
            cause = (reason.get("cause") or {}).get("id")
            if cause == ref.get("id"):
                out.append(f"The {c.kind_name(cause).lower()} it summarizes had a {trig}.")
            else:
                out.append(f"{c.title(cause, short=True)} had a {trig}.")
        if ref.get("id") and ref.get("revision") != cur.get("revision"):
            out.append(f"It was written about revision {ref.get('revision')}; the record is now at revision {cur.get('revision')}.")
        return " ".join(out) or "The product marks it stale but gives no reason."

    def diff(self, binding):
        c = self.c
        ref, cur = binding.get("subject_ref") or {}, binding.get("subject_current") or {}
        if not ref.get("id") or ref.get("revision") == cur.get("revision"):
            return None
        old, new = c.d["history"].get(f"{ref['id']}@{ref['revision']}"), c.recs.get(ref["id"])
        if not (old and new):
            return None
        ob, nb = body(old), body(new)

        def plain(v):
            if v in (None, [], ""):
                return "nothing"
            if isinstance(v, list):
                return "; ".join(plain(x) for x in v)
            if isinstance(v, dict) and v.get("id"):
                return c.title(v["id"], short=True)
            return v if isinstance(v, str) else json.dumps(v)
        return [[k.replace("_", " "), plain(ob.get(k)), plain(nb.get(k))] for k in sorted(set(ob) | set(nb)) if ob.get(k) != nb.get(k)]

    def cmds(self, rid, extra=()):
        c = self.c
        return [["Read it in full", c.cmd("show", rid, "--depth", "full")], *extra,
                ["Add a note to it (no evidentiary standing; regenerate the page to see it)", c.cmd("note", "YOUR NOTE", "--on", rid)]]

    def record(self, rid):
        c, k = self.c, self.c.kind(rid)
        rec, b = c.recs[rid], body(c.recs[rid])
        out = {"handle": hid(rid), "rid": rid, "rev": header(rec).get("revision"), "step": c.seq(rid) or None,
               "recorded": header(rec).get("recorded_at"), "kind": c.kind_name(rid), "title": c.title(rid),
               "short": c.title(rid, short=True), "badges": self.badges(rid), "section": None, "blocks": [], "cmds": self.cmds(rid)}
        if k == "obs":
            out["excerpt"] = self.excerpt(rid)
        getattr(self, f"rec_{k}", self.rec_other)(rid, rec, b, out)
        out.setdefault("lead", LEAD.get(k, []))
        if k == "retro":
            # People see no step numbers (round 6); the step stays in the ID disclosure.
            old = (c.retro_by_id.get(rid) or {}).get("status") == "superseded"
            out["title"] = out["short"] = "What the case learned" + (" (earlier version)" if old else "")
        return out

    def rec_other(self, rid, rec, b, out):
        out["blocks"].append(self.backlinks(rid))

    def rec_case(self, rid, rec, b, out):
        c = self.c
        fr = c.d["brief"].get("freshness") or {}
        out["section"] = "summary"
        out["blocks"] += [self.text("Objective", b.get("objective")), self.text("Scope", (b.get("scope") or {}).get("value")),
                          self.refs("Questions", c.ids("q")),
                          self.refs("Records that need review", [a.get("id") for a in (fr.get("overview") or {}).get("affected", [])])]

    def rec_q(self, rid, rec, b, out):
        out["section"] = "conclusions"
        out["blocks"] += [self.text("Context", b.get("context")), self.text("Importance", b.get("importance")),
                          self.backlinks(rid)]

    def current_conclusions(self):
        return [r for r in self.c.ids("concl") if self.c.state(r) not in ("rejected", "superseded", "retracted")]

    def current_decisions(self):
        return [r for r in self.c.ids("dec") if self.c.state(r) not in ("rejected", "superseded", "retracted", "withdrawn")]

    def rec_concl(self, rid, rec, b, out):
        c = self.c
        out["section"] = "conclusions"
        bl = out["blocks"]
        cur = self.current_conclusions()
        if rid not in cur:
            succ = (b.get("successor_ref") or {}).get("id")
            if succ:
                bl.append(self.refs("Replaced by", [succ]))
            elif cur:
                bl.append(self.derived("Replaced by", f"The product names no replacement. The current conclusion is: {c.title(cur[0], short=True)}",
                                       "The product records no successor for this conclusion; the viewer points to the current one."))
                bl.append(self.refs(None, [cur[0]]))
            bl.append(self.text("Why it changed", b.get("change_reason")))
            bl.append(self.refs("Evidence used to reject it", [r["id"] for r in b.get("disposition_evidence_refs") or []], ex=True))
        bl += [self.text("Scope", b.get("scope")), self.text("What it means in practice", b.get("significance")), self.synopsis_block(rid)]
        ct = b.get("causal_test")
        causal = set()
        if ct:
            fb = ct.get("failure_boundary") or {}
            bl.append(self.text("The deciding test",
                                f"Changed one thing ({str(ct.get('variable', '')).replace('_', ' ')}) and read the result before, with the change, "
                                f"and with the change undone. It counts as an effect if the reading is {str(fb.get('operator', '')).replace('_', ' ')} "
                                f"{fb.get('value')} {fb.get('unit')}."))
            ids = [ct.get(r, {}).get("id") for r in ("baseline", "treatment", "reversal")]
            causal = set(ids)
            bl.append(self.refs(None, ids, ["Before", "With the change", "Change undone"], ex=True))
        sup = [r["id"] for r in b.get("support_refs") or [] if r["id"] not in causal]
        bl.append(self.refs("What else it rests on" if ct else "What it rests on", sup, ex=True))
        bl.append(self.refs("What is against it", [r["id"] for r in b.get("contradiction_refs") or []],
                            ["Contradiction"] * len(b.get("contradiction_refs") or []), ex=True, empty="No contradiction is recorded."))
        bl.append(self.items("Caveats", b.get("caveats")))
        conf = rec.get("confidence") or {}
        bl.append(self.items("Computed concerns", [f"Confidence: {str(conf.get('level', 'unknown')).replace('_', ' ')}."]
                             + [x.get("detail") for x in conf.get("computed_concerns") or []]))
        rev = (b.get("review_ref") or {}).get("id")
        reviews = list(dict.fromkeys(([rev] if rev else []) + [s for s, f in c.incoming.get(rid, []) if s.startswith("rev_") and f == "subject_ref"]))
        bl.append(self.refs("Reviews", reviews))
        out["cmds"] = self.cmds(rid, [["Walk its evidence chain", c.cmd("explain", rid)]])

    def rec_hyp(self, rid, rec, b, out):
        c = self.c
        out["section"] = "explanations"
        bl = out["blocks"]
        assess = [a for a in c.ids("assess") if (body(c.recs[a]).get("subject_ref") or {}).get("id") == rid]
        rel = lambda r: [a for a in assess if body(c.recs[a]).get("relation") == r]
        if str(c.state(rid)).startswith("rejected"):
            live = [s for s, f in c.incoming.get(rid, []) if s.startswith("hyp_") and f in ("alternative_to", "rival_refs")
                    and not str(c.state(s)).startswith("rejected")]
            if live:
                bl.append(self.derived("Still in play instead", c.title(sorted(set(live))[0], short=True),
                                       "The product names this as a rival; the viewer treats the live rival as its replacement."))
                bl.append(self.refs(None, [sorted(set(live))[0]]))
        bl += [self.synopsis_block(rid), self.text("Applies to", b.get("applicability")),
               self.items("What would rule it out", b.get("possible_falsifiers")),
               self.refs("What it rests on", rel("supports"), empty="No assessment supports it."),
               self.refs("What is against it", rel("contradicts"), empty="No assessment contradicts it."),
               self.refs("Weighed as inconclusive", rel("inconclusive"))]
        if not assess:
            bl.append(self.text("Note", "No assessment weighs any evidence for or against this explanation yet."))

    def rec_assess(self, rid, rec, b, out):
        out["section"] = "explanations"
        out["blocks"] += [self.text("Reasoning", b.get("rationale")), self.refs("About", [(b.get("subject_ref") or {}).get("id")]),
                          self.refs("Evidence it weighs", [r["id"] for r in b.get("evidence_refs") or []], ex=True),
                          self.items("Against rivals", [f"{self.c.title(x.get('rival_ref', {}).get('id'), short=True)}: "
                                                        f"{str(x.get('expectation')).replace('_', ' ')}. {x.get('rationale')}"
                                                        for x in b.get("rival_expectations") or []])]

    def rec_obs(self, rid, rec, b, out):
        c = self.c
        out["section"] = "evidence"
        bl = out["blocks"]
        bl.append({"t": "excerpt", "h": "The exact text it cites", "id": hid(rid)})
        bl.append(self.text("How it was read", b.get("extraction_method")))
        bl.append(self.items("Limits", b.get("limitations")))
        bl.append(self.items("Validity judgments", [f"Judged {j.get('validity')}: {j.get('rationale')}"
                                                    for j in (b.get("measurement_assessment") or {}).get("judgments") or []]))
        run = (b.get("run_ref") or {}).get("id")
        bl.append(self.refs("Came from the test", [run]))
        for concl, field in c.incoming.get(rid, []):
            if field == "contradiction_refs" and concl.startswith("concl_"):
                bl.append(self.refs("It contradicts", [concl], ["See the caveats on"]))
        bl.append(self.backlinks(rid))

    def rec_run(self, rid, rec, b, out):
        c = self.c
        out["section"] = "tests"
        obs = c.run_observations(rid)
        bl = out["blocks"]
        bl.append(self.derived("Why it is in this group", c.test_kinds[rid][1],
                               "The product does not state a kind of result; this viewer derives it from the fields named."))
        bl.append({"t": "badges", "h": "What the product records",
                   "v": [["Ran", b.get("execution_status") or "unknown"], ["Evidence", b.get("evidence_completeness") or "unknown"],
                         ["Validity", b.get("evidence_validity") or "unknown"]]})
        bl.append(self.text("Where", b.get("environment")))
        bl.append(self.refs("What it produced", [o for o, _ in obs],
                            [None if how == "run_ref" else "From a file attached only to this test (derived)" for _, how in obs], ex=True,
                            empty="Nothing: no observation came from it."))
        cells = c.cells_for([rid]) or c.cells_for([o for o, _ in obs])
        # "channel: camera, night: watering_sw_wind — attempted inconclusive" read as field dumps; say it as a phrase.
        bl.append(self.items("Where it sits in the coverage plan", [
            ", ".join(f"{v.replace('_', ' ')} {k2.replace('_', ' ')}" for k2, v in (cell.get("at") or {}).items())
            + f": {cell.get('state', '').replace('attempted_', 'attempted, ').replace('_', ' ')}. {cell.get('result') or ''}".rstrip()
            for _, cell in cells]))
        bl.append(self.backlinks(rid, exclude=[o for o, _ in obs]))

    def rec_inq(self, rid, rec, b, out):
        out["section"] = "tests"
        out["blocks"] += [self.text("Kind", (b.get("inquiry") or {}).get("mode")), self.text("Method", b.get("method")),
                          self.items("Controls", b.get("controls")), self.items("Limits", b.get("limits")),
                          self.items("What it wants to observe", b.get("desired_observations")), self.backlinks(rid)]

    def rec_ann(self, rid, rec, b, out):
        c = self.c
        if rec.get("coverage"):
            cv = rec["coverage"]
            out["section"] = "tests"
            out["title"] = out["short"] = f"Coverage plan: {cv.get('title')}"
            out["blocks"] += [self.text("How much is covered", (cv.get("percentage") or {}).get("statement")),
                              self.coverage_table(cv), self.text("Applies to", cv.get("applicability"))]
            return
        if b.get("role") == "synopsis":
            sb = rec.get("synopsis_binding") or {}
            out["section"] = "synopses"
            subj = (sb.get("subject_ref") or {}).get("id")
            state = out["badges"][0]
            out["blocks"] += [{"t": "quote", "h": "The synopsis", "v": (b.get("content") or {}).get("text")},
                              self.refs("It summarizes", [subj]), self.text("Written by", sb.get("recorded_by"))]
            if state != "current":
                out["blocks"] += [self.text("Why it is stale", self.stale_reason(sb)), {"t": "diff", "h": "What changed since", "v": self.diff(sb)}]
            return
        out["section"] = "synopses"
        out["blocks"] += [{"t": "quote", "h": "The note", "v": (b.get("content") or {}).get("text")},
                          self.refs("On", [s.get("id") for s in b.get("subject_refs") or []])]

    def coverage_table(self, cv):
        cells = cv.get("cells") or []
        dims = {}
        for at in [cell.get("at") or {} for cell in cells] + list(cv.get("untested_sample") or []):
            for k, v in at.items():
                dims.setdefault(k, [])
                if v not in dims[k]:
                    dims[k].append(v)
        if len(dims) != 2:
            return self.items("Cells", [f"{cell.get('at')}: {cell.get('state')}" for cell in cells])
        (rk, rows), (ck, cols) = list(dims.items())
        lookup = {(cell["at"].get(rk), cell["at"].get(ck)): cell for cell in cells}
        grid = []
        for row in rows:
            line = []
            for col in cols:
                cell = lookup.get((row, col))
                if not cell:
                    line.append({"v": "untested", "refs": []})
                else:
                    why = cell.get("exclusion_reason")
                    line.append({"v": cell.get("state", "").replace("_", " ") + (f" ({why})" if why else ""),
                                 "refs": [hid(r["id"]) for r in cell.get("record_refs") or []]})
            grid.append([row.replace("_", " "), line])
        return {"t": "table", "h": "Cells", "rk": rk, "ck": ck, "cols": [x.replace("_", " ") for x in cols], "rows": grid}

    # ---- evaluative records ---------------------------------------------
    # Chosen and Not chosen are derived from the decision's choice reference; options record no such state.
    def reviews_of(self, rid):
        c = self.c
        rev = (body(c.recs.get(rid)).get("review_ref") or {}).get("id")
        found = ([rev] if rev else []) + [s for s, f in c.incoming.get(rid, []) if s.startswith("rev_") and f == "subject_ref"]
        return sorted(dict.fromkeys(found), key=c.seq)

    def rec_dec(self, rid, rec, b, out):
        c = self.c
        out["section"] = "conclusions"
        ch = b.get("choice") or {}
        opt = (ch.get("option_ref") or {}).get("id")
        alts = [r["id"] for r in b.get("compared_alternatives") or [] if r.get("id") != opt]
        prev, nxt = (b.get("supersedes") or {}).get("id"), (b.get("superseded_by") or {}).get("id")
        over = (rec.get("challenges") or {}).get("accepted_over") or {}
        out["blocks"] += [
            self.refs("Replaced by", [nxt]), self.text("Why it changed", b.get("change_reason")),
            dict(self.refs("Chosen", [opt]), badges=["chosen"], derived=CHOICE_NOTE) if opt
            else self.text("The choice", str(ch.get("kind") or "").replace("_", " ")),
            dict(self.refs("Not chosen", alts), badges=["not_chosen"], derived=CHOICE_NOTE) if alts else None,
            dict(self.refs("Hard conditions", [(x.get("criterion_ref") or {}).get("id") for x in b.get("hard_conditions") or []],
                           [x.get("reason") for x in b.get("hard_conditions") or []]), roleText=True) if b.get("hard_conditions") else None,
            self.items("Trade-offs", b.get("tradeoffs")), self.items("What it commits to", b.get("consequences")),
            self.text("Expected outcome", b.get("expected_outcome")), self.text("Check it", b.get("check_when")),
            self.text("Reopen it if", b.get("reopen_trigger")),
            self.items("Reversed if", [x.get("condition") for x in b.get("reversal_conditions") or []]),
            self.refs("Assumptions it rests on", [r["id"] for r in b.get("assumption_refs") or []]),
            self.refs("Evidence it cites", [r["id"] for r in b.get("evidence_refs") or []], ex=True),
            self.matrix("How the options compared") if rid in self.current_decisions() else
            self.refs("Comparisons it weighed", [r["id"] for r in b.get("comparison_refs") or []]),
            self.refs("Replaces", [prev]), self.refs("Reviews", self.reviews_of(rid)), self.synopsis_block(rid)]
        out["cmds"] = self.cmds(rid, [["Walk its evidence chain", c.cmd("explain", rid)]])

    def uncertain(self):
        c = self.c
        return list(dict.fromkeys(r["id"] for d in self.current_decisions()
                                  for r in ((c.recs[d].get("challenges") or {}).get("accepted_over") or {}).get("uncertain_comparisons") or []))

    def uncertain_why(self, x):
        """The product lists the comparison as uncertain; the viewer adds what the record shows (inferred)."""
        c = self.c
        rec, b = c.recs[x], body(c.recs[x])
        why = ["The decision was accepted although this comparison is uncertain (the product lists it under the decision's acceptance challenges)."]
        ov = rec.get("observation_validity") or []
        if (b.get("outcome") or "unknown") == "unknown":
            why.append("Its result is unknown.")
        elif not ov:
            why.append("It cites no evidence.")
        elif any(o.get("basis") != "assessed" for o in ov):
            why.append("The reading it cites was recorded, but its measurement was never assessed (inferred by this viewer).")
        if b.get("uncertainty"):
            why.append(f"Its own note: {b['uncertainty']}")
        return " ".join(why)

    def matrix(self, h, highlight=False):
        """Options (chosen first) against criteria (hard first). None when the case has no comparisons."""
        c = self.c
        if not c.ids("cmp"):
            return None
        decs = self.current_decisions()
        dec = decs[0] if decs else None
        db = body(c.recs.get(dec)) if dec else {}
        chosen = ((db.get("choice") or {}).get("option_ref") or {}).get("id")
        opts = [r["id"] for r in db.get("compared_alternatives") or []] or c.ids("opt")
        opts = ([chosen] if chosen in opts else []) + [o for o in opts if o != chosen]
        crits = sorted(c.ids("crit"), key=lambda k: body(c.recs[k]).get("kind") != "hard")
        unc = set(self.uncertain())
        cell = {}
        for x in c.ids("cmp"):
            b = body(c.recs[x])
            if b.get("retracted"):
                continue
            cell[((b.get("option_ref") or {}).get("id"), (b.get("criterion_ref") or {}).get("id"))] = x
        def one(o, k):
            x = cell.get((o, k))
            if not x:
                return None
            return {"id": hid(x), "outcome": body(c.recs[x]).get("outcome") or "unknown", "unc": x in unc,
                    "why": self.uncertain_why(x) if x in unc else None}
        return {"t": "matrix", "h": h, "highlight": highlight, "unc": len(unc),
                "labelNote": GRID_NOTE,
                "rows": [{"id": hid(o), "name": grid_label(c, o)[0], "full": c.title(o), "chosen": o == chosen} for o in opts],
                "cols": [{"id": hid(k), "name": grid_label(c, k)[0], "full": c.title(k), "hard": body(c.recs[k]).get("kind") == "hard"} for k in crits],
                "cells": [[one(o, k) for k in crits] for o in opts]}

    def comparisons_of(self, field, rid):
        """Comparisons that name this option or criterion, as rows tagged with their outcome."""
        c = self.c
        ids = [x for x in c.ids("cmp") if (body(c.recs[x]).get(field) or {}).get("id") == rid]
        order = {"meets": 0, "partially_meets": 1, "fails": 2, "unknown": 3}
        return sorted(ids, key=lambda x: order.get(body(c.recs[x]).get("outcome"), 4))

    def choice_role(self, rid):
        for d in self.current_decisions():
            b = body(self.c.recs[d])
            if ((b.get("choice") or {}).get("option_ref") or {}).get("id") == rid:
                return d, "chosen"
            if rid in [r["id"] for r in b.get("compared_alternatives") or []]:
                return d, "not_chosen"
        return None, None

    def rec_opt(self, rid, rec, b, out):
        out["section"] = "explanations"
        d, role = self.choice_role(rid)
        if d:
            out["blocks"].append(dict(self.refs("In the current decision", [d]), badges=[role], derived=CHOICE_NOTE))
            out["blocks"].append({"t": "badges", "h": "Recorded status", "v": [["The product's status", self.c.state(rid)]]})
        out["blocks"].append(self.refs("How it compared", self.comparisons_of("option_ref", rid)))
        out["blocks"] += [self.text("Why it is in the comparison", b.get("disposition_reason")), self.text("Feasibility", b.get("feasibility")),
                          self.items("Trade-offs", b.get("tradeoff_notes")), self.backlinks(rid, exclude=self.c.ids("cmp"))]

    def rec_crit(self, rid, rec, b, out):
        sc = b.get("scale") or {}
        out["section"] = "explanations"
        out["blocks"] += [self.text("Scale", " ".join(x for x in [sc.get("description"), f"({sc['unit']})" if sc.get("unit") else None] if x)),
                          self.text("Better is", b.get("preferred_direction")),
                          self.text("Threshold", json.dumps(b["threshold"], ensure_ascii=False) if b.get("threshold") else None),
                          self.text("Why it weighs what it does", b.get("weighting_rationale")), self.backlinks(rid, exclude=self.c.ids("cmp"))]
        out["blocks"].insert(0, self.refs("How the options did", self.comparisons_of("criterion_ref", rid)))

    def rec_cmp(self, rid, rec, b, out):
        basis = b.get("basis") or {}
        out["section"] = "explanations"
        out["blocks"] += [self.refs("Option", [(b.get("option_ref") or {}).get("id")]), self.refs("Criterion", [(b.get("criterion_ref") or {}).get("id")]),
                          self.text("Basis", basis.get("statement")), self.text("Method", b.get("method")),
                          self.text("Uncertainty", b.get("uncertainty")), self.text("Limitations", b.get("limitations")),
                          self.text("Why it changed", b.get("change_reason")),
                          self.refs("Evidence", [r["id"] for r in b.get("evidence_refs") or []], ex=True),
                          self.refs("Assumptions", [r["id"] for r in b.get("assumption_refs") or []]), self.backlinks(rid)]

    def rec_asm(self, rid, rec, b, out):
        out["section"] = "explanations"
        out["blocks"] += [self.text("If it is wrong", b.get("consequence")),
                          self.text("Why it is in doubt" if b.get("status") == "challenged" else "Rationale", b.get("rationale")),
                          self.text("Materiality", b.get("materiality")),
                          self.refs("Evidence", [r["id"] for r in b.get("evidence_refs") or []], ex=True), self.backlinks(rid)]

    def rec_rev(self, rid, rec, b, out):
        c = self.c
        out["section"] = "reviews"
        kind = b.get("kind")
        out["kind"] = "Blindspot challenge" if kind == "blindspot" else f"{str(kind).capitalize()} review"
        ctx = b.get("context") or {}
        yn = {True: "yes", False: "no", None: "not recorded"}
        out["blocks"] += [
            self.refs("About", [(b.get("subject_ref") or {}).get("id")]),
            self.text("Looked at", b.get("scope_examined")), self.text("Method", b.get("method")),
            self.items("Gaps it found", b.get("gaps")),
            self.items("New gaps it raised", [g.get("statement") for g in b.get("novel_gaps") or []]),
            self.refs("Recorded as", [r["id"] for g in b.get("novel_gaps") or [] for r in g.get("record_refs") or []]),
            self.items("Reviewer caveats", b.get("caveats")),
            self.items("Audit findings it accepted", [f"{d.get('check_id')}: {d.get('disposition')}" for d in b.get("gap_dispositions") or []]),
            self.text("Independence", f"Saw the original conclusion: {yn.get((ctx.get('saw_original_conclusion') or {}).get('value'))}. "
                                      f"Gathered new evidence: {yn.get((ctx.get('gathered_new_evidence') or {}).get('value'))}. "
                                      f"Shares material with the author: {ctx.get('dependencies')}.") if ctx else None,
        ]

    def rec_retro(self, rid, rec, b, out):
        c = self.c
        r = c.retro_by_id.get(rid) or {}
        out["section"] = "retrospectives"
        bl = out["blocks"]
        if r.get("status") == "superseded":
            succ = (r.get("successor_ref") or {}).get("id")
            bl.append(self.refs("Replaced by", [succ]))
            bl.append(self.text("Why it was replaced", r.get("superseded_reason")))
        bl.append(self.text("Describes the case at", f"step {(r.get('snapshot') or {}).get('sequence')}"))
        for name, key in (("What worked", "effective_steps"), ("What misled or failed", "invalid_or_misleading_steps")):
            for s in r.get(key) or []:
                bl.append(self.refs(name, s.get("support_refs") or [], None))
                bl[-1]["lead"] = s.get("description")
                name = None
        bl.append(self.items("Still unknown", r.get("residual_unknowns")))
        for les in r.get("lessons") or []:
            key, rows = c.lesson_label(les)
            bl.append({"t": "lesson", "h": "Lesson", "v": (les.get("guidance") or {}).get("text"), "label": key,
                       "review": les.get("review_status") or "unknown", "applies": (les.get("applies_when") or {}).get("text"),
                       "limits": (les.get("transfer_limits") or {}).get("text"),
                       "rests": [{"id": hid(ref), "badge": st, "what": what} for ref, st, what in rows]})
        bl.append(self.text("Costs and constraints", r.get("costs_or_constraints")))
        out["cmds"] = self.cmds(rid, [["Read all retrospectives", c.cmd("retrospective")]])

    def rec_src(self, rid, rec, b, out):
        c = self.c
        out["section"] = "sources"
        arts = [a for a in c.ids("art") if (body(c.recs[a]).get("source") or {}).get("id") == rid]
        out["blocks"] += [self.text("Produced by", b.get("producer")), self.text("Acquired by", (b.get("acquisition") or {}).get("method")),
                          self.items("Limits", b.get("verification_limits")), self.refs("Files", arts),
                          self.refs("Observations that quote it", [o for o in c.ids("obs") if self.excerpt(o)["src"] == hid(rid)])]

    def rec_art(self, rid, rec, b, out):
        out["section"] = "sources"
        out["blocks"] += [self.refs("Source", [(b.get("source") or {}).get("id")]),
                          self.text("File", f"{b.get('format')}, {b.get('size_bytes')} bytes, integrity {b.get('integrity')}."),
                          self.backlinks(rid)]
        out["cmds"] = self.cmds(rid, [["Read the whole file", self.c.cmd("evidence", "read", rid, "--whole")]])

    def gap_record(self, g):
        c = self.c
        st = g.get("status")
        key = GAP_BADGE.get(st, ("unknown",))[0]
        rec = next((r for r in (c.d["next"] or {}).get("recommendations", []) if r.get("gap_id") == g.get("gap_id")), None)
        effect = (g.get("decision_effect") or "")
        effect_txt = {"could_discriminate": "Doing it could change which explanation wins.",
                      "could_flip_choice": "Doing it could change which option is chosen.",
                      "context_only": "It adds context; it would not change the conclusion by itself." if c.ids("concl") or not c.ids("dec")
                      else "It adds context; it would not change the decision by itself."}.get(effect)
        cmds = [["Look at it", c.argv(a)] for a in g.get("inspect_argvs") or []]
        if rec and (rec.get("guide") or {}).get("argv"):
            cmds.append([f"Method card: {rec['guide'].get('title')}", c.argv(rec["guide"]["argv"])])
        if g.get("schema_argv"):
            cmds.append([f"How to record it ({g.get('suggested_operation')}); submit with record --input FILE", c.argv(g["schema_argv"])])
        cmds.append(["Which rule found it", c.cmd("frontier", "--explain", g.get("gap_id"))])
        head = gap_heading(c, g) or plain_gap(c, g)
        stalled = g.get("rule_id") == "case.blockers_unchanged"
        subs = [x for x in subjects(g) if x != c.case_id]
        named = [(short_name(c, x)[0], c.title(x)) for x in subs if short_name(c, x)[1] and short_name(c, x)[0] in head]
        return {"rid": g.get("gap_id"), "rev": None, "kind": "Open gap", "title": head, "short": head,
                "subtitle": "; ".join(c.title(x) for x in subs) or None,
                "lead": ["What it means", "Would it change the answer?", "The blockers"],
                "badges": ["s_stalled" if stalled else key], "section": "gaps", "rank": rec.get("rank") if rec else None, "cmds": cmds, "blocks": [
                    self.derived("Short name", "; ".join(f"“{n}” stands for: {t}" for n, t in named),
                                 "Built by this viewer from the test's environment field (where it ran, or with what)."
                                 if all(c.kind(x) in ("run", "obs") for x in subs if short_name(c, x)[1])
                                 else "Shortened by this viewer: a test is named from its environment field, a criterion or option from its title.") if named else None,
                    self.derived("What it means", plain_gap(c, g), "Plain wording by this viewer; the product's wording is below."),
                    {"t": "badges", "h": "Gap status", "v": [["The product's status", key]]} if stalled or subs and any(x in self.blocked() for x in subs) else None,
                    self.refs("The blockers", stall_info(g)["ids"]) if stalled else None,
                    self.text("Would it change the answer?", effect_txt),
                    {"t": "rich", "h": "The product's wording", "v": self.rich(g.get("reason"))},
                    self.refs("About", subjects(g))]}

    # ---- sections and summary -------------------------------------------
    def rows(self, ids):
        return [hid(r) for r in ids]

    def sections(self):
        c = self.c
        cur = self.current_conclusions()
        live = [h for h in c.ids("hyp") if not str(c.state(h)).startswith("rejected")]
        valid = lambda o: self.badges(o)[0] != "invalid"
        revs = sorted(c.ids("rev"), key=c.seq, reverse=True)
        retros = (c.d["retrospective"] or {}).get("retrospectives", [])
        test_groups = []
        for key in ["t_positive", "t_negative", "t_invalid", "t_failed", "t_blocked", "t_other"]:
            members = [r for r in c.ids("run") if c.test_kinds[r][0] == key]
            if members:
                test_groups.append({"h": STATUS[key][0], "badge": key, "def": STATUS[key][3], "rows": self.rows(members)})
        test_groups.append({"h": "Plans (the product calls these inquiries)", "rows": self.rows(c.ids("inq"))})
        test_groups.append({"h": "Coverage plans", "rows": [hid(x["id"]) for x in c.coverage]})
        gap_groups = []
        by = {}
        for g in c.d["frontier"]["gaps"]:
            by.setdefault(g.get("status"), []).append(self.gap_ids[g["gap_id"]])
        for st, (name, meaning) in GAP_STATUS.items():
            if st in by:
                gap_groups.append({"h": name, "badge": GAP_BADGE[st][0], "def": meaning, "rows": by[st], "old": st in ("resolved", "deferred")})
        gap_groups.sort(key=lambda gr: bool(gr.get("old")))
        ranked = sorted((r for r in (c.d["next"] or {}).get("recommendations", [])), key=lambda r: r.get("rank") or 0)
        syn = [a for a in c.ids("ann") if body(c.recs[a]).get("role") == "synopsis"]
        notes = [a for a in c.ids("ann") if body(c.recs[a]).get("role") != "synopsis" and not c.recs[a].get("coverage")]
        derived_note = "Grouped by this viewer from the product's fields; each test says why it is in its group."
        # Evidence is grouped by what it is used for (round 6). Grouping by test gave mostly one-row groups,
        # because most tests produce one reading; use says why a reading matters.
        answers = cur + self.current_decisions()
        def use(o):
            if not valid(o):
                return 5
            inc = c.incoming.get(o, [])
            if any(src in answers and f == "contradiction_refs" for src, f in inc):
                return 1
            if any(src in answers for src, f in inc):
                return 0
            if any(c.kind(src) in ("cmp", "dec") for src, f in inc):
                return 2
            if any(c.kind(src) in ("assess", "concl", "hyp") for src, f in inc):
                return 3
            return 4
        uses = ["Supports the current answer", "Recorded against the current answer", "Used in comparisons or earlier decisions",
                "Weighed for or against an explanation, or a set-aside answer", "Not used by any record yet", "Invalid: not evidence either way"]
        ev_groups = [{"h": uses[k], "rows": self.rows([o for o in c.ids("obs") if use(o) == k])} for k in range(6)]
        cmp_all = c.ids("cmp")
        uncertain = list(dict.fromkeys(r["id"] for d in self.current_decisions()
                                       for r in ((c.recs[d].get("challenges") or {}).get("accepted_over") or {}).get("uncertain_comparisons") or []))
        by_outcome = {}
        for x in cmp_all:
            by_outcome.setdefault(body(c.recs[x]).get("outcome") or "unknown", []).append(x)
        # An evaluative case answers with decisions over options; its sections take those names when it has
        # no conclusions or hypotheses. Empty groups are not shown, so an explanatory case looks as before.
        decs = self.current_decisions()
        evaluative = not c.ids("concl") and bool(c.ids("dec"))
        options = not c.ids("hyp") and bool(c.ids("opt"))
        return {
            "conclusions": {"name": "Decisions" if evaluative else "Conclusions",
                            "intro": ("What the case decided, the questions it set out to answer, and earlier decisions it replaced." if evaluative
                                      else "What the case concludes now, the questions it set out to answer, and answers it set aside."), "groups": [
                {"h": "Current", "rows": self.rows(cur + decs)},
                {"h": "Questions", "rows": self.rows(c.ids("q"))},
                {"h": "Rejected or superseded", "old": True,
                 "rows": self.rows([r for r in c.ids("concl") if r not in cur] + [r for r in c.ids("dec") if r not in decs])}]},
            "explanations": {"name": "Options" if options else "Explanations",
                             "intro": "The options the decision weighed, the criteria they were judged on, and each comparison." if options
                             else "The possible explanations the case weighed; the product calls them hypotheses.",
                             "matrix": self.matrix("How the options compared"), "groups": [
                {"h": "Still in play", "rows": self.rows(live)},
                {"h": "Ruled out", "old": True, "rows": self.rows([h for h in c.ids("hyp") if h not in live])},
                {"h": "Options", "rows": self.rows(c.ids("opt")), "derived": CHOICE_NOTE if any(self.choice_role(o)[1] for o in c.ids("opt")) else None},
                {"h": "Criteria", "rows": self.rows(c.ids("crit"))},
                {"h": "Assumptions", "rows": self.rows(c.ids("asm"))},
                {"h": "Objections", "rows": self.rows(c.ids("obj"))},
                {"h": "Comparisons as a list", "old": True, "rows": self.rows(c.ids("cmp"))}]},
            "tests": {"name": "Tests", "count": len(c.ids("run")), "derived": derived_note,
                      "intro": "What was tried or measured, grouped by what each test found; the product calls these runs.", "groups": test_groups},
            "evidence": {"name": "Evidence", "count": len(c.ids("obs")),
                         "intro": "Every reading and statement the case recorded, grouped by what it is used for.",
                         "derived": "Grouped by this viewer from the records that cite each piece.", "groups": ev_groups},
            "comparisons": {"name": "Comparisons", "count": len(cmp_all), "intro": "Each option judged on each criterion; open a cell for the comparison.",
                            "matrix": self.matrix(None),
                            "groups": [{"h": "All comparisons as a list", "old": True, "rows": self.rows(cmp_all)}]},
            "uncertain-comparisons": {"name": "Comparisons", "count": len(cmp_all),
                                      "intro": f"The {len(uncertain)} shaded cells marked “?” are the comparisons the decision was accepted over although they are uncertain.",
                                      "matrix": self.matrix(None, highlight=True), "groups": []},
            "synopses": {"name": "Synopses", "intro": "Short editorial summaries of records; they are not evidence, and a stale one no longer matches its record.", "groups": [
                {"h": "Synopses", "rows": self.rows(syn)},
                {"h": "Notes", "rows": self.rows(notes), "empty": "No notes were found at this snapshot. "
                 "To add one, run the command below, then regenerate this page; the page does not update by itself.",
                 "cmd": c.cmd("note", "YOUR NOTE", "--on", "RECORD_ID")}]},
            "reviews": {"name": "Reviews", "intro": "Independent checks of the current answer, most recent first; checks of replaced records are kept below.", "groups": [
                {"h": "Of the current answer", "rows": self.rows([r for r in revs if self.review_subject(r) in cur + decs])},
                {"h": "Of other records", "rows": self.rows([r for r in revs if self.review_subject(r) not in cur + decs
                                                             and c.state(self.review_subject(r) or "") not in ("superseded", "rejected", "retracted")])},
                {"h": "Of replaced or rejected records", "old": True, "rows": self.rows([r for r in revs if self.review_subject(r) not in cur + decs
                                                             and c.state(self.review_subject(r) or "") in ("superseded", "rejected", "retracted")])}],
                "audit": [{"v": chk.get("why") or chk.get("check_id"), "sev": chk.get("severity"),
                           "refs": [hid(s.get("id")) for s in chk.get("subject_refs") or []],
                           "labels": [grid_label(c, s.get("id"))[0] if c.kind(s.get("id")) in ("crit", "opt", "dec") and s.get("id") in c.recs else None
                                      for s in chk.get("subject_refs") or []]} for chk in (c.d["blindspots"] or {}).get("checks") or []]},
            "retrospectives": {"name": "Retrospectives", "intro": "What the case learned for next time, and what each lesson rests on.", "groups": [
                {"h": "Current", "def": (c.d["retrospective"] or {}).get("notice"), "rows": self.rows([r["id"] for r in retros if r.get("status") != "superseded"])},
                {"h": "Superseded", "old": True, "rows": self.rows([r["id"] for r in retros if r.get("status") == "superseded"])}]},
            "gaps": {"name": "Gaps", "count": len(c.d["frontier"]["gaps"]), "derived": "Plain wording by this viewer.",
                     "intro": "What the product's rules find missing or stale, grouped by what each needs; they are not assignments.",
                     "groups": gap_groups, "limits": c.d["frontier"].get("limits") or []},
            "next": {"name": "Next steps", "derived": "Translated by this viewer from the product's next output.",
                     "intro": "The product's top-ranked gaps, in its order. Open one for the exact commands.",
                     "groups": [{"h": "In ranked order", "rows": [self.gap_ids[r["gap_id"]] for r in ranked if r.get("gap_id") in self.gap_ids],
                                 "over": {it["id"]: it["tags"][0] for it in self.open_items() if it["tier"] == "next" and it.get("tags")}}],
                     "stop": self.stop()},
            "blocked": {"name": "Blocked or unusable", "intro": "Tests that are waiting or did not work, and readings that cannot be used.",
                        "groups": [{"h": "Blocked, failed or invalid", "rows": self.rows(self.blocked())}]},
            "sources": {"name": "Sources", "intro": "Where the evidence came from: the documents, and the files kept from them.", "groups": [{"h": "Sources", "rows": self.rows(c.ids("src"))},
                                                      {"h": "Files", "old": True, "rows": self.rows(c.ids("art"))}]},
        }

    MOVES = {"decision.propose": "Make a decision now, on conditions: name what is still unknown and what would reopen it.",
             "question.resolve": "Close the question as answered, inconclusive or deferred, and say why.",
             "case.pause": "Pause the case, and record the risks left and what would restart it."}

    def review_subject(self, r):
        return (body(self.c.recs.get(r)).get("subject_ref") or {}).get("id")

    def stop_record(self):
        sod = (self.c.d["next"] or {}).get("stop_or_defer")
        if not sod:
            return None
        alts = sod.get("alternatives") or []
        return {"rid": None, "rev": None, "kind": "Option from next", "title": "Or stop here, or defer", "short": "Or stop here, or defer",
                "badges": ["s_stop"], "section": "next", "lead": ["Why it is offered", "The moves"],
                "cmds": [[f"How to record it: {a.get('operation')}", self.c.argv(a.get("schema_argv", []))] for a in alts if a.get("schema_argv")],
                "blocks": [self.text("Why it is offered", sod.get("reason")),
                           {"t": "list", "h": "The moves", "derived": "Plain wording by this viewer; the product's own wording is quoted in each line.", "v": [f"{self.MOVES.get(a.get('operation'), a.get('purpose'))} (The product: “{a.get('purpose')}”)" for a in alts]}]}

    def stop(self):
        sod = (self.c.d["next"] or {}).get("stop_or_defer")
        if not sod:
            return None
        return {"reason": sod.get("reason"), "alts": [[a.get("purpose"), self.c.argv(a.get("schema_argv", []))] for a in sod.get("alternatives", [])]}

    def blocked(self):
        c = self.c
        out = [r for r in c.ids("run") if c.test_kinds[r][0] in ("t_blocked", "t_failed")]
        for g in c.d["frontier"]["gaps"]:
            if g.get("status") == "blocked_by_quality":
                out += [s for s in subjects(g) if s not in out]
        return out

    # ---- the summary: three groups ---------------------------------------
    # The answer (question, current conclusion or decision, its caveat), how far to trust it (tests,
    # comparisons, what was ruled out, reviews in time order), and what is still open (one ranked list).
    # Every line is computed from recorded fields, so the same code serves explanatory and evaluative cases.
    def predecessors(self, rid):
        """Records the answer replaced: decisions it supersedes and conclusions that name it as successor."""
        c, out, todo = self.c, [], [rid]
        while todo:
            x = todo.pop()
            prev = [(body(c.recs.get(x)).get("supersedes") or {}).get("id")]
            prev += [s for s, f in c.incoming.get(x, []) if f == "successor_ref"]
            for p in prev:
                if p and p in c.recs and p != rid and p not in out:
                    out.append(p)
                    todo.append(p)
        return out

    def question_of(self, answers):
        c = self.c
        qs = list(dict.fromkeys((body(c.recs[a]).get("question_ref") or {}).get("id") for a in answers))
        if len(qs) == 1 and qs[0] in c.recs:
            return qs[0]
        return None

    def caveat(self, answers):
        """The brief's material caveat: a sentence, or a reason with conditions that name criteria."""
        c, brief = self.c, self.c.d["brief"]
        mc = brief.get("material_caveat") or {}
        if mc.get("state") != "known":
            return None
        contra = [hid(r.get("id")) for r in (brief.get("contradiction") or {}).get("references") or [] if r.get("id")]
        conds = []
        for x in mc.get("conditions") or []:
            k = (x.get("criterion_ref") or {}).get("id")
            conds.append({"text": x.get("reason"), "id": hid(k) if k else None,
                          "label": grid_label(c, k)[0] if k in c.recs else None, "title": c.title(k) if k in c.recs else None})
        return {"text": mc.get("value") or mc.get("reason"), "contradiction": contra, "conditions": conds,
                "note": LABEL_NOTE if any(x["label"] and x["label"] != x["title"] for x in conds) else None}

    def ruled_out(self, answers):
        """What the case set aside, by recorded status, each line named for what it is."""
        c, out = self.c, []

        def group(ids, label, derived=None, state=None):
            by = {}
            for r in ids:
                by.setdefault(state or c.state(r), []).append(r)
            for st, rs in by.items():
                out.append({"state": st, "label": label(len(rs)), "ids": [hid(r) for r in rs], "derived": derived, "kind": c.kind(rs[0]),
                            "href": "explanations" if c.kind(rs[0]) in ("hyp", "opt") else "conclusions"})

        gone = ("rejected", "superseded", "retracted", "withdrawn", "ruled_out", "ineligible")
        plural = lambda one, many: (lambda n: one if n == 1 else f"{many} ({n})")
        group([h for h in c.ids("hyp") if str(c.state(h)).startswith("rejected") or c.state(h) in gone],
              plural("Rival explanation ruled out", "Rival explanations ruled out"))
        group([r for r in c.ids("concl") if c.state(r) in gone], plural("Earlier conclusion (set aside)", "Earlier conclusions (set aside)"))
        group([r for r in c.ids("dec") if c.state(r) in gone], plural("Earlier decision (replaced)", "Earlier decisions (replaced)"))
        group([o for o in c.ids("opt") if str(c.state(o)).startswith("rejected") or c.state(o) in gone], plural("Option ruled out", "Options ruled out"))
        chosen = {((body(c.recs[a]).get("choice") or {}).get("option_ref") or {}).get("id") for a in answers}
        compared = [r["id"] for a in answers for r in body(c.recs[a]).get("compared_alternatives") or []]
        others = [o for o in dict.fromkeys(compared) if o not in chosen and o in c.recs and c.state(o) not in gone]
        group(others, plural("Option not chosen", "Options not chosen"), derived=CHOICE_NOTE, state="not_chosen")
        return out

    def review_trail(self, answers):
        """Reviews of the answer and of what it replaced, in journal order."""
        c, rows = self.c, []
        about = {a: None for a in answers}
        for a in answers:
            for p in self.predecessors(a):
                about.setdefault(p, p)
        for rid, older in about.items():
            for r in self.reviews_of(rid):
                b = body(c.recs[r])
                kind, verdict = b.get("kind"), b.get("verdict") or c.state(r)
                rows.append({"id": hid(r), "step": c.seq(r), "at": header(c.recs[r]).get("recorded_at"), "kind": "Blindspot challenge" if kind == "blindspot" else f"{str(kind).capitalize()} review",
                             "verdict": verdict, "about": hid(older) if older else None,
                             "word": "validated" if kind == "validation" and verdict == "supports" else
                                     "challenged" if kind == "blindspot" and verdict == "gaps_identified" else None})
        rows = sorted({r["id"]: r for r in rows}.values(), key=lambda r: r["step"])
        # People see the recorded time, not the journal step. When two reviews share the same minute,
        # times do not tell them apart, so the list shows order only (1st, 2nd, latest).
        times = [when(r["at"]) for r in rows]
        by_time = all(times) and len(set(times)) == len(times)
        for i, r in enumerate(rows):
            # Order is counted within each record's own reviews: this answer's, and each replaced record's.
            same = [x for x in rows if x["about"] == r["about"]]
            r["when"] = times[i] if by_time else ordinal(same.index(r), len(same))
        shared = None if by_time or not all(times) or len(set(times)) != 1 else times[0]
        # One sentence over the current answer's own reviews, e.g. "Validated, then challenged twice."
        times = {1: "", 2: " twice"}
        words = []
        for r in rows:
            if r["about"] or not r["word"]:
                continue
            if words and words[-1][0] == r["word"]:
                words[-1][1] += 1
            else:
                words.append([r["word"], 1])
        phrase = ", then ".join(w + times.get(n, f" {n} times") for w, n in words)
        return {"rows": rows, "sentence": (phrase[:1].upper() + phrase[1:] + ".") if phrase else None, "shared": shared}

    def challenge_state(self, hrid):
        """For a review that found gaps: whether what it raised is still open (derived). The product records no
        status for a challenge or its gap statements; the only link onward is a novel gap's question. A question
        recorded as open means "still open"; an answered one means "since answered". Without a question, the
        review is the latest on its subject, so all that is known is that no later review answers it."""
        c = self.c
        rid = next((r for r in c.ids("rev") if hid(r) == hrid), None)
        b = body(c.recs.get(rid)) if rid else {}
        if b.get("verdict") != "gaps_identified":
            return []
        qs = [r["id"] for g in b.get("novel_gaps") or [] for r in g.get("record_refs") or [] if c.kind(r.get("id")) == "q" and r.get("id") in c.recs]
        qs = list(dict.fromkeys(qs))
        if not qs:
            return [", not yet answered by a later review"]
        open_q = [q for q in qs if body(c.recs[q]).get("disposition") == "open"]
        if open_q:
            link = {"a": hid(open_q[0]), "t": "question" if len(qs) == 1 else "questions", "title": c.title(open_q[0])}
            if len(qs) == 1:
                return [", its ", link, " is still open"]
            return [f", {len(open_q)} of its {len(qs)} ", link, " are still open"]
        return [", since answered: ", {"a": hid(qs[0]), "t": "its question", "title": c.title(qs[0])}]

    def trust_rows(self, s, answers):
        """How far to trust it, as one aligned list: one row per facet, concerns first, then the tallies.
        Each row is {label, parts, bar?, after?, mark?}. A part is text or a link {a, t, title?}; only nouns
        and counts are links. A bar is a list of {k, n, w}: a status key, its count and its word. Zero counts
        are left out of both the bar and the text. mark numbers a footnote when the row is derived."""
        c, rows, notes = self.c, [], []

        def mark(note):
            if note not in notes:
                notes.append(note)
            return notes.index(note) + 1

        def plural(n, one, many):
            return f"{n} {one if n == 1 else many}"

        def names(ids, labelled=True):
            out = []
            for i, r in enumerate(ids):
                full = c.title(r)
                short = grid_label(c, r)[0] if labelled else full
                out += ([", "] if i else []) + [{"a": hid(r), "t": short, "title": full if short != full else None}]
            return out

        # 1. Concerns: what the answer was accepted over, then what it rests on, then the latest review.
        for a in answers:
            over = (c.recs[a].get("challenges") or {}).get("accepted_over") or {}
            hard = [r["id"] for r in over.get("conditional_hard_criteria") or [] if r.get("id") in c.recs]
            if hard:
                row = {"label": "Conditions", "parts": ["Accepted although ", {"a": hid(a), "t": plural(len(hard), "hard criterion", "hard criteria")},
                                                        " " + ("is" if len(hard) == 1 else "are") + " met only on conditions: "] + names(hard)}
                if any(grid_label(c, r)[1] for r in hard):
                    row["mark"] = mark("short names, from each title (hover for the full title)")
                rows.append(row)
            objs = [r["id"] for r in over.get("open_objections") or [] if r.get("id") in c.recs]
            if objs:
                rows.append({"label": "Objections", "parts": ["Accepted although ", {"a": hid(a), "t": plural(len(objs), "objection", "objections")},
                                                              " " + ("is" if len(objs) == 1 else "are") + " still open"]})
        asm = [x for x in dict.fromkeys(r["id"] for a in answers for r in body(c.recs[a]).get("assumption_refs") or []) if x in c.recs]
        if asm:
            words = lambda r: st_word(c.state(r))
            if len(asm) == 1:
                parts = [{"a": hid(asm[0]), "t": "1"}, f", {words(asm[0])}: ", {"a": hid(asm[0]), "t": c.title(asm[0])}]
            else:
                by = {}
                for r in asm:
                    by.setdefault(words(r), []).append(r)
                parts = [{"a": "explanations", "t": str(len(asm))}, ": " + " · ".join(f"{len(v)} {k}" for k, v in by.items())]
            rows.append({"label": "Assumption" if len(asm) == 1 else "Assumptions", "parts": parts})
        rv = s["reviews"]["rows"]
        mine = [r for r in rv if not r["about"]]
        if mine:
            last = mine[-1]
            sentence = (s["reviews"]["sentence"] or "").rstrip(".")
            parts = ([sentence + ": "] if sentence else ["Latest: "]) + [{"a": last["id"], "t": last["kind"]}, " " + VERDICT_WORD.get(last["verdict"], st_word(last["verdict"]))]
            parts += self.challenge_state(last["id"])
            if len(rv) > 1:
                parts += [" · ", {"a": "reviews", "t": f"{len(rv) - 1} earlier"}]
            row = {"label": "Reviews", "parts": parts}
            if sentence:
                row["mark"] = mark("the review summary, from each review's kind and verdict; whether a challenge is open, "
                                   "from the questions it raised (the product records no status for a challenge)")
            rows.append(row)

        # 2. Tallies, each with a bar.
        def bar(pairs, word=None):
            return [{"k": k, "n": n, "w": (word or {}).get(k) or st_word(k)} for k, n in pairs if n]
        if s["tests"]:
            rows.append({"label": "Tests", "parts": [{"a": "tests", "t": str(sum(n for _, n in s["tests"]))}, ": "], "bar": bar(s["tests"]),
                         "mark": mark("the test groups, from each test's execution and evidence fields")})
        unc = self.uncertain()
        if s["comparisons"]:
            row = {"label": "Comparisons", "parts": [{"a": "comparisons", "t": str(sum(n for _, n in s["comparisons"]))}, ": "],
                   "bar": bar(s["comparisons"], {"meets": "meet", "partially_meets": "partly", "fails": "fail"})}
            if unc:
                row["after"] = [" · ", {"a": "uncertain-comparisons", "t": f"{len(unc)} uncertain →"}]
            rows.append(row)
        hyps = c.ids("hyp")
        if hyps:
            by = {}
            for r in hyps:
                k = "rejected" if str(c.state(r)).startswith("rejected") else c.state(r)
                by[k] = by.get(k, 0) + 1
            rows.append({"label": "Explanations", "parts": [{"a": "explanations", "t": str(len(hyps))}, ": "],
                         "bar": bar(sorted(by.items(), key=lambda kv: kv[0] == "rejected"), {"rejected": "ruled out"})})

        # 3. Set aside: one line of noun phrases, each a link to its list. Kinds with their own row above are left out.
        own = {"hyp"} if hyps else set()
        phrases = []
        for g in s["ruledOut"]:
            if g["kind"] in own:
                continue
            n = len(g["ids"])
            noun = {"dec": ("earlier decision", "earlier decisions"), "concl": ("earlier conclusion", "earlier conclusions"),
                    "hyp": ("rival explanation", "rival explanations")}.get(g["kind"])
            if g["kind"] == "opt":
                noun = ("other option", "other options") if g["state"] == "not_chosen" else ("option ruled out", "options ruled out")
            noun = noun or (KIND_NAME.get(g["kind"], "record").lower(), KIND_NAME.get(g["kind"], "record").lower() + "s")
            text = (noun[0] if n == 1 and noun[0].startswith("earlier") else plural(n, *noun))
            phrases.append({"a": g["href"], "t": text, "derived": g.get("derived")})
        if phrases:
            parts = []
            for i, p in enumerate(phrases):
                if i:
                    parts.append(" and " if i == len(phrases) - 1 else ", ")
                t = p["t"][:1].upper() + p["t"][1:] if not i else p["t"]
                parts.append({"a": p["a"], "t": t})
            row = {"label": "Set aside", "parts": parts}
            if any(p["derived"] for p in phrases):
                row["mark"] = mark("“other options”, from the decision's choice; options record no chosen state")
            rows.append(row)
        return {"rows": rows, "notes": notes}

    def open_items(self):
        """One list: next's ranked gaps in its order, then blocked or unusable items next does not rank,
        then next's stop-or-defer option. Each record appears once, with one status."""
        c, items, seen = self.c, [], {}
        gaps = {g["gap_id"]: g for g in c.d["frontier"]["gaps"]}
        blocked = self.blocked()
        ranked = sorted((r for r in (c.d["next"] or {}).get("recommendations", [])), key=lambda r: r.get("rank") or 0)
        for r in ranked:
            g = gaps.get(r.get("gap_id"))
            if not g:
                continue
            gid = self.gap_ids[g["gap_id"]]
            subs = [s for s in subjects(g) if s != c.case_id]
            if subs and all(s in seen for s in subs):
                continue
            item = {"tier": "next", "id": gid, "rank": r.get("rank")}
            if g.get("rule_id") == "case.blockers_unchanged":
                # One line; each blocker is a link, to the item above when it is already listed.
                item["tags"] = ["s_stalled"]
                item["links"] = [{"href": seen[b], "text": f"item {next(i + 1 for i, x in enumerate(items) if x['id'] == seen[b])} above"} if b in seen
                                 else {"href": hid(b), "text": brief_name(c.title(b))} for b in stall_info(g)["ids"]]
            else:
                # One status: a blocked or failed test's own status is more specific than the gap's.
                own = [self.badges(s)[0] for s in subs if s in blocked]
                item["tags"] = own[:1] or [GAP_BADGE.get(g.get("status"), ("unknown",))[0]]
            items.append(item)
            for s in subs:
                seen.setdefault(s, gid)
        for rid in blocked:
            if rid in seen:
                continue
            # Link to the record's gap when it has one, for its short heading; the status stays the record's own.
            g = next((g for g in gaps.values() if subjects(g) == [rid]), None)
            items.append({"tier": "blocked", "id": self.gap_ids[g["gap_id"]] if g else hid(rid), "tags": self.badges(rid)[:1]})
            seen[rid] = items[-1]["id"]
        for g in gaps.values():
            if g.get("status") == "blocked_by_quality" and not subjects(g) and self.gap_ids[g["gap_id"]] not in [i["id"] for i in items]:
                items.append({"tier": "blocked", "id": self.gap_ids[g["gap_id"]], "tags": [GAP_BADGE["blocked_by_quality"][0]]})
        sod = self.stop()
        if sod:
            items.append({"tier": "stop", "id": "stop-or-defer", "tags": ["s_stop"], "text": sod["reason"], "alts": [a[0] for a in sod["alts"]]})
        return items

    def summary(self):
        c, brief = self.c, self.c.d["brief"]
        cb = body(c.recs.get(c.case_id))
        cur = self.current_conclusions()
        answers = cur + self.current_decisions()
        ranked = sorted((r for r in (c.d["next"] or {}).get("recommendations", [])), key=lambda r: r.get("rank") or 0)
        kinds = {}
        for r in c.ids("run"):
            kinds[c.test_kinds[r][0]] = kinds.get(c.test_kinds[r][0], 0) + 1
        retros = [r for r in (c.d["retrospective"] or {}).get("retrospectives", []) if r.get("status") != "superseded"]
        lessons = [c.lesson_label(les)[0] for r in retros for les in r.get("lessons") or []]
        revs = sorted(c.ids("rev"), key=c.seq, reverse=True)
        latest_bs = next((r for r in revs if body(c.recs[r]).get("kind") == "blindspot"), None)
        syn = [a for a in c.ids("ann") if body(c.recs[a]).get("role") == "synopsis"]
        stale = [a for a in syn if self.badges(a)[0] != "current"]
        open_q = [q for q in c.ids("q") if body(c.recs[q]).get("disposition") == "open"]
        contra = [r.get("id") for r in (brief.get("contradiction") or {}).get("references") or []]
        q = self.question_of(answers)
        unlinked = [a for a in answers if not (body(c.recs[a]).get("question_ref") or {}).get("id")]
        if unlinked and open_q:
            remark = f"{len(open_q)} {'question is' if len(open_q) == 1 else 'questions are'} still recorded as open; nothing links the {KIND_NAME[c.kind(unlinked[0])].lower()} to a question."
            remark_note = "Noticed by this viewer: the product does not link this answer to a question."
        elif q and body(c.recs[q]).get("disposition") == "open" and answers:
            remark = f"The question this {KIND_NAME[c.kind(answers[0])].lower()} answers is still recorded as open."
            remark_note = "Noticed by this viewer from the question's recorded disposition."
        else:
            remark = remark_note = None
        # The strip of comparison outcomes for a decision: the cells it weighed, by recorded outcome.
        cmp_ids = list(dict.fromkeys(r["id"] for a in answers for r in body(c.recs[a]).get("comparison_refs") or []))
        outcomes = {}
        for x in cmp_ids:
            o = body(c.recs.get(x)).get("outcome") or "unknown"
            outcomes[o] = outcomes.get(o, 0) + 1
        accepted_over = []
        for a in answers:
            over = (c.recs[a].get("challenges") or {}).get("accepted_over") or {}
            for key, one, many in (("conditional_hard_criteria", "hard criterion met only on conditions", "hard criteria met only on conditions"),
                                   ("uncertain_comparisons", "uncertain comparison", "uncertain comparisons"),
                                   ("open_objections", "open objection", "open objections")):
                ids = [r["id"] for r in over.get(key) or []]
                if ids:
                    accepted_over.append({"n": len(ids), "what": one if len(ids) == 1 else many,
                                          "href": "uncertain-comparisons" if key == "uncertain_comparisons" else hid(a),
                                          "ids": [hid(i) for i in ids] if len(ids) <= 3 else [],
                                          "labels": [grid_label(c, i)[0] for i in ids] if len(ids) <= 3 else [],
                                          "derived": GRID_NOTE if len(ids) <= 3 and any(grid_label(c, i)[1] for i in ids) else None})
        assumptions = list(dict.fromkeys(r["id"] for a in answers for r in body(c.recs[a]).get("assumption_refs") or []))
        out = {
            "case": hid(c.case_id), "question": (body(c.recs[q]).get("wording") if q else None) or cb.get("objective"),
            "questionId": hid(q) if q else hid(c.case_id),
            "scope": (brief["case"].get("scope") or {}).get("value"),
            "openQuestions": len(open_q),
            "conclusion": [hid(r) for r in answers], "rejected": len(c.ids("concl")) - len(cur),
            "answerKind": KIND_NAME.get(c.kind(answers[0]), "Conclusion").lower() if answers else "conclusion",
            "remark": remark, "remarkNote": remark_note,
            "caveat": (brief.get("material_caveat") or {}).get("value"), "contradiction": [hid(r) for r in contra],
            "but": self.caveat(answers),
            "blocked": [hid(r) for r in self.blocked()],
            "next": [self.gap_ids[r["gap_id"]] for r in ranked if r.get("gap_id") in self.gap_ids],
            "tests": [[k, kinds[k]] for k in ["t_positive", "t_negative", "t_invalid", "t_failed", "t_blocked", "t_other"] if k in kinds],
            "comparisons": [[k, outcomes[k]] for k in ["meets", "partially_meets", "fails", "unknown"] if k in outcomes]
                           + [[k, n] for k, n in outcomes.items() if k not in ("meets", "partially_meets", "fails", "unknown")],
            "ruledOut": self.ruled_out(answers),
            "reviews": self.review_trail(answers),
            "acceptedOver": accepted_over,
            "assumptions": [hid(a) for a in assumptions if a in c.recs],
            "open": self.open_items(),
            "synopses": [len(syn), len(stale)],
            "retro": hid(retros[0]["id"]) if retros else None, "lessons": lessons,
            "latestChallenge": hid(latest_bs) if latest_bs else None,
            "gaps": len(c.d["frontier"]["gaps"]),
        }
        out["trust"] = self.trust_rows(out, answers)
        # The card states the conditions only when no trust row names them; otherwise it points to that row.
        if out["but"] and any(r["label"] == "Conditions" for r in out["trust"]["rows"]):
            out["but"]["toRow"] = "conditions"
        return out


# Round 6: the blocks a record screen shows first, after its title and status. The rest follow,
# and short one-line fields fold into a Details disclosure (app.js).
LEAD = {
    "concl": ["The deciding test", "What is against it", "Caveats"],
    "dec": ["Chosen", "Hard conditions", "Reversed if", "How the options compared"],
    "run": ["Why it is in this group", "What it produced"],
    "hyp": ["Still in play instead", "What would rule it out", "What it rests on", "What is against it"],
    "obs": ["The exact text it cites", "Came from the test", "It contradicts"],
    "rev": ["About", "Gaps it found", "New gaps it raised"],
    "opt": ["In the current decision", "How it compared"],
    "crit": ["How the options did"],
    "cmp": ["Basis", "Option", "Criterion"],
    "asm": ["If it is wrong", "Why it is in doubt", "Rationale"],
    "assess": ["About", "Reasoning"],
    "ann": ["The synopsis", "The note", "Why it is stale", "How much is covered"],
    "q": ["Context"],
    "src": [],
}

# Words this page uses, beside the product's own, shown on the Status key for the kinds a case has.
WORDS = [("run", "Test", "Run"), ("inq", "Plan", "Inquiry"), ("hyp", "Explanation", "Hypothesis"),
         ("concl", "Conclusion", "Conclusion: the answer to an explanatory question"),
         ("dec", "Decision", "Decision: the answer to an evaluative question, a choice among options"),
         ("opt", "Option", "Option: one of the choices a decision weighs"),
         ("crit", "Criterion", "Criterion: what options are judged on; a hard one is a must-have"),
         ("cmp", "Comparison", "Comparison: one option judged on one criterion; the cells of the grid"),
         ("asm", "Assumption", "Assumption: something the decision takes as true without testing it"),
         (None, "Step", "journal sequence number (shown only under ID and commands)"),
         ("ann", "Note", "annotation (narrative note)"), ("ann", "Synopsis", "annotation with the synopsis role")]

VERDICT_WORD = {"supports": "supports it", "gaps_identified": "found gaps", "refutes": "refutes it", "weakens": "weakens it"}


def st_word(key):
    """A status in running text: its label in lower case."""
    return STATUS.get(key, (str(key).replace("_", " "),))[0].lower()


OPT_OUT = ("ineligible", "rejected", "ruled_out", "withdrawn", "retracted", "superseded")
GRID_NOTE = ("The short row and column labels are shortened by this viewer from each title; "
             "hover over or focus a label for the full title.")
LABEL_NOTE = "Short names are shortened by this viewer from each title; hover over or focus one for the full title."
CHOICE_NOTE = ("Derived by this viewer from the decision's choice reference. The product records no chosen or not-chosen "
               "state on options; each option's own status is on its screen.")


# The owner's choice of faces (round 3). Every face in app.css has a system
# fallback (Georgia, system-ui, ui-monospace), so the page still reads offline.
FONT_LINKS = ('<link rel="preconnect" href="https://fonts.googleapis.com">\n'
              '<link rel="stylesheet" href="https://fonts.googleapis.com/css2?family=IBM+Plex+Mono:wght@400;500'
              '&family=IBM+Plex+Sans:wght@400;500;600&family=Newsreader:opsz,wght@6..72,500;6..72,600&display=swap">')


def render_app(case, variant):
    model = AppModel(case, variant).build()
    data = json.dumps(model, ensure_ascii=False).replace("<", "\\u003c")
    here = Path(__file__).resolve().parent
    css = (here / "app.css").read_text()
    js = (here / "app.js").read_text()
    title = e(model["meta"]["title"])
    return (f"<title>{title}</title>\n{FONT_LINKS}\n<style>{css}</style>\n"
            f"<div id=\"app\" data-variant=\"{variant}\"><noscript>This page needs JavaScript to show the case.</noscript></div>\n"
            f"<script type=\"application/json\" id=\"case-data\">{data}</script>\n<script>\n{js}</script>\n")


def main():
    ap = argparse.ArgumentParser(description=__doc__, formatter_class=argparse.RawDescriptionHelpFormatter)
    ap.add_argument("--workspace", help="the case workspace (a copy; only read-only commands are run)")
    ap.add_argument("--binary", default=str(DEFAULT_BINARY))
    ap.add_argument("--sha256", default=DEFAULT_SHA256, help="expected binary digest; pass '' to skip the check")
    ap.add_argument("--out", required=True, help="HTML file to write")
    ap.add_argument("--dump", help="also save the collected JSON here, to re-render with --from-dump")
    ap.add_argument("--from-dump", help="render from a saved dump instead of running the binary")
    ap.add_argument("--display-workspace", default="./casework", help="workspace path shown in commands on the page")
    ap.add_argument("--variant", choices=("a", "b", "page"), default="a",
                    help="a: navigable app with a sidebar; b: summary and drill-down; page: the round-1 long page")
    args = ap.parse_args()
    if args.from_dump:
        dump = json.loads(Path(args.from_dump).read_text())
    elif args.workspace:
        dump = collect(Path(args.binary), Path(args.workspace).resolve(), args.sha256)
        if args.dump:
            Path(args.dump).write_text(json.dumps(dump))
    else:
        ap.error("give --workspace or --from-dump")
    case = Case(dump, args.display_workspace)
    page = Page(case).render() if args.variant == "page" else render_app(case, args.variant)
    out = Path(args.out)
    out.parent.mkdir(parents=True, exist_ok=True)
    out.write_text(page)
    print(f"wrote {out} ({len(page)} bytes, {len(dump['records'])} records)", file=sys.stderr)


if __name__ == "__main__":
    main()
