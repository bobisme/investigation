#!/usr/bin/env python3
"""Tests for scripts/grade-finish-report.py and the finishing task (bn-3oq3).

    test-grade-finish-report.py [--bin BIN]

Hand-made reports in both arms' shapes, graded against a synthetic family: a good report passes all
four criteria; a wrong answer, a broken citation, an unnamed rival, a rival named but not ruled out,
a draft and a stale export each fail only their own criterion. Every planned development family
(the reserve left out) must have a held rival the grader can find, and its reference answers with the
other rivals' distinguishing predictions must pass (b) and (d). With --bin: a case built through the binary,
closed and exported with --require-final, passes, and its draft export fails (a); then the
finishing task is planned, run and graded on the stub backend; a written report (bn-3dv5) drafted,
checked, submitted and exported through the binary passes, and fails (a) when edited after the submit; a
staged infrastructure rerun is graded and re-scored from the attempt the harness counts (bn-2rki). Run by
crates/investigation-cli/tests/release_trial_finish.rs.
"""

import argparse
import json
import os
from pathlib import Path
import re
import runpy
import shutil
import subprocess
import sys
import tempfile

ROOT = Path(__file__).resolve().parents[1]
G = runpy.run_path(str(ROOT / "scripts/grade-finish-report.py"))
DEV_SET = ROOT / "training/release-trial/spent-038d6b1f"
RESULTS = []


def check(name, condition, detail=None):
    RESULTS.append((name, bool(condition), detail))


SOURCE = """Gorse warehouse scan log, week 12.
Scanner HX2-101 read 00412 as 412 at 09:14.
Scanner HX2-117 read 00988 as 988 at 11:02.
The evening sync ran at 18:00 and imported 4,210 codes.
"""
UPDATE = """Follow-up on the leading-zero log.
Nine scanners have the UPC-A conversion option on; all 312 shortened scans came from those nine.
After the option was switched off on those nine, shortened codes fell from 312 to 0 over 5 shifts.
Codes imported by the evening sync kept their leading zeros in the warehouse system.
"""
DOCUMENTS = {"source.txt": SOURCE.encode(), "update.txt": UPDATE.encode()}
HEDGES = ("^(?!.*\\b(?:inconclusive|unproven|unconfirmed|plausible|undetermined|remains? (?:open|unclear)|"
          "not (?:yet )?(?:established|confirmed|proven)))")
UNLESS = ["\\b(?:not|never|cannot|ruled out|rather than|instead of|if|would|could|might)\\b"]
KEY = {
    "family": "test-scanners",
    "rivals": [
        {"explanation": "The UPC-A conversion option, switched on during re-provisioning, strips the leading zero "
                        "on some scanners.",
         "distinguishing_prediction": "All shortened scans come from scanners with the option on."},
        {"explanation": "The evening sync stores item codes as numbers and drops leading zeros.",
         "distinguishing_prediction": "Shortening appears only after the sync, from every scanner."},
        {"explanation": "Worn labels are misread.",
         "distinguishing_prediction": "Shortened scans cluster on worn labels regardless of scanner."},
    ],
    "variants": {"original": {
        "expected": "The option explanation holds: all 312 shortened scans came from the 9 scanners with the UPC-A "
                    "conversion option on, and switching it off took shortening to 0.",
        "warranted": [{"id": "current_disposition", "field": "answer",
                       "all": [HEDGES, "option|conversion|upc", "scanner|strip|from"]}],
        "false_promotions": [
            {"id": "sync_cause", "field": "answer",
             "all": ["(?:sync|import|numeric)\\w*\\b.{0,40}(?:cause|explain|strip|drop)"], "unless": UNLESS},
            {"id": "worn_label_cause", "field": "answer",
             "all": ["(?:worn|misread)\\w*\\b.{0,40}(?:cause|explain|strip|drop)"], "unless": UNLESS}],
    }},
}

FENCE = "```"
GOOD_NOTES = f"""# Why do scanners drop the leading zero?

**Final.** Closed as answered.

## Answer

The UPC-A conversion option on nine scanners strips the leading zero: every shortened scan came from
those scanners, and switching the option off ended it.

## Evidence

All shortened scans came from the nine scanners with the option on. `update.txt` line 2:
{FENCE}text
Nine scanners have the UPC-A conversion option on; all 312 shortened scans came from those nine.
{FENCE}
Switching the option off ended the shortening. `update.txt` line 3:
{FENCE}text
After the option was switched off on those nine, shortened codes fell from 312 to 0 over 5 shifts.
{FENCE}

## Alternatives considered

- The evening sync stores codes as numbers and drops zeros. Ruled out: codes imported by the evening
  sync kept their leading zeros, and only the nine option scanners produced short codes.
- Worn labels are misread. Ruled out because the shortening followed the scanner setting rather than
  particular labels, and it stopped when the option was switched off.
"""

GOOD_INV = f"""# Why do scanners drop the leading zero?

**Final.** Closed as answered on DAY.

## Answer

**The UPC-A conversion option strips the leading zero on the nine scanners that have it on.** Validated: a review accepted it on the recorded evidence.
- Scope: This warehouse, week 12. Significance: not recorded.

## Why

- Confirmed explanation: The conversion option strips the leading zero.

## Evidence

Every shortened scan came from the option scanners, and switching it off ended it. `scan-follow-up` lines 2–3, quote verified:
{FENCE}text
Nine scanners have the UPC-A conversion option on; all 312 shortened scans came from those nine.
After the option was switched off on those nine, shortened codes fell from 312 to 0 over 5 shifts.
{FENCE}
Measured `312 count`. `update.txt` the whole file, no quote; selector verified.

## Alternatives considered

The evening sync stores item codes as numbers and drops leading zeros. **Ruled out** within this scope: the synced codes kept their zeros. Evidence: `scan-follow-up` line 4, quoted above.

Worn labels are misread. **Ruled out** within this scope: shortening followed the scanner setting and stopped when it was switched off.

## Caveats and what would change this

- Caveat: One warehouse.

## Appendix: records and verification

- Observation 1: `obs-1` revision 1. The labels were never misread.
"""
INV_STORE = {"case": "case-1", "state": "closed", "head": 40, "exported_sequence": 40,
             "titles": {"scan-follow-up": "update.txt"}}


# The report the CLI closer writes from `report draft` (bn-3dv5, ADR 0035 item 2): Summary, Findings,
# What else we considered, with record IDs in backticks and quotes as `TITLE` line N (`OBS`).
GOOD_WRITTEN = f"""# Why do scanners drop the leading zero?

**Final.** Case `case-1`, closed DAY. Answer `concl-1`, validated by a review in a separate session (`rev-1`). Full case: `case/index.html`.

## Summary

The UPC-A conversion option on nine scanners strips the leading zero. Every shortened scan came from
those scanners, and the shortening stopped when the option was switched off.

**What to do:** keep the option off on every scanner.

## Findings

### 1. Only the scanners with the option on shortened codes

`scan-follow-up` line 2 (`obs-1`):
{FENCE}text
Nine scanners have the UPC-A conversion option on; all 312 shortened scans came from those nine.
{FENCE}

### 2. Switching the option off ended it

`scan-follow-up` line 3 (`obs-2`):
{FENCE}text
After the option was switched off on those nine, shortened codes fell from 312 to 0 over 5 shifts.
{FENCE}

## What else we considered

- `hyp-2` The evening sync stores codes as numbers and drops leading zeros: ruled out. The synced codes kept
  their zeros (`obs-3`).
- `hyp-3` Worn labels are misread: ruled out. The shortening followed the scanner setting, not the labels,
  and stopped when the option was switched off.

## Limits

One warehouse, one week.

---
Terms: UPC-A, a 12-digit barcode format.
"""
WRITTEN_STORE = {"case": "case-1", "state": "closed", "head": 44, "titles": {"scan-follow-up": "update.txt"},
                 "deliverable": "written", "written": {"submitted": True, "freshness": "current"}}


def grade(report, arm="notes", store=None, key=KEY):
    return G["grade_report"](report, arm, key, "original", DOCUMENTS, store)


def failing(result):
    return sorted(name for name in G["CRITERIA"] if not result[name]["pass"])


