#!/usr/bin/env python3
"""Synthetic tests for traceability denominators, weighting and bootstrap behavior."""

from copy import deepcopy
import json
from pathlib import Path
import runpy
from tempfile import TemporaryDirectory
import unittest


MODULE = runpy.run_path(str(Path(__file__).with_name("trace_analysis.py")))
EFFORT = {"shell_calls": 3, "wall_ms": 200, "input_tokens": 10, "output_tokens": 20,
          "budget_input_tokens": 9, "cap_hits": []}


def attempt(status="completed", cap_hits=None):
    return {"status": status, "cost": {key: value for key, value in EFFORT.items() if key != "cap_hits"},
            "cap_hits": cap_hits or [],
            "isolation": {"pass": True, "enforced": True, "network_isolated": True, "read_only_inputs": True}}


def row(family, domain, arm, *, variant="original", model="a", coverage=1,
        reader_score=1, promotions=0, status="completed"):
    phase = attempt()
    reader = {"status": "completed", "score": reader_score, "effort": deepcopy(EFFORT),
              "attempts": [attempt()], "model": "hosted-reader", "identifier": "test-host:reader",
              "questions": [{"id": f"q{i}", "answer": {"text": "submitted"}} for i in range(1, 5)]}
    return {
        "assignment": {"id": f"{family}-{variant}-{model}-{arm}", "family": family, "variant": variant,
                       "domain": domain, "arm": arm, "model": model, "task_type": "family", "primary": True},
        "status": status, "answer_grade": {"accuracy": 0.5},
        "traceability": {"report": {"status": "ok", "bytes": 120}, "coverage": coverage, "accuracy": 1,
                         "claims": [{"id": "c1"}], "citations": [{"claim_id": "c1", "valid": True}],
                         "blinding": {"status": "ok", "transformations": []},
                         "report_phase": {**phase, "attempts": [phase]}, "reader": reader,
                         "overclaims": {"count": promotions, "matches": []}},
    }


def analyze(rows, *, plan=None, meta=None):
    with TemporaryDirectory() as name:
        trial = Path(name) / "trial"
        (trial / "grades").mkdir(parents=True)
        graded = trial / "grades/graded-runs.json"
        document = json.dumps(rows)
        graded.write_text(document, encoding="utf-8")
        if plan is not None:
            (trial / "plan.json").write_text(json.dumps(plan), encoding="utf-8")
        if meta is not None:
            (trial.parent / "iterate.json").write_text(json.dumps({**meta, "trial": str(trial)}), encoding="utf-8")
        result = MODULE["analyze"](trial)
        assert graded.read_text(encoding="utf-8") == document
        return result


