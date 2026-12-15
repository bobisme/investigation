#!/usr/bin/env python3
"""Exercise the reader grader without a hosted session or development keys."""
import copy
import json
from pathlib import Path
import unittest

import trace_reader as reader


def fixture():
    selector = {"document": "sample.txt", "start_line": 1, "end_line": 1}
    text = lambda name, pattern: {"id": name, "kind": "text", "alternatives": [[pattern]], "reject": ["not closed"]}
    rubric = {"version": 1, "questions": [
        {"id": "q1", "question": "Which lines support the answer?", "components": [
            text("answer", "closed"), {"id": "lines", "kind": "selector", "any_of": [selector]}]},
        {"id": "q2", "question": "Which alternative and evidence?", "components": [text("rival", "rival")]},
        {"id": "q3", "question": "What limitation?", "components": [text("limit", "pressure")]},
        {"id": "q4", "question": "What result would change the answer?", "components": [text("followup", "reopen")]},
    ]}
    answers = {"q1": {"text": "Valve A closed", "citations": [dict(selector)]},
               "q2": {"text": "rival ruled out", "citations": []},
               "q3": {"text": "pressure", "citations": []},
               "q4": {"text": "reopen if pressure falls", "citations": []}}
    return rubric, answers


class ReaderTests(unittest.TestCase):
    def test_pilot_keys(self):
        root = Path(__file__).resolve().parents[1] / "training/release-trial/spent-038d6b1f/reader-keys"
        for family in ("debugging-07", "measurement-17"):
            key = json.loads((root / f"spent-038d6b1f-{family}.json").read_text())
            self.assertEqual(key["family"], f"spent-038d6b1f-{family}")
            self.assertEqual(set(key["variants"]), {"original", "missing" if family.startswith("debugging") else "cosmetic"})
            for rubric in key["variants"].values():
                reader.validate_rubric(rubric)
                self.assertEqual(len(reader.public_questions(rubric)), 4)

    def test_pilot_reference_answers(self):
        root = Path(__file__).resolve().parents[1] / "training/release-trial/spent-038d6b1f/reader-keys"
        cases = {
            ("debugging-07", "original"): [
                ("The UPC option caused shortened codes", 3), ("not applicable; neither rival is conclusively ruled out; sync was not inspected", None),
                ("The sync was not inspected", None), ("Shortened codes with the option off would undermine the explanation", None)],
            ("debugging-07", "missing"): [
                ("The option explanation is unconfirmed", 3), ("not applicable; neither rival is conclusively ruled out; option was not read", None),
                ("The option setting was not read", None), ("Switch the option off; no drop would rule it out", None)],
            ("measurement-17", "original"): [
                ("A real regression in merged p99", 2), ("The averaging artifact is ruled out: merged p99 persisted", 3),
                ("The query mechanism is untested", None), ("Restore the join in a load test; p99 falling near 121 supports the mechanism", None)],
            ("measurement-17", "cosmetic"): [
                ("A real regression in merged p99", 4), ("The averaging artifact is ruled out: merged p99 persisted", 2),
                ("The query mechanism is untested", None), ("Restore the join in a load test; p99 falling near 121 supports the mechanism", None)],
        }
        for (family, variant), rows in cases.items():
            key = json.loads((root / f"spent-038d6b1f-{family}.json").read_text())
            answers = {}
            for i, (text, line) in enumerate(rows, 1):
                answers[f"q{i}"] = {"text": text, "citations": ([{"document": "update.txt", "start_line": line,
                              "end_line": line}] if line else []), "not_applicable": text.startswith("not applicable")}
            with self.subTest(family=family, variant=variant):
                self.assertEqual(reader.grade_reader(key["variants"][variant], answers)["score"], 1)
                if family == "debugging-07":
                    answers["q2"]["text"] = "not applicable"
                    self.assertEqual(reader.grade_reader(key["variants"][variant], answers)["questions"][1]["score"], 0)

    def test_measurement_na_requires_authored_reason(self):
        root = Path(__file__).resolve().parents[1] / "training/release-trial/spent-038d6b1f/reader-keys"
        key = json.loads((root / "spent-038d6b1f-measurement-02.json").read_text())
        rubric = key["variants"]["missing"]
        answer = {"q2": {"text": "not applicable", "not_applicable": True, "citations": []}}
        self.assertLess(reader.grade_reader(rubric, answer)["questions"][1]["score"], 1)
        answer["q2"]["text"] = "not applicable: cold cache confounds the comparison and warm steady data is missing"
        self.assertEqual(reader.grade_reader(rubric, answer)["questions"][1]["score"], 1)

    def test_complete_missing_and_partial(self):
        rubric, answers = fixture()
        self.assertEqual(reader.grade_reader(rubric, answers)["score"], 1)
        del answers["q2"]
        self.assertEqual(reader.grade_reader(rubric, answers)["score"], .75)
        answers["q1"]["citations"][0]["start_line"] = 2
        self.assertEqual(reader.grade_reader(rubric, answers)["questions"][0]["score"], 0)

    def test_wrong_selector_and_contradiction(self):
        rubric, answers = fixture()
        answers["q1"]["citations"] = [{"document": "sample.txt", "start_line": 1, "end_line": 100}]
        self.assertEqual(reader.grade_reader(rubric, answers)["questions"][0]["score"], .5)
        answers["q1"]["text"] = "closed, but not closed"
        self.assertEqual(reader.grade_reader(rubric, answers)["questions"][0]["score"], 0)

    def test_na_requires_permission_and_explicit_statement(self):
        rubric, answers = fixture()
        answers["q2"] = {"text": "not applicable", "not_applicable": True, "citations": []}
        self.assertEqual(reader.grade_reader(rubric, answers)["questions"][1]["score"], 0)
        rubric["questions"][1].update(allow_not_applicable=True, not_applicable_reason="No rival exists")
        self.assertEqual(reader.grade_reader(rubric, answers)["questions"][1]["score"], 0)
        answers["q2"]["text"] = "not applicable; no rival exists"
        self.assertEqual(reader.grade_reader(rubric, answers)["questions"][1]["score"], 1)
        answers["q2"]["text"] = "rival ruled out"
        self.assertEqual(reader.grade_reader(rubric, answers)["questions"][1]["score"], 0)

    def test_rubric_rejected_and_prompt_hides_key(self):
        rubric, _ = fixture()
        self.assertNotIn("pressure", reader.reader_prompt(rubric))
        invalid = copy.deepcopy(rubric)
        invalid["questions"][0]["components"] = []
        with self.assertRaises(ValueError):
            reader.grade_reader(invalid, {})
        self.assertEqual(reader.grade_reader(rubric, None)["score"], 0)


if __name__ == "__main__":
    unittest.main()