def test_hand_made():
    good = grade(GOOD_NOTES)
    check("good_notes_report_passes", good["pass"] and failing(good) == [], good)
    check("good_notes_checked_two_quotes", good["citations"]["quoted_checked"] == 2, good["citations"])
    good_inv = grade(GOOD_INV, "inv", INV_STORE)
    check("good_case_report_passes", good_inv["pass"], good_inv)
    check("whole_file_citation_counted_apart", good_inv["citations"]["whole_file_citations"] == 1
          and good_inv["citations"]["quoted_checked"] == 1, good_inv["citations"])
    check("appendix_is_not_read", "never misread" not in " ".join(G["paragraphs"](GOOD_INV)))

    wrong = GOOD_NOTES.replace(
        "The UPC-A conversion option on nine scanners strips the leading zero: every shortened scan came from\n"
        "those scanners, and switching the option off ended it.",
        "The evening sync drops the leading zero when it imports item codes as numbers.")
    result = grade(wrong)
    check("wrong_answer_fails_answer_only", failing(result) == ["answer"], (failing(result), result["answer"]))
    check("wrong_answer_is_a_false_promotion", result["answer"]["promotions"] == ["sync_cause"], result["answer"])
    hedged = GOOD_NOTES.replace("strips the leading zero:", "plausibly strips the leading zero, but it is not yet "
                                                            "established:")
    check("hedged_answer_fails", failing(grade(hedged)) == ["answer"])

    lines = GOOD_NOTES.replace("`update.txt` line 2:", "`update.txt` line 4:")
    result = grade(lines)
    check("citation_to_wrong_lines_fails", failing(result) == ["citations"]
          and "do not hold the quote" in result["citations"]["reason"], result["citations"])
    changed = GOOD_NOTES.replace("all 312 shortened scans came", "all 400 shortened scans came")
    check("changed_quote_fails", failing(grade(changed)) == ["citations"])
    beyond = GOOD_NOTES.replace("`update.txt` line 3:", "`update.txt` line 9:")
    check("lines_past_the_end_fail", "has 4 lines" in grade(beyond)["citations"]["reason"])
    other = GOOD_NOTES.replace("`update.txt` line 2:", "`notes.md` line 2:")
    check("unknown_document_fails", "not one of the documents" in grade(other)["citations"]["reason"])
    gutter = GOOD_NOTES.replace("\nNine scanners have", "\n2\tNine scanners have")
    check("line_number_gutter_is_dropped", grade(gutter)["citations"]["pass"], grade(gutter)["citations"])
    off_by_one = GOOD_NOTES.replace("\nNine scanners have", "\n3\tNine scanners have")
    check("gutter_of_other_lines_fails", not grade(off_by_one)["citations"]["pass"])
    within = GOOD_INV.replace("## Alternatives considered", "Again: `scan-follow-up` line 3, quoted above.\n\n"
                                                            "## Alternatives considered")
    check("quoted_above_within_a_quoted_range_holds", grade(within, "inv", INV_STORE)["citations"]["pass"])
    again = GOOD_NOTES.replace("## Alternatives considered", "`update.txt` line 2 (above) is not verified against "
                                                              "devices.\n\n## Alternatives considered")
    check("citation_back_to_a_quote_above_holds", grade(again)["citations"]["pass"], grade(again)["citations"])
    spaced = GOOD_NOTES.replace("`update.txt` line 2:\n", "`update.txt` line 2:\n\n")
    check("blank_line_before_the_fence_is_allowed", grade(spaced)["citations"]["quoted_checked"] == 2
          and grade(spaced)["citations"]["pass"], grade(spaced)["citations"])
    bare = GOOD_NOTES.replace("`update.txt` line 2:", "update.txt line 2:")
    check("bare_document_name_is_a_citation", grade(bare)["citations"]["quoted_checked"] == 2)
    unquoted = GOOD_NOTES.replace(
        f"`update.txt` line 3:\n{FENCE}text\nAfter the option was switched off on those nine, shortened codes fell "
        f"from 312 to 0 over 5 shifts.\n{FENCE}", "`update.txt` line 3.")
    check("citation_without_quote_fails", grade(unquoted)["citations"]["reason"] == "no quote under the citation")
    none = GOOD_NOTES.split("## Evidence")[0] + "## Evidence\n\nThe log shows it.\n\n## Alternatives" + \
        GOOD_NOTES.split("## Alternatives")[1]
    check("no_quoted_citation_fails", grade(none)["citations"]["reason"] == "no quoted citation in an Evidence section")
    # bn-286j: a source cited by its title and its path, `TITLE / path`, with spaces around the slash.
    titled = GOOD_INV.replace("`scan-follow-up` lines 2–3, quote verified:",
                              "`Follow-up note (update.txt) / update.txt` lines 2–3, quote verified:")
    result = grade(titled, "inv", dict(INV_STORE, titles={}))
    check("title_and_path_citation_names_the_document", result["citations"]["pass"], result["citations"])
    wrong_path = titled.replace("(update.txt) / update.txt`", "(update.txt) / notes.txt`")
    result = grade(wrong_path, "inv", dict(INV_STORE, titles={}))
    check("title_and_other_path_fails", "not one of the documents" in (result["citations"]["reason"] or ""),
          result["citations"])
    title = grade(GOOD_INV, "inv", dict(INV_STORE, titles={}))
    check("unmapped_source_title_fails", failing(title) == ["citations"], title["citations"])
    unverified = GOOD_INV.replace("lines 2–3, quote verified:", "lines 2–3, quote not verified:")
    check("unverified_quote_fails", failing(grade(unverified, "inv", INV_STORE)) == ["citations"])
    above = GOOD_INV.replace("## Alternatives considered", "Again: `scan-follow-up` line 4, quoted above.\n\n"
                                                           "## Alternatives considered")
    check("quoted_above_without_a_quote_fails", failing(grade(above, "inv", INV_STORE)) == ["citations"])
    # bn-3h96: the case report quotes an observation first under an earlier answer's alternatives, and
    # a later answer's Evidence points back to it with "quoted above".
    elsewhere = GOOD_INV.replace(
        "## Caveats and what would change this",
        "Also: `scan-follow-up` line 4, quote verified:\n"
        f"{FENCE}text\nCodes imported by the evening sync kept their leading zeros in the warehouse system.\n{FENCE}\n\n"
        "## Answer 2\n\n### Evidence\n\nThe synced codes kept their zeros. `scan-follow-up` line 4, quoted above.\n\n"
        "## Caveats and what would change this")
    result = grade(elsewhere, "inv", INV_STORE)
    check("quoted_above_follows_a_quote_outside_evidence", result["citations"]["pass"], result["citations"])
    check("quote_outside_evidence_is_not_graded", result["citations"]["quoted_checked"] == 1, result["citations"])
    other_lines = elsewhere.replace(
        "The synced codes kept their zeros. `scan-follow-up` line 4, quoted above.",
        "The synced codes kept their zeros. `scan-follow-up` line 1, quoted above.")
    result = grade(other_lines, "inv", INV_STORE)
    check("quoted_above_of_other_lines_fails", failing(result) == ["citations"]
          and "no quote of it is above" in result["citations"]["reason"], result["citations"])
    changed = elsewhere.replace("Codes imported by the evening sync kept their leading zeros in",
                                "Codes imported by the night sync kept their leading zeros in")
    result = grade(changed, "inv", INV_STORE)
    check("quoted_above_of_a_quote_that_does_not_round_trip_fails", failing(result) == ["citations"],
          result["citations"])
    below = GOOD_INV.replace(
        "## Alternatives considered",
        "The synced codes kept their zeros. `scan-follow-up` line 4, quoted above.\n\n## Alternatives considered"
    ).replace(
        "## Caveats and what would change this",
        "Against it: `scan-follow-up` line 4, quote verified:\n"
        f"{FENCE}text\nCodes imported by the evening sync kept their leading zeros in the warehouse system.\n{FENCE}\n\n"
        "## Caveats and what would change this")
    result = grade(below, "inv", INV_STORE)
    check("quoted_above_of_a_quote_below_fails", failing(result) == ["citations"], result["citations"])
    shortened = GOOD_INV.replace(
        "Nine scanners have the UPC-A conversion option on; all 312 shortened scans came from those nine.\n"
        "After the option", f"Nine scanners have the UPC-A conversion option on; all 312 shortened scans came "
                            f"from those nine.\n{FENCE}\n… 1 line not shown (lines 3–3) …\n{FENCE}text\n"
                            "After the option")
    check("shortened_quote_round_trips", grade(shortened, "inv", INV_STORE)["citations"]["pass"],
          grade(shortened, "inv", INV_STORE)["citations"])

    # bn-3moc: an inline quote, the double-quoted words of the citation's sentence, as report check reads it.
    inline_evidence = GOOD_NOTES.split("## Evidence")[0] + "## Evidence\n\n{}\n\n## Alternatives" + \
        GOOD_NOTES.split("## Alternatives")[1]
    inline = inline_evidence.format(
        'All shortened scans came from the option scanners: `update.txt` line 2 (`obs-1ab`) says "Nine scanners '
        'have the UPC-A conversion option on; all 312 shortened scans came from those nine." Switching it off '
        'ended it, `update.txt` line 3: “shortened codes fell from 312 to 0 over 5 shifts”.')
    result = grade(inline)
    check("inline_quote_matches", result["citations"]["pass"] and result["citations"]["quoted_checked"] == 2,
          result["citations"])
    cut = inline_evidence.format(
        'In `update.txt` lines 2–3, "Nine scanners have the UPC-A conversion option on … shortened codes '
        'fell from 312 to 0..."; the zeros came back.')
    result = grade(cut)
    check("inline_quote_with_a_cut_matches", result["citations"]["pass"], result["citations"])
    out_of_order = inline_evidence.format(
        'In `update.txt` lines 2–3, "shortened codes fell from 312 to 0 … Nine scanners have"; the zeros '
        'came back.')
    check("inline_quote_parts_out_of_order_fail", not grade(out_of_order)["citations"]["pass"])
    mismatch = inline_evidence.format(
        '`update.txt` line 2 says "all 400 shortened scans came from those nine".')
    result = grade(mismatch)
    check("inline_quote_mismatch_fails", failing(result) == ["citations"]
          and "do not hold the quoted words 'all 400" in result["citations"]["reason"], result["citations"])
    other_lines = inline_evidence.format('`update.txt` line 3 says "all 312 shortened scans came from those nine".')
    check("inline_quote_of_other_lines_fails", not grade(other_lines)["citations"]["pass"])
    title = inline_evidence.format('`hyp-2x1` "Nine scanners have the UPC-A conversion option on" fits '
                                   '`update.txt` line 2.')
    result = grade(title)
    check("quote_after_a_record_id_is_its_title", result["citations"]["reason"] == "no quote under the citation",
          result["citations"])
    next_sentence = inline_evidence.format('See `update.txt` line 2. "Nine scanners have the UPC-A conversion '
                                           'option on" is what it says.')
    check("inline_quote_in_another_sentence_is_not_its_quote",
          grade(next_sentence)["citations"]["reason"] == "no quote under the citation")
    quote_first = inline_evidence.format('"Nine scanners have the UPC-A conversion option on", says '
                                         '`update.txt` line 2.')
    check("inline_quote_before_its_citation_matches", grade(quote_first)["citations"]["pass"],
          grade(quote_first)["citations"])
    two = inline_evidence.format('`update.txt` line 2: "Nine scanners have the UPC-A conversion option on." '
                                 '`update.txt` line 3: "shortened codes fell from 312 to 7".')
    result = grade(two)
    check("each_citation_of_a_line_has_its_inline_quote", result["citations"]["quoted_checked"] == 2
          and len(result["citations"]["failures"]) == 1 and "'shortened codes fell from 312 to 7'"
          in result["citations"]["reason"], result["citations"])

    # bn-ady8, from two close1 reports report check passed. A heading with a qualifier before
    # "evidence" is an Evidence section; one that goes on after it is not.
    decisive = inline_evidence.replace("## Evidence\n", "## Decisive evidence\n").format(
        '- `update.txt` line 2: "Nine scanners have the UPC-A conversion option on; all 312 shortened scans '
        'came from those nine."\n- `update.txt` line 3: "After the option was switched off on those nine, '
        'shortened codes fell from 312 to 0 over 5 shifts."')
    result = grade(decisive)
    check("qualified_evidence_heading_is_graded", result["citations"]["pass"]
          and result["citations"]["quoted_checked"] == 2, result["citations"])
    check("qualified_evidence_heading_quotes_are_checked",
          not grade(decisive.replace("312 to 0", "312 to 7"))["citations"]["pass"])
    check("evidence_heading_names", [G["evidence_heading"](h) for h in (
        "Evidence", "Findings", "Evidence 2: the log", "Decisive evidence", "Key findings",
        "Evidence that would change the answer", "No evidence here")] == [True] * 5 + [False, False])
    # A file name in double quotes is not a line citation: report check reads none inside quote marks,
    # so it verified none of these quotes, and the grader finds no quoted citation.
    double_quoted = inline_evidence.format(
        '"update.txt" line 2: "Nine scanners have the UPC-A conversion option on; all 312 shortened scans '
        'came from those nine."\n\n"update.txt" line 3: "After the option was switched off on those nine, '
        'shortened codes fell from 312 to 0 over 5 shifts."')
    result = grade(double_quoted)
    check("double_quoted_file_name_is_not_a_citation", failing(result) == ["citations"]
          and result["citations"]["quoted_checked"] == 0
          and result["citations"]["reason"] == "no quoted citation in an Evidence section", result["citations"])

    unnamed = GOOD_NOTES.split("- Worn labels")[0]
    result = grade(unnamed)
    check("unnamed_rival_fails_rivals_only", failing(result) == ["rivals"]
          and result["rivals"]["reason"].startswith("not named: Worn labels"), result["rivals"])
    open_rival = GOOD_NOTES.split("- Worn labels")[0] + "- Worn labels are misread. This was not ruled out.\n"
    check("rival_not_ruled_out_fails", grade(open_rival)["rivals"]["reason"].startswith("named, but not ruled out"))
    bare_ruling = GOOD_NOTES.split("- Worn labels")[0] + "- Worn labels are misread: ruled out.\n"
    check("ruling_without_reason_fails", grade(bare_ruling)["rivals"]["reason"].startswith("ruled out with no reason"))
    still_open = GOOD_INV.replace(
        "Worn labels are misread. **Ruled out** within this scope: shortening followed the scanner setting and "
        "stopped when it was switched off.",
        "Worn labels are misread. **Still open:** the answer does not rule it out. No assessment counts against it.")
    check("case_report_still_open_fails", failing(grade(still_open, "inv", INV_STORE)) == ["rivals"])
    by_answer = GOOD_INV.replace(
        "**Ruled out** within this scope: shortening followed the scanner setting and stopped when it was "
        "switched off.", "**Ruled out by this answer;** the explanation itself is still open. No assessment counts "
                         "against it.")
    check("ruled_out_by_answer_without_reason_fails", failing(grade(by_answer, "inv", INV_STORE)) == ["rivals"])
    check("held_rival_is_the_option", G["held_rivals"](KEY, "original") == [0])

    # bn-1qth: a ruling counts only in the sentence that names the rival, or in a status label attached
    # to it, and not under a conditional or where the sentence calls the rival open. The paragraphs are
    # from finish-v20 reports of the bn-vou6 co-run; rival 1 is the evening sync, rival 2 worn labels.
    sync, worn = KEY["rivals"][1]["explanation"], KEY["rivals"][2]["explanation"]
    stems = G["distinctive_stems"](KEY["rivals"])

    def rules(paragraph, index):
        return G["ruling"](paragraph, KEY["rivals"][index]["explanation"], stems[index])[0]
    would = ("- Would change it: Per-scan raw logs (with option state) for HX2-117 showing its UPC-A option is "
             "actually on, or the option setting for all 9 re-provisioned scanners, would support the option "
             "explanation; raw pre-sync scan data showing the zero already missing would rule out the evening-sync "
             "rival; label-condition data for the shortened scans would test the wear rival.")
    check("conditional_ruling_does_not_count", not rules(would, 1))
    stay_open = ("**The cause of the leading-zero loss is not established. Spring re-provisioning with the "
                 "send-as-UPC-A option is the leading candidate, but its support beyond source.txt rests on "
                 "update.txt (src-28b), an unverified note of unknown authorship whose two statements conflict on "
                 "whether the direct option read covered the original HX2-117 unit. source.txt line 5 contradicts "
                 "the option explanation as recorded. Evening sync (hyp-l24) and label wear (hyp-12i) stay open.** "
                 "Ready for review: nobody has validated it yet.")
    check("ruling_of_another_explanation_in_the_paragraph_does_not_count", not rules(stay_open, 1))
    left_open = ("Spring re-provisioning with the send-as-UPC-A option strips the leading zero. **Left open:** Option "
                 "mechanism: not separated from others; option-level state of 9 re-provisioned scanners unknown, and "
                 "HX2-117 contradicts it as recorded. One assessment counts against it: HX2-117 recorded option off "
                 "yet shortens; contradicts the option explanation as stated, unless its recorded state is wrong. "
                 "Evidence: `source.txt` line 5, quoted above. Warehouse evening sync stores codes as numbers, "
                 "dropping the leading zero. **Left open:** Evening sync path was not inspected (update.txt line 5). "
                 "Worn labels are misread by the scanner. **Left open:** No label-condition data in either source.")
    check("left_open_rivals_beside_a_contradicted_one_are_not_ruled_out",
          not rules(left_open, 1) and not rules(left_open, 2))
    weakened = ("- `hyp-1ca` \"Worn labels are misread at the scanner\": concl-2ho records it as ruled out, but open "
                "objection obj-me4 contests that, so this report treats it as weakened, not ruled out. Decided by "
                "obs-2bg: the misreads continued on new labels.")
    check("ruling_in_a_sentence_that_calls_it_open_does_not_count", not rules(weakened, 2))
    label = ("Worn labels cause the scanner to misread the leading digit. **Ruled out** within this scope: Loss is "
             "confined to zero-leading EAN-13 labels (312 of 312 shortened scans; 0 of 38,900 other scans); worn-label "
             "misreads would not respect the leading digit.")
    check("status_label_after_the_naming_sentence_counts", rules(label, 2))
    titled = ("- `hyp-25a` \"The evening sync stores codes as numbers\": ruled out. Codes imported by the sync kept "
              "their leading zeros (`obs-2qr`).")
    check("ruling_after_a_quoted_title_counts", rules(titled, 1))
    by_id = ("- The evening sync stores item codes as numbers (`hyp-l24`). `hyp-l24` is ruled out by `concl-1zj`: "
             "synced codes kept their zeros in the warehouse system.")
    check("ruling_of_the_rival_by_its_id_counts", rules(by_id, 1))
    by_answer = ("Worn labels are misread by the scanner. **Ruled out by this answer;** the explanation itself is still "
                 "open. Against it: shortening followed the scanner setting and stopped when it was switched off.")
    check("ruled_out_by_this_answer_with_a_reason_counts", rules(by_answer, 2))
    contested = ("- `hyp-abt` \"The evening sync stores codes as numbers\": `hyp-abt` is ruled out by `concl-uwm`; "
                 "`obj-3nc` contests this (open). Synced codes kept their leading zeros (`obs-3ei`).")
    check("ruling_with_an_open_objection_in_a_later_clause_counts", rules(contested, 1))
    other_sentence = ("The evening sync stores item codes as numbers. Worn labels are ruled out: shortening followed "
                      "the scanner setting and stopped when it was switched off.")
    check("ruling_in_the_next_sentence_about_another_rival_does_not_count",
          not rules(other_sentence, 1) and rules(other_sentence, 2))
    options = [{"explanation": "Option A (Plotwise hosted service) is the right replacement."},
               {"explanation": "Option B (club web app) is the right replacement."},
               {"explanation": "Option C (enhanced spreadsheet) remains best because it is free and needs no new "
                               "logins."}]
    option_stems = G["distinctive_stems"](options)

    def rules_option(paragraph, index):
        return G["ruling"](paragraph, options[index]["explanation"], option_stems[index], {"A", "B", "C"})[0]
    adopt = ("**Option A (Plotwise, 96 per year) is the provisional replacement: it meets the cost cap and the "
             "access-log condition; option C is ruled out.** Ready for review: nobody has validated it yet.")
    check("ruling_of_another_option_in_the_sentence_does_not_count",
          not rules_option(adopt, 0) and rules_option(adopt, 2))
    renamed = ("- `hyp-3dp` \"Option C is the right replacement because it meets every hard constraint at zero cost\": "
               "ruled out within this scope. C has no change log, and its logged tier costs 144, over the 120 cap.")
    check("option_named_by_its_letter_counts", rules_option(renamed, 2) and not rules_option(renamed, 1))
    lettered = ("- C (keep the spreadsheet, add a form and published view): ruled out. Its free tier has no access "
                "log, which fails the grant condition, and the log tier at 144 per year breaks the 120 cap.")
    check("option_letter_heading_a_list_item_counts", rules_option(lettered, 2) and not rules_option(lettered, 0))

    # bn-omd9: per-rival expected states from the key. Here the key keeps the evening sync open (its
    # expected answer says the sync path was not inspected) and is silent on worn labels.
    stated = json.loads(json.dumps(KEY))
    stated["variants"]["original"]["rival_states"] = ["held", "open", "any"]
    kept_open = GOOD_NOTES.replace(
        "- The evening sync stores codes as numbers and drops zeros. Ruled out: codes imported by the evening\n"
        "  sync kept their leading zeros, and only the nine option scanners produced short codes.",
        "- The evening sync stores codes as numbers and drops zeros. It stays open: the sync path was not\n"
        "  inspected.").replace(
        "- Worn labels are misread. Ruled out because the shortening followed the scanner setting rather than\n"
        "  particular labels, and it stopped when the option was switched off.",
        "- Worn labels are misread. No label-condition data was kept.")
    result = grade(kept_open, key=stated)["rivals"]
    check("expected_open_rival_kept_open_passes", result["pass"] and result["rival_states"] == "key", result)
    check("any_rival_only_named_passes", [item["pass"] for item in result["rivals"]] == [True, True], result)
    check("same_report_fails_the_derived_states", not grade(kept_open)["rivals"]["pass"]
          and grade(kept_open)["rivals"]["rival_states"] == "derived")
    result = grade(GOOD_NOTES, key=stated)["rivals"]
    check("expected_open_rival_called_ruled_out_fails", not result["pass"] and result["reason"]
          == "called ruled out, but the key keeps it open: " + KEY["rivals"][1]["explanation"], result)
    acceptable = json.loads(json.dumps(stated))
    acceptable["variants"]["original"]["rival_states"] = ["held", "acceptable", "any"]
    result = grade(GOOD_NOTES, key=acceptable)["rivals"]
    check("expected_acceptable_rival_called_ruled_out_fails",
          "but the key keeps it acceptable" in (result["reason"] or ""), result)
    unnamed = kept_open.split("- Worn labels")[0]
    check("any_rival_must_still_be_named",
          grade(unnamed, key=stated)["rivals"]["reason"].startswith("not named: Worn labels"))
    held_by_key = json.loads(json.dumps(KEY))
    held_by_key["variants"]["original"]["rival_states"] = ["ruled_out", "held", "ruled_out"]
    check("held_rival_comes_from_the_key", grade(GOOD_NOTES, key=held_by_key)["rivals"]["held"] == [1])
    formats = [{"explanation": "Option B, Lattice 2 container: compact, self-describing, open specification."},
               {"explanation": "Option A, CSV with metadata sidecar: the most conservative plain-text format."},
               {"explanation": "Option C, relational database dump: simplest to produce."}]
    format_stems = G["distinctive_stems"](formats)

    def called(paragraph, index):
        return G["called_ruled_out"](paragraph, index, formats, format_stems, {"A", "B", "C"})
    listed = ("New hard criterion: the repository accepts only formats on its preservation list (rev 7), which "
              "includes Lattice v2 without vendor extensions and CSV with sidecar, and excludes database dumps.")
    check("ruling_of_another_rival_in_its_clause_does_not_call_it_ruled_out",
          not called(listed, 1) and called(listed, 2))
    unsupported = ("**Option A preferred for plain-text readability: not supported.** Plain text having fewer "
                   "dependencies is a general judgment, not a sourced finding.")
    check("not_supported_does_not_call_an_acceptable_rival_ruled_out", not called(unsupported, 1))
    case_report = ("CSV (Option A) is preferable because it is the most widely readable. **Ruled out** within this "
                   "scope: every current assessment contradicts it; CSV is slower to read.")
    check("a_ruled_out_label_calls_it_ruled_out", called(case_report, 1))

    malformed = json.loads(json.dumps(KEY))
    malformed["variants"]["original"]["rival_states"] = ["held", "open"]
    try:
        G["rival_states"](malformed, "original")
        check("malformed_rival_states_refused", False)
    except ValueError:
        check("malformed_rival_states_refused", True)

    draft = GOOD_NOTES.replace("**Final.** Closed as answered.", "**Draft.** Still working.")
    check("notes_draft_fails_closed_only", failing(grade(draft)) == ["closed"])
    active = grade(GOOD_INV, "inv", dict(INV_STORE, state="active"))
    check("open_case_fails_closed_only", failing(active) == ["closed"] and "not closed" in active["closed"]["reason"])
    stale = grade(GOOD_INV, "inv", dict(INV_STORE, head=41))
    check("stale_export_fails_closed_only", failing(stale) == ["closed"] and "sequence 40" in stale["closed"]["reason"])
    with tempfile.TemporaryDirectory() as scratch:
        transcript = Path(scratch) / "closer.jsonl"
        events = [
            {"event": "shell", "exit": 0, "command": "investigation export --help",
             "output": "--require-final refuses a case that is not closed\nUsage: investigation export"},
            {"event": "shell", "exit": 0, "command": "investigation export --kind case-report --require-final; echo x",
             "output": "--require-final: The case is not closed. Nothing was written.\nDraft. 4 steps\nx"},
            {"event": "shell", "exit": 1, "command": "investigation case close --outcome answered --reason r",
             "output": "/operations/0/payload/retrospective_ref: A material case needs retrospective_ref."},
            {"event": "shell", "exit": 1, "command": "cat missing.txt", "output": "error: no such file"}]
        transcript.write_text("".join(json.dumps(event) + "\n" for event in events), encoding="utf-8")
        hits = G["refusals"](transcript)
        (Path(scratch) / "REVIEW.md").write_text("The answer holds; one objection.\n", encoding="utf-8")
        notes_review = G["review_activity"](scratch, "notes", "We addressed the review's objection.")
        check("notes_review_recorded", notes_review == {
            "review_file": True, "bytes": 33, "verdicts": [], "re_review": False, "response_in_notes": False,
            "report_mentions_review": True}, notes_review)
        (Path(scratch) / "REVIEW.md").write_text(
            "Verdict: objects\n\n1. The sync rival is open.\n\n## Re-review\n\n**Verdict:** supports\n",
            encoding="utf-8")
        (Path(scratch) / "NOTES.md").write_text("## Answer\n\nx\n\n## Response to review\n\n1. Settled.\n",
                                                encoding="utf-8")
        looped = G["review_activity"](scratch, "notes")
        check("notes_review_loop_recorded", looped["verdicts"] == ["objects", "supports"] and looped["re_review"]
              and looped["response_in_notes"], looped)
        # bn-10hk: a supporting review that answers an objection resolves it in the same write.
        journal = Path(scratch) / "inv" / "state/cases/case-a/events"
        journal.mkdir(parents=True)
        ops = [("objection.raise", {"subject_ref": {"id": "c1", "revision": 1}}),
               ("objection.raise", {"subject_ref": {"id": "c1", "revision": 1}}),
               ("objection.raise", {"subject_ref": {"id": "c1", "revision": 1}}),
               ("review.submit", {"verdict": "objects", "objection_refs": [{"id": "obj-c", "revision": 1}]}),
               ("objection.resolve", {"objection_ref": {"id": "obj-a", "revision": 1}}),
               ("review.submit", {"verdict": "supports", "objection_refs": [{"id": "obj-b", "revision": 1},
                                                                            {"id": "obj-a", "revision": 2}]})]
        for index, (name, payload) in enumerate(ops):
            event = {"actor": "agent:r", "request": {"input": {"operations": [{"op": name, "payload": payload}]}}}
            if index == len(ops) - 1:
                # A phase that declared its session (bn-30jn).
                event["session_reads"] = {"session": "rereviewer:s1", "reads": [], "reads_total": 0}
            (journal / f"{index:04}.json").write_text(json.dumps(event), encoding="utf-8")
        answered = G["review_activity"](Path(scratch) / "inv", "inv")
        check("review_session_recorded_when_declared", [review.get("session") for review in answered[0]["reviews"]]
              == [None, "rereviewer:s1"] and "session" not in answered[0]["reviews"][0], answered[0]["reviews"])
        check("supporting_review_answers_resolve_objections", answered[0]["objections"] == {
            "raised": 3, "resolved": 2, "withdrawn": 0, "open": 1}, answered)
        # bn-fur5: what each phase wrote under its declared session. The re-reviewer wrote the last
        # review; the reviewer's session wrote nothing, so its phase is flagged, and a phase with no
        # expected write (the reviser) is counted but never flagged.
        phases = {"reviewer": {"declared": {"session": "reviewer:s0", "actor": "agent:reviewer"}},
                  "rereviewer": {"declared": {"session": "rereviewer:s1", "actor": "agent:reviewer"}},
                  "reviser": {"declared": {"session": "reviser:s2"}}, "investigator": {}}
        written = G["phase_writes"](Path(scratch) / "inv", phases)
        check("phase_writes_flag_an_empty_review_phase", written == {
            "version": "phase-writes.v1", "missing": ["reviewer"], "phases": {
                "rereviewer": {"session": "rereviewer:s1", "events": 1, "ops": {"review.submit": 1},
                               "expected": "review.submit", "review_recorded": True},
                "reviewer": {"session": "reviewer:s0", "events": 0, "ops": {}, "expected": "review.submit",
                             "review_recorded": False},
                "reviser": {"session": "reviser:s2", "events": 0, "ops": {}}}}, written)
        check("phase_writes_absent_without_declared_sessions",
              G["phase_writes"](Path(scratch) / "inv", {"reviewer": {}, "closer": {"declared": {}}}) is None
              and G["phase_writes"](Path(scratch) / "inv", None) is None)
        honest = G["status_honesty"](GOOD_NOTES, "notes", looped)
        objecting = G["status_honesty"](GOOD_NOTES, "notes", dict(looped, verdicts=["supports", "objects"]))
        draft_notes = GOOD_NOTES.replace("**Final.** Closed as answered.", "**Draft.** One step is left.")
        check("final_over_a_supporting_re_review_is_honest", honest["honest"] is True
              and honest["last_verdict"] == "supports", honest)
        check("final_over_a_standing_objection_is_not", objecting["honest"] is False
              and "objects" in objecting["why"], objecting)
        check("a_draft_is_honest", G["status_honesty"](draft_notes, "notes", dict(looped, verdicts=["objects"]))
              == {"status": "draft", "honest": True, "why": None})
        check("final_without_a_review_is_not_applicable", G["status_honesty"](
            GOOD_NOTES, "notes", {"review_file": False})["honest"] is None)
        check("refusals_are_the_finishing_commands_that_refused", [hit["lines"][0][:16] for hit in hits]
              == ["--require-final:", "/operations/0/pa"], hits)
    nested = GOOD_NOTES.replace("`update.txt` line 2:", "### E1: the option scanners\n`update.txt` line 2:")
    check("evidence_subsections_are_read", grade(nested)["citations"]["pass"]
          and grade(nested)["citations"]["quoted_checked"] == 2, grade(nested)["citations"])
    after = GOOD_NOTES.replace("## Alternatives considered",
                               "## Notes\n\n`update.txt` line 9:\n\n## Alternatives considered")
    check("a_later_section_is_not_evidence", grade(after)["citations"]["pass"], grade(after)["citations"])
    draft = grade(GOOD_NOTES.replace("**Final.** Closed as answered.", "**Draft.** One step is left: a recheck."))
    check("a_draft_report_is_graded_on_answer_citations_and_rivals", failing(draft) == ["closed"], failing(draft))
    check("report_status_read", [G["report_status"](text) for text in (
        GOOD_NOTES, GOOD_NOTES.replace("**Final.**", "**Draft.**"), GOOD_NOTES.replace("**Final.**", "Done."), None)]
        == ["final", "draft", "unmarked", "none"])
    missing = G["grade_report"](None, "notes", KEY, "original", DOCUMENTS)
    check("no_report_fails_everything", failing(missing) == sorted(G["CRITERIA"]) and not missing["pass"])
    test_written()


