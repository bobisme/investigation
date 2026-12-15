"""Offline regressions for trace session isolation, resume, retry and freezing."""

import argparse
import json
import os
from pathlib import Path
import runpy
import sys
import tempfile
import unittest


HARNESS = runpy.run_path(str(Path(__file__).with_name("release-trial.py")))
GLOBALS = HARNESS["run_trial"].__globals__
FAMILY = "spent-038d6b1f-debugging-07"


class ReaderKeySetTest(unittest.TestCase):
    def test_every_spent_f48_variant_has_four_frozen_questions_and_valid_selectors(self):
        loop = runpy.run_path(str(Path(__file__).with_name("iterate.py")))
        dev = "spent-038d6b1f"
        pool, reserve = loop["family_pool"](dev, False)
        selected = loop["select_families"](pool, 48, 20261128)
        trace = HARNESS["TRACE"]
        files = {p.stem for p in trace["READER_KEY_DIR"].glob("*.json")}
        self.assertEqual(files, set(selected))
        self.assertFalse(files.intersection(reserve))
        cases = HARNESS["CaseSet"]("development", dev_set=dev, include_reserve=False)
        assignments = [{"id": family + variant["id"], "family": family, "variant": variant["id"]}
                       for family in selected for variant in cases.families[family]["variants"]]
        self.assertEqual(len(assignments), 96)
        policy = trace["plan_policy"](assignments, cases, 1, "haiku", HARNESS["BUDGETS"], HARNESS["DOCUMENTS"])
        self.assertEqual(len(policy["keys"]), 48)
        self.assertCountEqual(policy["reader_order"], [a["id"] for a in assignments])
        self.assertNotEqual(policy["reader_order"], [a["id"] for a in assignments])
        _, grader = trace["context"]()
        for a in assignments:
            rubric, prompt = trace["verified_rubric"](policy, a, grader)
            self.assertEqual(len(rubric["questions"]), 4)
            self.assertNotIn(a["family"], prompt)
            self.assertNotIn("alternatives", prompt.split("q1:")[0])
            self.assertNotIn("authoring_note", prompt)
            self.assertTrue(any(c["kind"] == "selector" for c in rubric["questions"][0]["components"]))