class AnalysisTests(unittest.TestCase):
    def test_missing_report_keeps_zeros_and_blind_failure_loses_only_reader_outcomes(self):
        missing = row("one", "source", "inv", status="timed_out")
        missing["answer_grade"]["accuracy"] = 0.8
        missing["traceability"].update(report={"status": "missing", "reason": "invalid_utf8", "bytes": 10},
                                       blinding=None, reader=None)
        blind = row("two", "debug", "inv", promotions=2)
        blind["traceability"].update(reader=None, blinding={
            "status": "blind_failed", "reason": "protected identifier",
            "transformations": [{"kind": "remove_appendix", "before": "é", "after": ""}],
        })
        healthy = [row("one", "source", "notes", promotions=1), row("two", "debug", "notes")]
        result = analyze([missing, blind, *healthy])
        overall = result["overall"]
        inv = overall["by_arm"]["inv"]
        pairs = overall["paired"]
        self.assertEqual(inv["metrics"]["missing_reports"]["mean"], 0.5)
        self.assertEqual(inv["metrics"]["coverage"]["mean"], 0.5)
        self.assertEqual(inv["metrics"]["accuracy"]["mean"], 0.5)
        self.assertEqual(inv["metrics"]["reader_score"]["observed"], 1)
        self.assertEqual(inv["metrics"]["reader_score"]["sum"], 0)
        self.assertEqual(inv["metrics"]["answer_correctness"]["mean"], 0.65)
        self.assertEqual(inv["report_reasons"], {"invalid_utf8": 1})
        self.assertEqual(inv["blinding_transformations"], {"remove_appendix": 1})
        self.assertEqual(inv["blinding_removed_bytes"], 2)
        self.assertEqual(inv["extraction"], {"reports": 1, "claims": 1, "citations": 1,
                                             "cited_claims": 1, "valid_citations": 1})
        self.assertEqual(pairs["coverage"]["complete_pairs"], 2)
        self.assertEqual(pairs["coverage"]["estimate"], -0.5)
        self.assertIsNone(pairs["coverage"]["interval"])
        self.assertEqual(pairs["reader_score"]["complete_pairs"], 1)
        self.assertEqual(pairs["reader_score"]["excluded_by_arm"]["inv"], {"blind_failed": 1})
        self.assertEqual(pairs["reader_score"]["domains_without_matches"], ["debug"])
        self.assertIsNone(pairs["reader_score"]["estimate"])
        self.assertEqual(pairs["false_promotion_count"]["complete_pairs"], 1)
        self.assertEqual(pairs["false_promotion_count"]["excluded_by_arm"]["inv"], {"missing_report": 1})
        self.assertEqual(pairs["false_promotion_count"]["per_domain"]["debug"]["estimate"], 2)

    def test_failures_are_metric_specific_and_retry_effort_is_measured(self):
        a = row("a", "debug", "inv", reader_score=0)
        reader = a["traceability"]["reader"]
        reader.update(status="crashed", score=None, attempts=[attempt("crashed"), attempt("crashed")])
        for grade in reader["questions"]:
            grade["answer"] = None
        b = row("b", "debug", "inv", reader_score=0.5)
        reader = b["traceability"]["reader"]
        reader.update(status="timed_out", attempts=[attempt("crashed"), attempt("timed_out", ["wall_time"])])
        reader["effort"]["cap_hits"] = ["wall_time"]
        c = row("c", "debug", "inv")
        c["traceability"]["report_phase"].update(status="crashed", attempts=[attempt("crashed"), attempt("crashed")])
        c["traceability"].update(report={"status": "unavailable"}, reader=None)
        d = row("d", "debug", "inv", status="harness_error")
        e = row("e", "debug", "inv", status="crashed")
        e["infrastructure_failure"] = True
        for unavailable in (d, e):
            unavailable["traceability"].update(report={"status": "unavailable"}, reader=None, report_phase=None)
        f = row("f", "debug", "inv", status="not_run")
        del f["traceability"]
        notes = [row(name, "debug", "notes", reader_score=0.75) for name in "abcdef"]
        result = analyze([a, b, c, d, e, f, *notes])["overall"]
        inv = result["by_arm"]["inv"]
        pairs = result["paired"]
        self.assertEqual(pairs["answer_correctness"]["complete_pairs"], 3)
        self.assertEqual(inv["void_assignments"], 1)
        self.assertEqual(pairs["coverage"]["complete_pairs"], 2)
        self.assertEqual(pairs["reader_score"]["complete_pairs"], 1)
        self.assertEqual(pairs["reader_score"]["estimate"], -0.25)
        self.assertEqual(pairs["reader_score"]["excluded_by_arm"]["inv"], {
            "not_run": 1, "participant_infrastructure_failure": 1, "reader_crashed": 1,
            "report_phase_crashed": 1, "void_harness_error": 1,
        })
        self.assertEqual(pairs["reader_wall_ms"]["complete_pairs"], 2)
        self.assertEqual(pairs["qualified_reader_wall_ms"]["complete_pairs"], 0)
        self.assertEqual(result["by_arm"]["notes"]["metrics"]["qualified_reader_wall_ms"]["observed"], 6)
        self.assertEqual(inv["reader_attempts"]["metrics"]["cap_hit"]["sum"], 1)
        self.assertEqual(inv["reader_attempts"]["statuses"], {"crashed": 3, "timed_out": 1})
        self.assertEqual(inv["reader_attempts"]["metrics"]["wall_ms"]["observed"], 4)
        self.assertEqual(inv["reader_attempts"]["isolation"]["read_only_inputs"], {"passed": 4})
        self.assertEqual(inv["question_records"]["q4"], {"records": 2, "expected": 2, "answers_present": 1})

    def test_match_then_aggregate_and_bootstrap_is_reproducible(self):
        rows = []
        for family, domain in (("a", "small"), ("b", "large"), ("c", "large"), ("d", "large")):
            for model in ("a", "b"):
                for variant in ("original", "twin"):
                    cli = 1 if family == "a" else {"b": 0.5, "c": 0.75, "d": 0.25}[family]
                    if family == "a" and model == "b":
                        cli = 0.5
                    if family == "a" and variant == "twin":
                        cli -= 0.25
                    rows.extend([row(family, domain, "inv", variant=variant, model=model, coverage=cli),
                                 row(family, domain, "notes", variant=variant, model=model, coverage=0)])
        # The surviving CLI run is counted in its unpaired arm, but never in a paired family difference.
        rows = [entry for entry in rows if entry["assignment"]["id"] != "a-twin-b-notes"]
        result = analyze(rows)
        self.assertEqual(result, analyze(list(reversed(rows))))
        coverage = result["overall"]["paired"]["coverage"]
        self.assertEqual(coverage["planned_pairs"], 16)
        self.assertEqual(coverage["complete_pairs"], 15)
        self.assertEqual(coverage["excluded_by_arm"], {"inv": {}, "notes": {"arm_assignment_absent": 1}})
        self.assertEqual(coverage["estimate"], 0.625)
        self.assertEqual(coverage["per_domain"]["small"]["estimate"], 0.75)
        self.assertEqual(result["overall"]["by_arm"]["inv"]["metrics"]["coverage"]["mean"], 0.5625)
        self.assertEqual(result["per_model"]["a"]["paired"]["coverage"]["estimate"], 0.6875)
        self.assertEqual(result["per_model"]["b"]["paired"]["coverage"]["estimate"], 0.5)
        self.assertEqual(coverage["interval"], {"low": 0.5, "high": 0.75, "replicates": 10_000})
        self.assertIn("95% interval", MODULE["markdown"](result))

    def test_historical_records_allow_answer_only_and_load_conditions(self):
        rows = [row("a", "source", arm) for arm in ("inv", "notes")]
        for entry in rows:
            del entry["traceability"]
        result = analyze(rows, plan={
            "host": {"machine": "test"}, "budget_set": "dev",
            "traceability": {"reader_model": "r", "reader_budget": {"seconds": 20},
                             "report_budget": {"seconds": 30}},
            "backend": {"description": {"models": {"r": "reader host"}, "provider": "test",
                                         "version": "stub"}},
        }, meta={"hosts": {"a": "test-host"}, "lanes": [{"host": "test-host", "name": "lane1", "assignments": rows}]})
        pairs = result["overall"]["paired"]
        self.assertEqual(pairs["answer_correctness"]["estimate"], 0)
        self.assertEqual(pairs["coverage"]["excluded_by_arm"],
                         {"inv": {"traceability_unrecorded": 1}, "notes": {"traceability_unrecorded": 1}})
        self.assertEqual(result["conditions"]["lanes"], [{"assignments": 2, "host": "test-host", "name": "lane1"}])
        self.assertEqual(result["conditions"]["reader_host"], "reader host")
        self.assertEqual(result["conditions"]["reader_budget"], {"seconds": 20})
        self.assertIn("Reader host", MODULE["markdown"](result))


if __name__ == "__main__":
    unittest.main()