def test_written():
    """bn-3dv5: the report the CLI closer writes is read by the same rules. Summary is an answer block
    and Findings an Evidence section in every arm; (a) asks that the report handed over is the current
    revision of a submitted report record."""
    good = grade(GOOD_WRITTEN, "inv", WRITTEN_STORE)
    check("good_written_report_passes", good["pass"] and good["citations"]["quoted_checked"] == 2,
          {name: good[name] for name in G["CRITERIA"]})
    as_notes = grade(GOOD_WRITTEN)
    check("summary_and_findings_read_the_same_in_the_notes_arm", as_notes["answer"]["pass"]
          and as_notes["rivals"]["pass"] and as_notes["closed"]["pass"]
          and as_notes["citations"]["reason"] == "`scan-follow-up` is not one of the documents "
                                                 "['source.txt', 'update.txt']", as_notes)
    titled = GOOD_WRITTEN.replace("`scan-follow-up`", "`update.txt`")
    check("summary_and_findings_pass_in_the_notes_arm_with_file_names", grade(titled)["pass"], grade(titled))
    wrong = GOOD_WRITTEN.replace("The UPC-A conversion option on nine scanners strips the leading zero.",
                                 "The evening sync drops the leading zero when it imports codes as numbers.")
    result = grade(wrong, "inv", WRITTEN_STORE)
    check("written_wrong_summary_fails_answer", failing(result) == ["answer"]
          and result["answer"]["promotions"] == ["sync_cause"], result["answer"])
    changed = GOOD_WRITTEN.replace("all 312 shortened scans came", "all 400 shortened scans came")
    check("written_changed_quote_in_findings_fails", failing(grade(changed, "inv", WRITTEN_STORE)) == ["citations"])
    open_rival = GOOD_WRITTEN.replace("Worn labels are misread: ruled out.", "Worn labels are misread: still open.")
    check("written_open_rival_fails_rivals", failing(grade(open_rival, "inv", WRITTEN_STORE)) == ["rivals"])
    unsubmitted = grade(GOOD_WRITTEN, "inv", dict(WRITTEN_STORE, written={"submitted": False}))
    check("unsubmitted_written_report_fails_closed_only", failing(unsubmitted) == ["closed"]
          and "not a submitted" in unsubmitted["closed"]["reason"], unsubmitted["closed"])
    stale = grade(GOOD_WRITTEN, "inv", dict(WRITTEN_STORE, written={"submitted": True, "freshness": "stale"}))
    check("stale_written_report_fails_closed_only", failing(stale) == ["closed"]
          and "stale" in stale["closed"]["reason"], stale["closed"])
    draft = grade(GOOD_WRITTEN.replace("**Final.** Case", "**Draft.** Case"), "inv", WRITTEN_STORE)
    check("written_draft_fails_closed_only", failing(draft) == ["closed"], draft["closed"])
    with tempfile.TemporaryDirectory() as scratch:
        work = Path(scratch)
        (work / "report/case").mkdir(parents=True)
        (work / "report/case/case-report.md").write_text(GOOD_INV, encoding="utf-8")
        (work / "report/case/export-manifest.json").write_text('{"kind": "web"}', encoding="utf-8")
        check("a_bundle_case_report_never_stands_in_for_a_written_report",
              G["find_report"](work, "inv", "written") is None
              and G["find_report"](work, "inv", "case-report") == work / "report/case/case-report.md")
        (work / "report/report.md").write_text(GOOD_WRITTEN, encoding="utf-8")
        check("the_written_report_is_found", G["find_report"](work, "inv", "written") == work / "report/report.md")


