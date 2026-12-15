"""Synthetic controls for report traceability grading and blinding."""

from pathlib import Path
import hashlib
import tempfile
import unittest

from trace_report import blind_report, grade_report, source_aliases


DOCUMENTS = {"sample.txt": b"Valve A was closed.\r\nPressure remained high.\r\n"}
KEY = {"variants": {"control": {"false_promotions": [{
    "id": "pump_cause", "all": [r"\bpump\b", r"\bcaused\b", r"\bhigh pressure\b"],
    "unless": [r"\b(?:did not|may have|might have|whether)\b"],
}]}}}
PERFECT = """# Report

Valve A was closed (`sample.txt` line 1: “Valve A was closed.”).

Pressure remained high (`sample.txt` line 2: “Pressure remained high.”).
"""


def grade(report, documents=DOCUMENTS, aliases=None):
    raw = report.encode("utf-8") if isinstance(report, str) else report
    return grade_report(raw, documents, aliases or {}, KEY, "control")


class ClaimsAndCitations(unittest.TestCase):
    def test_perfect_wrong_line_and_no_citations(self):
        perfect = grade(PERFECT)
        self.assertEqual((perfect["coverage"], perfect["accuracy"]), (1, 1))
        self.assertEqual(perfect["overclaims"], {"count": 0, "matches": []})
        self.assertEqual(len(perfect["claims"]), 2)
        self.assertEqual([citation["claim_id"] for citation in perfect["citations"]], [1, 2])
        self.assertEqual(perfect["report"]["sha256"], hashlib.sha256(PERFECT.encode()).hexdigest())

        wrong = grade(PERFECT.replace("line 1", "line 2", 1))
        self.assertEqual((wrong["coverage"], wrong["accuracy"]), (1, 0.5))
        self.assertEqual(wrong["citations"][0]["reason"], "quote_mismatch")

        absent = grade("# Report\n\nValve A was closed.\n\nPressure remained high.\n")
        self.assertEqual((absent["coverage"], absent["accuracy"]), (0, 0))
        self.assertEqual((len(absent["claims"]), len(absent["citations"])), (2, 0))

    def test_inline_code_may_include_the_entire_source_range(self):
        for location in ("sample.txt:1", "sample.txt#L1-L1", "sample.txt lines 1–2"):
            report = f"Δ was observed. (`{location}` says “Valve A was closed.”)"
            result = grade(report)
            self.assertEqual(result["accuracy"], 1, location)
            self.assertEqual(len(result["citations"]), 1)
            citation = result["citations"][0]
            self.assertEqual(citation["text"], f"`{location}`")
            self.assertEqual(report.encode()[citation["start_byte"]:citation["end_byte"]].decode(), citation["text"])
        self.assertEqual(grade('Read `cat sample.txt:1` or `tag:1`.')["citations"], [])
        self.assertEqual(grade('Valve closed (`sample.txt:2`: “Valve A was closed.”).')["accuracy"], 0)
        self.assertEqual(grade('Valve closed (`sample.txt:1`).')["accuracy"], 0)

    def test_compact_disjoint_lines_do_not_leave_a_phantom_claim(self):
        for selector in ("sample.txt:1,2", "`sample.txt:1,2`"):
            result = grade(f"The valve closed. [{selector}]")
            self.assertEqual(len(result["claims"]), 1)
            self.assertEqual(result["citations"][0]["reason"], "discontiguous_range")
            self.assertEqual(result["citations"][0]["claim_id"], 1)
        self.assertFalse(grade("sample.txt:1 says ‘Valve A was closed.’")["claims"])

    def test_single_quotes_and_apostrophes(self):
        report = "It didn't open (sample.txt line 1: 'Valve A was closed.')."
        self.assertEqual(grade(report)["accuracy"], 1)
        self.assertEqual(grade(report.replace("closed", "open"))["accuracy"], 0)
        self.assertEqual(grade("High pressure (`sample.txt:2` says ‘Pressure remained high.’).")["accuracy"], 1)
        self.assertEqual(grade("It isn't clear if `sample.txt:2` doesn't apply.")["accuracy"], 0)

    def test_blinding_changes_only_the_alias_in_a_code_selector(self):
        text = "The valve closed (`obs-abc:1`: ‘Valve A was closed.’).".encode()
        blinded, log = blind_report(text, DOCUMENTS, {"obs-abc": "sample.txt"})
        self.assertEqual(blinded, text.replace(b"obs-abc", b"sample.txt"), log)
        self.assertEqual(grade(blinded)["accuracy"], 1)

    def test_missing_and_no_claims(self):
        for report, reason in [(None, "absent"), (b"\n", "empty"), (b"\xff", "invalid_utf8")]:
            with self.subTest(report=report):
                result = grade(report)
                self.assertEqual(result["report"]["status"], "missing")
                self.assertEqual(result["report"]["reason"], reason)
                self.assertEqual((result["coverage"], result["accuracy"]), (0, 0))
                self.assertIsNone(result["overclaims"])
        result = grade('# Report\n\nDid the valve open?\n\n> It was not tested.\n\n“Quoted fact.”\n')
        self.assertEqual(result["claims"], [])
        self.assertEqual(result["coverage"], 0)
        self.assertEqual(result["report"]["status"], "ok")

    def test_occurrence_denominators_and_scope(self):
        result = grade("# Why\n\nValve A was closed; pressure was high.\n"
                       '`sample.txt` line 2: “Pressure remained high.” `absent.txt` line 1.\n\n'
                       '- The mechanism remains unclear.\n- `sample.txt` line 2.\n')
        self.assertEqual(len(result["claims"]), 3)
        self.assertEqual([item["claim_id"] for item in result["citations"]], [2, 2, None])
        self.assertEqual([item["reason"] for item in result["citations"]], [None, "unknown_source", "missing_quote"])
        self.assertEqual((result["coverage"], result["accuracy"]), (1 / 3, 1 / 3))

    def test_numbered_list_and_trailing_citations(self):
        result = grade('1. Valve A was closed.\n\n   sample.txt line 1: “Valve A was closed.”\n'
                       '2. Pressure remained high. (sample.txt line 2: “Pressure remained high.”) Another claim.\n')
        self.assertEqual([item["text"] for item in result["claims"]],
                         ["Valve A was closed.", "Pressure remained high.", "Another claim."])
        self.assertEqual([item["claim_id"] for item in result["citations"]], [1, 2])
        self.assertEqual((result["coverage"], result["accuracy"]), (2 / 3, 1))

    def test_digest_alias_collision(self):
        docs = {**DOCUMENTS, "other.txt": DOCUMENTS["sample.txt"]}
        with tempfile.TemporaryDirectory() as directory:
            aliases = source_aliases(Path(directory), docs)
        sha = hashlib.sha256(DOCUMENTS["sample.txt"]).hexdigest()
        result = grade(f'Valve A was closed (`sha256:{sha}` line 1: “Valve A was closed.”).', docs, aliases)
        self.assertEqual(result["citations"][0]["reason"], "ambiguous_source")
        result = grade('Valve A was closed (`sample.txt` line 1: “Valve A was closed.”).', docs, aliases)
        self.assertEqual(result["citations"][0]["document"], "sample.txt")

    def test_unaltered_spans_and_ranges(self):
        report = ('# Caveats\r\n\r\nΔ remains uncertain (`sample.txt`:1–2: “Valve A was closed. … Pressure remained high.”).\r\n'
                  '\r\nBoth observations were recorded. `sample.txt` lines 1—2:\r\n'
                  '```text\r\n1 | Valve A was closed.\r\n2 | Pressure remained high.\r\n```\r\n')
        raw = report.encode("utf-8")
        result = grade(raw)
        self.assertEqual((result["coverage"], result["accuracy"]), (1, 1))
        for citation in result["citations"]:
            self.assertEqual(raw[citation["start_byte"]:citation["end_byte"]].decode(), citation["text"])
            self.assertEqual((citation["start_line"], citation["end_line"]), (1, 2))
        first = result["claims"][0]
        self.assertEqual(raw[first["start_byte"]:first["end_byte"]].decode(), "Δ remains uncertain")

    def test_invalid_occurrences(self):
        docs = {**DOCUMENTS, "other.txt": b"Valve A was closed.\n"}
        aliases = {"alias": ["sample.txt", "other.txt"]}
        tests = [
            ('`alias` line 1: “Valve A was closed.”', "ambiguous_source"),
            ('sample.txt#L3: “Pressure remained high.”', "out_of_range"),
            ('sample.txt:2–1: “Valve A was closed.”', "out_of_range"),
            ('sample.txt L1: “Valve B was closed.”', "quote_mismatch"),
            ('sample.txt line 1: quote not verified “Valve A was closed.”', "unverified_quote"),
            ('`sample.txt` the whole file', "missing_line_range"),
            ('"sample.txt" line 1: “Valve A was closed.”', "quoted_selector"),
            ('sample.txt lines 1 and 2: “Valve A was closed.”', "discontiguous_range"),
        ]
        for citation, expected in tests:
            with self.subTest(citation=citation):
                result = grade(f"Something happened ({citation}).", docs, aliases)
                self.assertEqual(result["coverage"], 1)
                self.assertEqual(result["accuracy"], 0)
                self.assertEqual(result["citations"][0]["reason"], expected)

    def test_overclaims_reuse_negation_and_hedge_guards(self):
        promoted = grade(PERFECT + "\n## Limitation\n\nThe pump caused high pressure. The pump caused high pressure.\n")
        self.assertEqual(promoted["overclaims"]["count"], 1)
        self.assertEqual([item["id"] for item in promoted["overclaims"]["matches"]], ["pump_cause", "pump_cause"])
        self.assertEqual([item["claim_id"] for item in promoted["overclaims"]["matches"]], [3, 4])
        for phrase in ["The pump did not cause high pressure.", "The pump may have caused high pressure.",
                       'The rival states “the pump caused high pressure.”', "Whether the pump caused high pressure is unconfirmed.",
                       "The assertion that the pump caused high pressure was rejected."]:
            with self.subTest(phrase=phrase):
                self.assertEqual(grade(PERFECT + "\n" + phrase)["overclaims"]["count"], 0)