@unittest.skipUnless(HARNESS["bwrap_works"](), "reader requires bubblewrap")
class TraceRunnerTest(unittest.TestCase):
    def test_report_preserves_original_answer_and_reader_retries_in_isolation(self):
        with tempfile.TemporaryDirectory(prefix="trace-runner-test-") as directory:
            root = Path(directory)
            binary = root / "fixture-investigation"
            binary.write_text("#!/bin/sh\nexit 0\n", encoding="utf-8")
            trial = root / "trial"
            config = argparse.Namespace(
                split="development", dev_set="spent-038d6b1f", bin=str(binary), binary_commit="fixture",
                output=str(trial), model=["haiku"], seed=557142, backend="stub", backend_command=None,
                opened=None, trial_tasks=None, families_only=True, secondary=[], sandbox="bwrap", trace="none",
                subset_family=[FAMILY], subset_task_type=["family"], subset_variant=["original"],
                report_traceability=True, reader_model="haiku",
            )
            HARNESS["make_plan"](config)
            plan = HARNESS["read_json"](trial / "plan.json")
            self.assertEqual(len(plan["traceability"]["reader_order"]), 2)
            gate_file = root / "gates"
            gate = [sys.executable, "-c",
                    "import os,sys; open(sys.argv[1],'a').write(os.environ['RELEASE_TRIAL_NEXT']+'\\n')",
                    str(gate_file)]
            original_chat = GLOBALS["Stub"].chat
            retries = {"report": False, "reader": False}
            reader_sessions = []

            def scripted(stub, model, messages, tools, options, session_id, timeout):
                prompt = messages[1]["content"]
                if "report.ready" in prompt and not retries["report"]:
                    retries["report"] = True
                    raise OSError("simulated report infrastructure outage")
                if "submit_reader_answers" in {item["function"]["name"] for item in tools} and len(messages) == 2:
                    self.assertNotIn("private", prompt)
                    self.assertNotIn("investigation", prompt)
                    self.assertNotIn("Recorded answer", prompt)
                    self.assertNotIn("working record", prompt)
                    self.assertNotIn(FAMILY, prompt)
                    reader_sessions.append(session_id)
                    if not retries["reader"]:
                        retries["reader"] = True
                        raise OSError("simulated reader infrastructure outage")
                return original_chat(stub, model, messages, tools, options, session_id, timeout)

            GLOBALS["Stub"].chat = scripted
            try:
                results = HARNESS["run_trial"](trial, before_each=gate, quiet=True)
                self.assertEqual(len(results), 2)
                self.assertEqual(len(gate_file.read_text().splitlines()), 3)
                with self.assertRaisesRegex(HARNESS["HarnessError"], "run read-trace before grading"):
                    HARNESS["grade_trial"](trial)
                self.assertFalse((trial / "grades").exists())
                originals = {}
                for result in results:
                    run = trial / "runs" / result["assignment"]["id"]
                    originals[run] = (run / "answer.json").read_bytes(), result["cost"]
                    self.assertEqual(list(result["phases"]), ["investigator", "successor"])
                    self.assertEqual(result["traceability"]["report"]["status"], "ok")
                    self.assertTrue(result["traceability"]["report_phase"]["isolation"]["pass"])
                    self.assertEqual(result["traceability"]["blinding"]["status"], "ok")
                    self.assertFalse((run / "work/report.md").exists())
                self.assertEqual(HARNESS["run_trial"](trial, before_each=gate, quiet=True), [])
                replayed = HARNESS["read_trace_trial"](trial, before_each=gate, quiet=True)
                self.assertEqual(len(set(reader_sessions)), 3)
                self.assertEqual(len(gate_file.read_text().splitlines()), 6)
                self.assertEqual([reader["status"] for reader in replayed], ["completed", "completed"])
                for outcome in replayed:
                    self.assertEqual(len(outcome["questions"]), 4)
                    self.assertTrue(outcome["isolation"]["read_only_inputs"])
                    self.assertTrue(outcome["isolation"]["network_isolated"])
                    self.assertGreater(outcome["effort"]["wall_ms"], 0)
                    self.assertEqual(outcome["effort"]["shell_calls"], 2)
                self.assertEqual([a["status"] for a in replayed[0]["attempts"]], ["crashed", "completed"])
                self.assertEqual(replayed, HARNESS["read_trace_trial"](trial, before_each=gate, quiet=True))
                self.assertEqual(len(gate_file.read_text().splitlines()), 6)
                for run, (answer, cost) in originals.items():
                    self.assertEqual((run / "answer.json").read_bytes(), answer)
                    updated = json.loads((run / "run.json").read_bytes())
                    self.assertEqual(updated["cost"], cost)
                    schema = HARNESS["read_json"](HARNESS["ROOT"] / "training/release-trial/run-record.schema.json")
                    self.assertEqual(HARNESS["schema_check"](updated, schema), [])
                    self.assertEqual(HARNESS["schema_check"](
                        {k: v for k, v in updated.items() if k != "traceability"}, schema), [])
                    self.assertTrue(HARNESS["schema_check"]({**updated, "traceability": {}}, schema))
                    self.assertEqual(updated["traceability"]["answer_sha256"], HARNESS["sha_bytes"](answer))
                self.assertTrue(HARNESS["grade_trial"](trial)["reconcile"]["complete"])
                self.assertTrue(HARNESS["verify"](trial)["ok"])
            finally:
                GLOBALS["Stub"].chat = original_chat
                # The frozen fixture is read-only. Restore write permission for TemporaryDirectory.
                if trial.exists():
                    for base, _, _ in os.walk(trial):
                        Path(base).chmod(0o700)


if __name__ == "__main__":
    unittest.main()