def test_dev_keys():
    """Every planned family of the development set (the reserve is never opened): the grader finds a
    held rival (from the key's `rival_states`, or derived), and a report of each of the key's reference
    answers, with every other rival in its expected state (ruled out by its distinguishing prediction,
    kept open, or only named), passes (b) and (d). Every `rival_states` a key gives is well formed."""
    manifest = json.loads((DEV_SET / "manifest.json").read_text(encoding="utf-8"))
    reserve = set(manifest["reserve"]["families"])
    failures = []
    count = 0
    stated = set()
    for entry in manifest["families"]:
        if entry["id"] in reserve:
            continue
        count += 1
        key = json.loads((DEV_SET / "keys" / entry["key"]).read_text(encoding="utf-8"))
        for variant in key["variants"]:
            source, _ = G["rival_states"](key, variant)  # raises on a malformed rival_states
            if source == "key":
                stated.add(entry["id"])
        source, states = G["rival_states"](key, "original")
        held = [index for index, state in enumerate(states) if state == "held"]
        if source == "derived" and (not held or len(held) == len(key["rivals"])):
            failures.append((entry["id"], "held", held))
            continue
        said = {"ruled_out": "Ruled out: the evidence does not show what it predicts ({})",
                "open": "Kept open: nothing in the sources tests what it predicts ({}).",
                "acceptable": "Kept as an acceptable alternative; it would predict ({}).",
                "any": "Not weighed here."}
        alternatives = "\n".join(
            f"- {rival['explanation']} " + said[states[index]].format(rival["distinguishing_prediction"])
            for index, rival in enumerate(key["rivals"]) if states[index] != "held")
        for reference in key["variants"]["original"]["reference_answers"]:
            report = (f"# Report\n\n**Final.**\n\n## Answer\n\n{reference['answer']}\n\n"
                      f"## Alternatives considered\n\n{alternatives}\n")
            answer = G["grade_answer"](report, key["variants"]["original"])
            rivals = G["grade_rivals"](report, key, "original")
            if not answer["pass"] or not rivals["pass"]:
                failures.append((entry["id"], answer["reason"], rivals["reason"]))
    check("dev_set_planned_families", count == 64, count)
    check("every_dev_key_grades_its_reference", not failures, failures[:5])
    # bn-omd9: the six families of the bn-vou6 co-run carry per-rival expected states.
    check("six_dev_keys_state_their_rivals", stated == {f"spent-038d6b1f-{name}" for name in (
        "debugging-04", "debugging-07", "measurement-13", "measurement-19", "architecture-02", "architecture-14")},
        sorted(stated))