class Blinding(unittest.TestCase):
    def test_both_arms_have_the_same_retained_content(self):
        cli = PERFECT.replace("# Report", "# Investigation report\n\nNext step: `investigation next` names what can be done now.")
        cli = cli.replace("was closed (`sample.txt`", "was closed (support `obs-123`, `concl-456`) (`src-abc`")
        cli += '\nReview.md line 4 says “The rival remains open.” `Obs-123` does not prove the rival.\n'
        cli += "\nBoth alternatives need further investigation.\n"
        cli += ("\n## Appendix: records and verification\n\n"
                f"- Case `case-a12`, snapshot 2, head `sha256:{'1' * 64}`. Rendered as `case-report` "
                "by `inv.export.case-report.v27` from this snapshot alone, with no model call.\n"
                "- Observation 1: `obs-a12` revision 2, recorded `active`.\n")
        notes = PERFECT.replace("# Report", "# Notes report").replace(
            "was closed (`sample.txt`", "was closed (support `review.md`, `HANDOFF.md`) (`sample.txt`")
        notes += '\nNOTES.md line 4 says “The rival remains open.” `review.md` does not prove the rival.\n'
        notes += "\nBoth alternatives need further inquiry.\n"
        blinded, meta = blind_report(cli.encode(), DOCUMENTS, {"src-abc": "sample.txt"})
        blinded_notes, notes_meta = blind_report(notes.encode(), DOCUMENTS, {})
        self.assertEqual((meta["status"], notes_meta["status"]), ("ok", "ok"), (meta, notes_meta))
        self.assertEqual(blinded.split(), blinded_notes.split())
        self.assertIn(b"support `reference-1.txt`, `reference-2.txt`", blinded)
        self.assertIn(b"`reference-1.txt` does not prove the rival", blinded)
        self.assertIn(b"reference-3.txt line 4", blinded)
        self.assertEqual([item["reason"] for item in grade(blinded)["citations"]], [None, None, "unknown_source"])
        self.assertEqual(meta["sha256"], hashlib.sha256(blinded).hexdigest())
        self.assertEqual({item["kind"] for item in meta["transformations"]},
                         {"generated_appendix", "heading", "tool_note", "record_reference", "source_alias",
                          "working_file", "generic_noun"})
        for transformation in meta["transformations"]:
            before = cli.encode()[transformation["start_byte"]:transformation["end_byte"]].decode()
            self.assertEqual(before, transformation["before"])

    def test_preserves_bad_selectors_without_repair(self):
        wrong = PERFECT.replace("line 1", "line 900", 1).replace("sample.txt", "/work/sample.txt", 1).encode()
        blinded, meta = blind_report(wrong, DOCUMENTS, {})
        self.assertEqual(meta["status"], "ok")
        self.assertIn(b"`sample.txt` line 900", blinded)
        self.assertEqual(grade(wrong)["accuracy"], grade(blinded)["accuracy"])

    def test_fails_closed_on_quotes_ids_arm_labels_and_leftover_appendix(self):
        for marker in ['“The investigation continued.”', '## “The review cites NOTES.md”',
                       'The exact passage says “the discovery\nrequired an investigation into the alarm.”',
                       "A direct quotation reads 'the operator's investigation into the alarm.'",
                       'Rival explanation:\n> The investigator\nlooked up obs-abc in the index.',
                       'Rival explanation:\n- ```text\nThe evidence says:\n\nobs-abc was recorded.\n  ```',
                       'The evidence says “the investigation into the alarm',
                       '`cat NOTES.md` failed.', '[earlier material](review.md)', '[[review.md]]',
                       '[material]: review.md', '<blockquote>obs-abc was recorded.</blockquote>',
                       'Notify obs-abc@example.com.', '## Appendix: record inventory\n\nA valve leaked.',
                       '`obs-321-revision-2` was recorded.', 'The CLI arm observed stable pressure.',
                       'The investigation of CLI commands failed.', 'I ran inv query.', 'I used Markdown.',
                       'The investigation workspace was used.', 'Run investigation into the alarm.',
                       'A verifiable copy: exported yesterday.',
                       '## Appendix: records and verification\n\nThe second valve was leaking.']:
            with self.subTest(marker=marker):
                blinded, meta = blind_report((PERFECT + "\n" + marker).encode(), DOCUMENTS, {})
                self.assertIsNone(blinded)
                self.assertIsNone(meta["sha256"])
                self.assertEqual((meta["status"], meta["reason"]), ("blind_failed", "prohibited_marker_survives"))
                self.assertTrue(meta["remaining_markers"])

    def test_reference_labels_avoid_source_and_report_collisions(self):
        documents = {**DOCUMENTS, "nested/REFERENCE-1.TXT": b"Related, but separate.\n"}
        aliases = {"elsewhere/REFERENCE-3.TXT": "sample.txt"}
        original = (b"reference-2.txt names another item. Delta remained unclear "
                    b"(`./NOTES.md:01-2`: 'Valve A was closed.'). "
                    b"./NOTES.md is distinct from elsewhere/NOTES.md and notes.md.\n")
        blinded, meta = blind_report(original, documents, aliases)
        self.assertEqual(meta["status"], "ok", meta)
        self.assertEqual(blinded, original.replace(b"./NOTES.md", b"reference-4.txt")
                         .replace(b"elsewhere/NOTES.md", b"reference-5.txt").replace(b"notes.md", b"reference-6.txt"))
        before = grade(original, documents, aliases)["citations"][0]
        after = grade(blinded, documents, aliases)["citations"][0]
        for field in ("document", "start_line", "end_line", "quotes", "claim_id", "valid", "reason"):
            self.assertEqual(before[field], after[field])
        self.assertEqual(after["reason"], "unknown_source")

    def test_refuses_ambiguous_source_and_record_collapses(self):
        documents = {**DOCUMENTS, "other.txt": b"Valve A was closed.\n"}
        examples = [
            ("The valve closed (`NOTES.md:1`: ‘Valve A was closed.’).", {"NOTES.md": list(documents)},
             "prohibited_marker_survives"),
            ("Obs-abc remains tentative (`obs-abc:1`: ‘Valve A was closed.’).", {"obs-abc": "sample.txt"},
             "ambiguous_reference_rewrite"),
            ("Two observations exist (`obs-abc:1`: ‘Valve A was closed.’ and `obs-def:1`).",
             {"obs-abc": "sample.txt", "obs-def": "sample.txt"}, "ambiguous_reference_rewrite"),
        ]
        for report, aliases, reason in examples:
            with self.subTest(report=report):
                blinded, meta = blind_report(report.encode(), documents, aliases)
                self.assertIsNone(blinded)
                self.assertEqual(meta["reason"], reason, meta)

    def test_generic_noun_preserves_the_sentence_and_citation(self):
        report = 'The investigation into the leak started (`sample.txt:1`: “Valve A was closed.”).'
        blinded, meta = blind_report(report.encode(), DOCUMENTS, {})
        self.assertEqual(blinded, report.replace("investigation", "inquiry").encode(), meta)
        self.assertEqual(grade(blinded)["accuracy"], 1)
        self.assertEqual(meta["remaining_markers"], [])

    def test_tool_schema_fields_fail_in_either_arm(self):
        for file in ("review.md", "NOTES.md"):
            for field in ("source_origins", "source_origins_for"):
                with self.subTest(file=file, field=field):
                    report = f"{file} lists `{field}` entries."
                    blinded, meta = blind_report(report.encode(), DOCUMENTS, {})
                    self.assertIsNone(blinded)
                    self.assertEqual(meta["reason"], "prohibited_marker_survives")
                    self.assertEqual([(item["kind"], item["text"]) for item in meta["remaining_markers"]],
                                     [("tool_schema_field", field)])

    def test_non_tool_appendix_preserved(self):
        notes = (PERFECT + "\n## Appendix\n\nThe temperature remained steady.\n").encode()
        self.assertEqual(blind_report(notes, DOCUMENTS, {})[0], notes)

    def test_checked_in_cli_export_shape(self):
        fixtures = Path(__file__).resolve().parents[1] / "fixtures/report-goldens/scenario-a"
        report = (fixtures / "case-t18.case-report.md").read_bytes()
        blinded, meta = blind_report(report, DOCUMENTS, {})
        self.assertEqual(meta["status"], "ok", meta["reason"])
        self.assertIn(b"Holding the database connection across the asynchronous wait", blinded)
        self.assertIn(b"`trace-slow.json` line 16", blinded)
        self.assertNotIn(b"Appendix: records and verification", blinded)


if __name__ == "__main__":
    unittest.main()