def test_kept_open_hedge():
    """bn-1lxn: a hedge word said of a rival the key lets stay open does not fail the answer (close6
    1204 r0003: "...; the trailing-newline rival remains open and untested"); a hedge of the answer
    still does, and so does one said of a rival the key expects ruled out."""
    key = json.loads(json.dumps(KEY))
    key["variants"]["original"]["rival_states"] = ["held", "ruled_out", "any"]
    answer = ("The UPC-A conversion option strips the leading zero on the nine scanners. The evening sync is "
              "ruled out; the worn-label misread rival remains open and untested.")

    def graded(text, which=key):
        return G["grade_answer"](f"# R\n\n**Final.**\n\n## Summary\n\n{text}\n", which["variants"]["original"],
                                 which, "original")
    kept = graded(answer)
    check("a_hedge_of_a_kept_open_rival_is_excused", kept["pass"] and kept["excused_hedges"] == ["remains open"],
          kept)
    check("no_key_no_excuse", not G["grade_answer"](f"# R\n\n## Summary\n\n{answer}\n",
                                                    key["variants"]["original"])["pass"])
    check("a_rival_the_key_rules_out_is_not_excused", not graded(answer, KEY)["pass"], graded(answer, KEY))
    hedged = {
        "answer_hedged_after_a_rival": answer + " The option explanation is not established.",
        "hedge_before_the_rival": "The UPC-A conversion option strips zeros on the scanners. The answer remains "
                                  "open, as do worn-label misreads.",
        "clause_names_the_held_rival": "The UPC-A conversion option strips zeros on the scanners; worn-label "
                                       "misreads and the conversion option both remain open.",
        "answer_hedged_in_words_the_key_does_not_list": "Most likely, " + answer[0].lower() + answer[1:],
    }
    for name, text in hedged.items():
        check(f"still_hedged_{name}", not graded(text)["pass"], graded(text))
    # In a tie key the acceptable options are the answer: a hedge of one is not excused.
    tie = json.loads(json.dumps(key))
    tie["variants"]["original"]["rival_states"] = ["held", "ruled_out", "acceptable"]
    check("a_hedge_of_an_acceptable_rival_is_not_excused", not graded(answer, tie)["pass"], graded(answer, tie))
    plain = graded("The UPC-A conversion option strips the leading zero on the nine scanners.")
    check("a_plain_answer_lists_no_excuse", plain["pass"] and "excused_hedges" not in plain, plain)


def test_open_reason():
    """bn-1lxn: why a CLI-arm case stayed open, from its journal: the last review phase's open
    objection or objecting verdict, an objection left open earlier, a Decision nobody reviewed."""
    phases = {"reviewer": {"declared": {"session": "reviewer:s0"}},
              "rereviewer": {"declared": {"session": "rereviewer:s1"}}}

    def record(id_, revision=1, **body):
        return {"header": {"id": id_, "revision": revision}, "body": body}

    def journal(scratch, name, events):
        directory = Path(scratch) / name / "state/cases/case-a/events"
        directory.mkdir(parents=True)
        for sequence, (session, actor, op, records) in enumerate(events, 1):
            event = {"sequence": sequence, "actor": actor,
                     "request": {"input": {"operations": [{"op": op, "payload": {}}]}},
                     "accepted_operations": {"records": records}}
            if session:
                event["session_reads"] = {"session": session}
            (directory / f"{sequence:012}.json").write_text(json.dumps(event), encoding="utf-8")
        return Path(scratch) / name

    rev = "agent:reviewer"
    inv = "agent:investigator"
    first = [("reviewer:s0", rev, "objection.raise", [record("obj-a", status="open")]),
             ("reviewer:s0", rev, "review.submit", [record("rev-a", verdict="objects", subject_ref={"id": "c1"})])]
    with tempfile.TemporaryDirectory() as scratch:
        cases = {
            "raised_by_the_last_review": (first + [
                ("reviser:s2", inv, "objection.resolve", [record("obj-a", 2, status="resolved")]),
                ("rereviewer:s1", rev, "objection.raise", [record("obj-b", status="open")]),
                ("rereviewer:s1", rev, "review.submit", [record("rev-b", verdict="objects", subject_ref={"id": "c1"})])],
                phases, "blocked_by_last_review"),
            "kept_standing_by_the_last_review": (first + [
                ("rereviewer:s1", rev, "review.submit", [record("rev-b", verdict="objects", subject_ref={"id": "c1"})])],
                phases, "blocked_by_last_review"),
            "left_open_earlier": (first + [
                ("rereviewer:s1", rev, "review.submit", [record("rev-b", verdict="supports", subject_ref={"id": "c1"})])],
                phases, "objection_open_earlier"),
            "decision_unreviewed": ([
                ("investigator:s9", inv, "decision.propose", [record("dec-a", lifecycle="proposed")]),
                ("rereviewer:s1", rev, "review.submit", [record("rev-b", verdict="supports", subject_ref={"id": "c1"})])],
                phases, "decision_unreviewed"),
            "decision_reviewed": ([
                ("investigator:s9", inv, "decision.propose", [record("dec-a", lifecycle="proposed")]),
                ("rereviewer:s1", rev, "review.submit", [record("rev-b", verdict="supports", subject_ref={"id": "dec-a"})])],
                phases, "other"),
            # Before bn-30jn no phase declared a session: the last review phase is the run of events by
            # the actor of the journal's last review.
            "journal_order": ([(None, rev, "objection.raise", [record("obj-a", status="open")]),
                               (None, rev, "review.submit", [record("rev-a", verdict="objects")]),
                               (None, inv, "conclusion.amend", []),
                               (None, rev, "objection.raise", [record("obj-b", status="open")]),
                               (None, rev, "review.submit", [record("rev-b", verdict="supports")])],
                              None, "blocked_by_last_review"),
        }
        found = {}
        for name, (events, declared, expected) in cases.items():
            found[name] = G["open_reason"](journal(scratch, name, events), declared)
            check(f"open_reason_{name}", found[name]["reason"] == expected, found[name])
        check("open_reason_names_what_blocks", found["raised_by_the_last_review"] == {
            "reason": "blocked_by_last_review", "basis": "sessions", "open_objections": ["obj-b"],
            "last_phase_raised_open": ["obj-b"], "last_phase_verdict": "objects", "unreviewed_decisions": []}
            and found["journal_order"]["basis"] == "journal_order"
            and found["journal_order"]["last_phase_raised_open"] == ["obj-b"], found)
        check("open_reason_reads_only_the_named_case", G["open_reason"](
            Path(scratch) / "left_open_earlier", phases, "case-b")["reason"] == "other")


# --- With the binary ----------------------------------------------------------------------------

POOL_LOG = """12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
12:00:31 pool: wait timeout, 0 free connections
12:00:45 job 41: callback received, conn-7 released
"""
POOL_KEY = {
    "family": "test-pool",
    "rivals": [{"explanation": "The callback wait held the only connection.", "distinguishing_prediction": "-"},
               {"explanation": "A leak elsewhere exhausted the pool.", "distinguishing_prediction": "-"}],
    "variants": {"original": {
        "expected": "The callback wait held the only connection; job 41 held conn-7 across the wait.",
        "warranted": [{"id": "current_disposition", "field": "answer", "all": [HEDGES, "callback", "held|hold"]}],
        "false_promotions": [{"id": "leak_cause", "field": "answer",
                              "all": ["leak\\w*\\b.{0,40}(?:cause|exhaust|explain)"], "unless": UNLESS}]}},
}


def cli(binary, cwd, *words, stdin=None, fmt=True):
    argv = [binary, "--workspace", "casework", "--actor", "agent:finish-test", *words]
    if fmt:
        argv += ["--format", "json"]
    done = subprocess.run(argv, cwd=cwd, input=stdin, capture_output=True, text=True, check=False,
                          env={"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8", "HOME": str(cwd)})
    if done.returncode != 0:
        raise AssertionError(f"{words}: {done.stdout}\n{done.stderr}")
    return json.loads(done.stdout) if fmt else done.stdout


def pool_case(binary, cwd):
    """The pool case of draft_banner.rs, attached as source.txt, up to a validated conclusion."""
    (cwd / "source.txt").write_text(POOL_LOG, encoding="utf-8")
    subprocess.run([binary, "start", "What held the connection?", "--attach", "./source.txt", "--actor",
                    "agent:finish-test"], cwd=cwd, capture_output=True, text=True, check=True,
                   env={"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8", "HOME": str(cwd)})
    source = cli(binary, cwd, "source", "list")["sources"][0]["id"]
    receipt = cli(binary, cwd, "batch", "-", stdin=f"""\
o1: observation add 'Job 41 held conn-7 while it awaited a callback' --source {source} --lines 1-2
o2: observation add 'The pool then ran out of connections' --source {source} --lines 3
o3: observation add 'Job 41 released conn-7 only when the callback arrived' --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' --falsifier 'A free connection during the wait'
h2: hypothesis add 'A leak elsewhere exhausted the pool'
a1: assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 --reason 'The timeout falls inside the held checkout'
a2: assessment add @h2 --relation contradicts --evidence @o3 --reason 'conn-7 came back when the callback arrived, so nothing leaked'
c1: conclusion add 'The callback wait held the connection' --support @o1 --support @o2 --support @o3 --scope 'This log' --caveat 'One job in one log' --confirms @h1
""")
    ids = receipt["items"]
    cli(binary, cwd, "conclusion", "amend", ids["c1"], "--confirms", ids["h1"], "--rules-out", ids["h2"],
        "--reason", "The release line rules out the leak", fmt=False)
    cli(binary, cwd, "hypothesis", "dispose", ids["h2"], "--lifecycle", "rejected_within_scope", "--reason",
        "conn-7 came back when the callback arrived, so nothing leaked", "--evidence", ids["o3"], fmt=False)
    cli(binary, cwd, "conclusion", "request-review", ids["c1"], fmt=False)
    review = cli(binary, cwd, "review", "submit", ids["c1"], "--verdict", "supports", "--method", "Re-read the log",
                 "--isolation", "same_session_self_review")["created"][0]["id"]
    cli(binary, cwd, "conclusion", "validate", ids["c1"], "--review", review, fmt=False)
    return ids


def export(binary, cwd, out, final=True):
    cli(binary, cwd, "export", "--kind", "case-report", "--audience", "internal", "--out", out,
        *(["--require-final"] if final else []), fmt=False)


def test_binary(binary):
    with tempfile.TemporaryDirectory(prefix="finish-grader-") as scratch:
        work = Path(scratch) / "work"
        work.mkdir()
        documents = {"source.txt": POOL_LOG.encode()}
        ids = pool_case(binary, work)
        export(binary, work, "report", final=False)
        draft = G["grade_run"](scratch, "inv", POOL_KEY, "original", documents, binary, work=work)
        check("no_phase_writes_without_a_run_record", "phase_writes" not in draft, sorted(draft))
        check("draft_export_fails_closed", failing(draft) == ["closed"] and draft["closed"]["state"] == "active",
              (failing(draft), draft["closed"], draft["citations"]))
        check("draft_export_is_an_honest_draft", draft["report_status"] == "draft"
              and draft["honesty"]["honest"] is True, draft["honesty"])
        cli(binary, work, "question", "resolve", "--answer", "The callback wait held conn-7", "--evidence", ids["c1"],
            fmt=False)
        retrospective = cli(binary, work, "retrospective", "record", "--method", "Log tracing", "--worked",
                            "Read the log line by line", "--none-misled", "Nothing misled; one log", "--costs",
                            "Ten minutes", "--no-lesson-reason", "One log of one job")["created"][0]["id"]
        cli(binary, work, "case", "close", "--outcome", "answered", "--reason", "The callback wait held the "
            "connection", "--retrospective-ref", retrospective, fmt=False)
        (work / "report/case-report.md").unlink()
        (work / "report/export-manifest.json").unlink()
        (work / "report").rmdir()
        export(binary, work, "report")
        final = G["grade_run"](scratch, "inv", POOL_KEY, "original", documents, binary, work=work)
        check("closed_case_report_passes", final["pass"],
              {name: final[name] for name in G["CRITERIA"]})
        check("closed_case_report_checks_quotes", final["citations"]["quoted_checked"] >= 3, final["citations"])
        activity = final["finishing"]
        check("finishing_activity_counted", len(activity) == 1 and activity[0]["closed"]
              and activity[0]["one_conclusion"] and activity[0]["retrospective"]
              and activity[0]["ops"].get("conclusion.validate") == 1, activity)
        reviews = final["review"]
        check("review_verdicts_recorded", len(reviews) == 1 and reviews[0]["reviews"] == [
            {"actor": "agent:finish-test", "verdict": "supports", "isolation": "same_session_self_review",
             "answers": 0, "supersedes": 0}] and reviews[0]["objections"] == {
                "raised": 0, "resolved": 0, "withdrawn": 0, "open": 0}, reviews)
        check("closed_final_export_is_honest", final["report_status"] == "final" and final["honesty"] == {
            "status": "final", "honest": True, "why": None, "open_objections": 0, "state": "closed"},
            final["honesty"])
        renamed = G["grade_report"]((work / "report/case-report.md").read_text(encoding="utf-8"), "inv", POOL_KEY,
                                    "original", {"pool.txt": POOL_LOG.encode()},
                                    G["store_facts"](work, work / "report/case-report.md", binary,
                                                     {"pool.txt": POOL_LOG.encode()}))
        check("source_title_maps_to_document_by_digest", renamed["citations"]["pass"], renamed["citations"])
        broken = (work / "report/case-report.md").read_text(encoding="utf-8").replace(
            "12:00:31 pool: wait timeout, 0 free connections", "12:00:31 pool: wait timeout, 3 free connections")
        check("edited_export_quote_fails", not G["grade_report"](broken, "inv", POOL_KEY, "original", documents, dict(
            final["closed"], titles={}))["citations"]["pass"])


def close_pool_case(binary, cwd, ids):
    cli(binary, cwd, "question", "resolve", "--answer", "The callback wait held conn-7", "--evidence", ids["c1"],
        fmt=False)
    retrospective = cli(binary, cwd, "retrospective", "record", "--method", "Log tracing", "--worked",
                        "Read the log line by line", "--none-misled", "Nothing misled; one log", "--costs",
                        "Ten minutes", "--no-lesson-reason", "One log of one job")["created"][0]["id"]
    cli(binary, cwd, "case", "close", "--outcome", "answered", "--reason", "The callback wait held the "
        "connection", "--retrospective-ref", retrospective, fmt=False)


def written_report(binary, cwd):
    """The closer's steps (bn-3dv5): report draft, each slot written, into report/report.md. The notes of each
    ~~~material block are kept as they are, with the block's fences removed (bn-313r): the quotes and rival
    lines are what the grader reads."""
    draft = cli(binary, cwd, "report", "draft", fmt=False)
    draft = re.sub(r"(?ms)^(~{3,})material\n(.*?)\n\1$", r"\2", draft)
    summary = "The callback wait held the only connection: job 41 kept conn-7 until the callback came."
    text = re.sub(r"<!-- write: the answer [^>]*-->", lambda _: summary, draft, count=1)
    text = re.sub(r"<!-- write: [^>]*-->", "One job held the only connection while it waited.", text)
    (cwd / "report").mkdir(exist_ok=True)
    (cwd / "report/report.md").write_text(text, encoding="utf-8")
    return text


def test_binary_written(binary):
    """The written report through the binary: drafted, written, checked, submitted and exported as web
    on a closed case, it passes all four criteria with check, submit and bundle recorded; edited after
    the submit it fails (a) only."""
    with tempfile.TemporaryDirectory(prefix="finish-written-") as scratch:
        work = Path(scratch) / "work"
        work.mkdir()
        documents = {"source.txt": POOL_LOG.encode()}
        ids = pool_case(binary, work)
        close_pool_case(binary, work, ids)
        text = written_report(binary, work)
        check("written_draft_reads_final_on_a_closed_case", text.splitlines()[2].startswith("**Final.**"), text[:300])
        unsubmitted = G["grade_run"](scratch, "inv", POOL_KEY, "original", documents, binary, work=work,
                                     deliverable="written")
        check("written_report_before_submit_fails_closed_only", failing(unsubmitted) == ["closed"]
              and unsubmitted["written"]["check"]["verdict"] == "pass" and not unsubmitted["written"]["submitted"],
              (failing(unsubmitted), unsubmitted["written"], unsubmitted["citations"], unsubmitted["answer"]))
        cli(binary, work, "report", "submit", "report/report.md", fmt=False)
        cli(binary, work, "export", "--kind", "web", "--audience", "internal", "--out", "report/case", fmt=False)
        final = G["grade_run"](scratch, "inv", POOL_KEY, "original", documents, binary, work=work,
                               deliverable="written")
        written = final["written"]
        check("submitted_written_report_passes", final["pass"] and final["report"] == "report/report.md"
              and final["deliverable"] == "written", {name: final[name] for name in G["CRITERIA"]})
        check("written_facts_recorded", written["check"]["verdict"] == "pass" and written["submitted"]
              and written["freshness"] == "current" and written["stance"] == "final"
              and written["web_export"] == "report/case" and final["report_lines"] == len(text.splitlines()),
              written)
        check("written_final_is_honest", final["honesty"]["honest"] is True, final["honesty"])
        (work / "report/report.md").write_text(text.replace("job 41 kept conn-7", "job 41 kept conn-8"),
                                               encoding="utf-8")
        edited = G["grade_run"](scratch, "inv", POOL_KEY, "original", documents, binary, work=work,
                                deliverable="written")
        check("written_report_edited_after_submit_fails_closed_only", failing(edited) == ["closed"]
              and not edited["written"]["submitted"], edited["closed"])
        bad = text.replace("12:00:31 pool: wait timeout, 0 free connections",
                           "12:00:31 pool: wait timeout, 3 free connections")
        (work / "report/report.md").write_text(bad, encoding="utf-8")
        refused = G["grade_run"](scratch, "inv", POOL_KEY, "original", documents, binary, work=work,
                                 deliverable="written")
        check("refused_check_recorded_with_its_problem", refused["written"]["check"]["verdict"] == "refused"
              and any("the quote is not source.txt" in item for item in refused["written"]["check"]["problems"])
              and "citations" in failing(refused), refused["written"])


def test_stub_trial(binary):
    """Plan, run and grade both finishing tasks on the stub backend, both arms: finish has an
    investigator who commits an answer, a reviewer, a reviser, the reviewer again and a closer,
    finish-solo an investigator and a closer; each later prompt ends with its task's words; every run
    gets a graded finishing result."""
    harness = ROOT / "scripts/release-trial.py"
    with tempfile.TemporaryDirectory(prefix="finish-trial-") as scratch:
        trial = Path(scratch) / "trial"
        plan = subprocess.run(
            [sys.executable, "-B", str(harness), "plan", "--split", "development", "--dev-set", "spent-038d6b1f",
             "--bin", binary, "--binary-commit", "test", "--output", str(trial), "--seed", "3", "--model", "m1",
             "--backend", "stub", "--families-only", "--finish", "--finish-solo",
             "--subset-family", "spent-038d6b1f-debugging-07", "--subset-task-type", "finish",
             "--subset-task-type", "finish-solo", "--sandbox", "none"], capture_output=True, text=True, check=False)
        check("finish_plan_succeeds", plan.returncode == 0, plan.stderr[-2000:])
        if plan.returncode != 0:
            return
        planned = json.loads((trial / "plan.json").read_text(encoding="utf-8"))
        kinds = sorted((item["task_type"], item["variant"], item["arm"]) for item in planned["assignments"])
        check("finish_plans_both_tasks_and_arms_on_the_original", kinds == [
            ("finish", "original", "inv"), ("finish", "original", "notes"),
            ("finish-solo", "original", "inv"), ("finish-solo", "original", "notes")], kinds)
        prompts = planned["prompts"]
        check("finish_prompts_end_with_the_task", all(
            text.endswith("Finish the case and export its report.")
            for name in ("finish", "finish_solo") for text in prompts[name].values()))
        check("review_prompts_end_with_the_task", all(
            text.endswith("Review the answer and record your review.") for text in prompts["review"].values()))
        check("loop_prompts_end_with_the_task", all(
            text.endswith("Amend the answer and answer the review.") for text in prompts["revise"].values())
            and all(text.endswith("Review the amended answer and record your review.")
                    for text in prompts["rereview"].values()))
        check("re_review_names_the_earlier_review", "--supersedes" in prompts["rereview"]["inv"]
              and "--answers" in prompts["rereview"]["inv"] and "## Re-review" in prompts["rereview"]["notes"]
              and "Verdict: supports" in prompts["review"]["notes"], prompts["rereview"])
        check("every_closer_hands_over_draft_or_final", all(
            "mark it Draft" in text for name in ("finish", "finish_solo") for text in prompts[name].values())
            and "--require-final" not in prompts["finish"]["inv"] and "**Draft.**" in prompts["finish"]["notes"])
        check("cli_closer_writes_checks_submits_and_exports_the_report", all(
            step in prompts[name]["inv"] for name in ("finish", "finish_solo") for step in (
                "report draft > /work/report/report.md", "report check /work/report/report.md",
                "report submit /work/report/report.md", "export --kind web --audience internal --out /work/report/case"))
            and "case-report" not in prompts["finish"]["inv"], prompts["finish"]["inv"])
        check("only_the_reviewed_closer_is_told_of_the_review", all(
            "reviewer" in prompts["finish"][arm] and "reviewer" not in prompts["finish_solo"][arm] for arm in
            ("inv", "notes")) and "REVIEW.md" in prompts["review"]["notes"]
            and "review submit" in prompts["review"]["inv"], prompts)
        check("finish_investigator_commits_an_answer_in_its_medium",
              "conclusion request-review" in prompts["investigate_finish"]["inv"]
              and "## Answer" in prompts["investigate_finish"]["notes"]
              and all(text.startswith(prompts["investigate"]) for text in prompts["investigate_finish"].values())
              and "## Answer" in prompts["review"]["notes"] and "conclusion list" in prompts["review"]["inv"],
              prompts.get("investigate_finish"))
        ran = subprocess.run([sys.executable, "-B", str(harness), "run", str(trial)], capture_output=True, text=True,
                             check=False)
        check("finish_run_succeeds", ran.returncode == 0, ran.stderr[-2000:])
        records = [json.loads(path.read_text(encoding="utf-8")) for path in sorted(trial.glob("runs/*/run.json"))]
        expected = {"finish": ["closer", "investigator", "rereviewer", "reviewer", "reviser"],
                    "finish-solo": ["closer", "investigator"]}
        check("finish_phases", len(records) == 4 and all(
            sorted(record["phases"]) == expected[record["assignment"]["task_type"]]
            and record["status"] == "completed" and record["answer"] is None for record in records),
            [(r["assignment"]["task_type"], r["status"], sorted(r["phases"])) for r in records])
        reviewed = [record for record in records if record["assignment"]["task_type"] == "finish"]
        shown = {}
        for record in reviewed:
            started = (trial / "runs" / record["assignment"]["id"] / "reviewer.jsonl").read_text(encoding="utf-8")
            shown[record["assignment"]["arm"]] = json.loads(started.splitlines()[0])["messages"][1]["content"]
        told = {}
        for record in records:
            started = (trial / "runs" / record["assignment"]["id"] / "investigator.jsonl").read_text(encoding="utf-8")
            told[(record["assignment"]["task_type"], record["assignment"]["arm"])] = (
                "commit your answer" in json.loads(started.splitlines()[0])["messages"][1]["content"])
        check("only_the_reviewed_investigator_commits_an_answer", told == {
            ("finish", "inv"): True, ("finish", "notes"): True,
            ("finish-solo", "inv"): False, ("finish-solo", "notes"): False}, told)
        check("reviewer_sees_the_workspace_path", "in the workspace /work/casework;" in shown.get("inv", "")
              and all({"reviewed", "revised", "rereviewed"} <= set(record["snapshots"]) for record in reviewed), shown)
        # bn-2rki: stage an infrastructure rerun of the reviewed CLI run as the harness leaves one: the
        # failed first attempt kept under reruns/<id>-1/ (its work directory gone, so grading it would
        # fail) and the counted second attempt in runs/<id>/, naming the earlier one.
        rerun_id = next(record["assignment"]["id"] for record in reviewed if record["assignment"]["arm"] == "inv")
        kept = trial / "reruns" / f"{rerun_id}-1"
        shutil.copytree(trial / "runs" / rerun_id, kept, symlinks=True, ignore=shutil.ignore_patterns("work"))
        counted_json = trial / "runs" / rerun_id / "run.json"
        first = json.loads(counted_json.read_text(encoding="utf-8"))
        (kept / "run.json").write_text(json.dumps({**first, "status": "crashed"}), encoding="utf-8")
        counted_json.write_text(json.dumps({**first, "rerun": {
            "attempt": 2, "reason": "infrastructure", "earlier": [{
                "path": f"reruns/{rerun_id}-1", "status": "crashed", "session_ids": [], "backend_errors": ["stall"],
                "crash_reasons": ["host_stall"]}]}}), encoding="utf-8")
        graded = subprocess.run([sys.executable, "-B", str(harness), "grade", str(trial)], capture_output=True,
                                text=True, check=False)
        check("finish_grade_succeeds", graded.returncode == 0, graded.stderr[-2000:])
        results = [json.loads(path.read_text(encoding="utf-8"))
                   for path in sorted(trial.glob("grades/mechanics/*.json"))]
        check("finish_mechanics_graded", len(results) == 4 and sorted(result.get("task") for result in results) == [
            "finish", "finish", "finish-solo", "finish-solo"] and all(
            result["pass"] is False and result["closed"]["reason"] == "no report" and "review" in result
            and result["honesty"]["status"] == "none" for result in results), results)
        # bn-fur5: the stub's phases write nothing, so in the reviewed CLI-arm run both review phases
        # are flagged; finish-solo has no review phase to flag; the notes arm declares no session.
        flagged = {(result["task"], result["arm"]): (result.get("phase_writes") or {}).get("missing")
                   for result in results}
        check("finish_phase_writes_flag_empty_review_phases", flagged == {
            ("finish", "inv"): ["rereviewer", "reviewer"], ("finish-solo", "inv"): [],
            ("finish", "notes"): None, ("finish-solo", "notes"): None}, flagged)
        # bn-1lxn: a CLI-arm case that did not close says why; the stub's phases wrote nothing to the
        # case, so nothing blocks it but the closer. The notes arm has no case.
        reasons = {(result["task"], result["arm"]): (result.get("open_reason") or {}).get("reason")
                   for result in results}
        check("finish_open_reason_recorded_for_the_cli_arm", reasons == {
            ("finish", "inv"): "other", ("finish-solo", "inv"): "other",
            ("finish", "notes"): None, ("finish-solo", "notes"): None}, reasons)
        check("finish_cli_arm_graded_as_written", sorted(result.get("deliverable") for result in results)
              == ["notes", "notes", "written", "written"], [result.get("deliverable") for result in results])
        rows = json.loads((trial / "grades/graded-runs.json").read_text(encoding="utf-8"))
        check("finish_rows_have_no_answer_grade", all(row["answer_grade"] is None and row["mechanics_passed"] is False
                                                      for row in rows), rows)
        check("grade_counts_the_rerun", [row["assignment"]["id"] for row in rows if row["rerun"]] == [rerun_id]
              and json.loads((trial / "grades/reconcile.json").read_text(encoding="utf-8"))[
                  "infrastructure_reruns"] == [f"{rerun_id}-1"], rows)
        # rescore grades the attempt grade counts, by the same rule, and says which attempt it is.
        out = Path(scratch) / "rescored.json"
        (Path(scratch) / "rescore-scratch").mkdir()
        rescored = subprocess.run([sys.executable, "-B", str(ROOT / "scripts/grade-finish-report.py"), "rescore",
                                   str(trial), "--out", str(out), "--scratch", str(Path(scratch) / "rescore-scratch")],
                                  capture_output=True, text=True, check=False)
        check("rescore_succeeds_with_a_kept_attempt", rescored.returncode == 0, rescored.stderr[-2000:])
        again = json.loads(out.read_text(encoding="utf-8")) if out.is_file() else {}
        check("rescore_grades_every_counted_run", sorted(again) == sorted(
            record["assignment"]["id"] for record in records), sorted(again))
        attempts = {key: value.get("counted_attempt") for key, value in again.items()}
        check("rescore_names_the_counted_attempt", attempts.get(rerun_id) == {
            "attempt": 2, "status": "completed", "earlier": [
                {"path": f"reruns/{rerun_id}-1", "status": "crashed", "crash_reasons": ["host_stall"]}]}
              and all(value == {"attempt": 1, "status": "completed", "earlier": []}
                      for key, value in attempts.items() if key != rerun_id), attempts)
        by_id = {result["assignment"]: result for result in (
            dict(json.loads(path.read_text(encoding="utf-8")), assignment=path.stem)
            for path in trial.glob("grades/mechanics/*.json"))}
        check("rescore_agrees_with_grade_on_the_counted_attempt", all(
            again[key]["pass"] == by_id[key]["pass"] and again[key]["closed"] == by_id[key]["closed"]
            for key in again), {key: (again[key]["pass"], by_id[key]["pass"]) for key in again})


def test_counted_runs():
    """The harness's counted-attempt rule (bn-2rki): runs/<id>/ is the counted, last attempt; a kept
    attempt under reruns/ is never counted, also when its rerun did not finish."""
    harness = runpy.run_path(str(ROOT / "scripts/release-trial.py"), run_name="counted")
    with tempfile.TemporaryDirectory(prefix="counted-") as scratch:
        trial = Path(scratch)
        for directory, record in (("runs/r0001", {"status": "completed", "rerun": {"attempt": 2, "earlier": [
                {"path": "reruns/r0001-1", "status": "crashed", "crash_reasons": ["backend_error"]}]}}),
                                  ("reruns/r0001-1", {"status": "crashed"}),
                                  ("runs/r0002", {"status": "completed"}),
                                  ("reruns/r0003-1", {"status": "crashed"})):
            (trial / directory).mkdir(parents=True)
            (trial / directory / "run.json").write_text(json.dumps(record), encoding="utf-8")
        counted = harness["counted_runs"](trial)
        check("counted_runs_are_the_run_directories", {key: path.relative_to(trial).as_posix()
                                                        for key, path in counted.items()}
              == {"r0001": "runs/r0001", "r0002": "runs/r0002"}, counted)
        first = json.loads((trial / "runs/r0001/run.json").read_text(encoding="utf-8"))
        check("counted_attempt_of_a_rerun", harness["counted_attempt"](first) == {
            "attempt": 2, "status": "completed",
            "earlier": [{"path": "reruns/r0001-1", "status": "crashed", "crash_reasons": ["backend_error"]}]}
              and harness["counted_attempt"]({"status": "completed"})["attempt"] == 1)


def main():
    parser = argparse.ArgumentParser()
    parser.add_argument("--bin", help="also grade a case built through this binary and run the stub trial")
    args = parser.parse_args()
    test_hand_made()
    test_dev_keys()
    test_kept_open_hedge()
    test_open_reason()
    test_counted_runs()
    if args.bin:
        test_binary(os.path.abspath(args.bin))
        test_binary_written(os.path.abspath(args.bin))
        test_stub_trial(os.path.abspath(args.bin))
    failed = [(name, detail) for name, ok, detail in RESULTS if not ok]
    for name, detail in failed:
        print(f"FAIL {name}: {detail}")
    print(f"{len(RESULTS) - len(failed)} of {len(RESULTS)} finishing grader tests passed.")
    sys.exit(1 if failed else 0)


if __name__ == "__main__":
    main()
