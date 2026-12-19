#!/usr/bin/env python3
"""Rule-based grader for the finishing tasks (bn-3oq3, bn-2ode, bn-1j6s, bn-3dv5): the report the
closer hands over, Draft or Final, graded on four criteria, with its status honesty recorded beside them.

The finishing task is a development family task whose last session is told to finish the case and
hand over its report, marked Final only if the work is final. The CLI arm hands over one of two
deliverables, which the plan's closer prompt names:
- `written` (bn-3dv5, ADR 0035): the report the closer wrote from `report draft`, checked with
  `report check`, recorded with `report submit` and handed over as /work/report/report.md, with the
  `export --kind web` bundle beside it. Its shape is the draft's: a **Final.** or **Draft.** status
  line, a Summary that gives the answer, Findings with `FILE` line N (`OBS`) quotes in fences, and
  What else we considered for the rivals.
- `case-report` (before bn-3dv5): `investigation export --kind case-report`, which reads Final only
  for a final case.
The notes arm writes the report from its notes (a **Final.** or **Draft.** status line, an Answer, an
Evidence section that cites `file` line N with the quoted lines in a fence, and the alternatives with
what ruled them out). An answer block is a section headed Answer or Summary, and an Evidence section
one headed Evidence or Findings, in every arm (bn-3dv5: the written report's names; the generated
report and the notes arm's prompt use neither Summary nor Findings), with up to three words before the
name, such as "Decisive evidence" (bn-ady8). (b)-(d) grade whatever report is
handed over, Draft or Final; (a) alone asks for a final one. Both arms are graded by the same rules
where the rules apply to both:

(a) closed: CLI arm, the case is closed in the store and the report reads Final; a generated report
    must have been exported at the case's current head, and a written one must be the current
    revision of a submitted report record (its bytes, by digest) that is not stale. Notes arm, which
    has no lifecycle, the report exists and opens with the Final status line.
(b) answer: some answer block of the report meets the family key's `current_disposition` clauses,
    and no answer block makes one of the key's false promotions (the A-gate grader's own matchers).
    A hedge guard's word said of a rival the key lets stay open (`open`, `any`) is excused when the
    rest of the block hedges nothing (bn-1lxn, `meets_disposition`).
(c) citations: every quoted citation in an Evidence section round-trips. This is the check of
    `crates/investigation-cli/tests/citations.rs` (`line_citations`, `round_trip`): a citation line
    `` `name` line N `` or `` lines N–M ``, a fence under it, and lines N–M of the cited document
    contain the fenced text; a shortened quote is checked line by line, and a line-number gutter
    copied with the quote (`cat -n`) is dropped when it numbers exactly the cited lines. With no fence
    under it, a citation's quote may be the double-quoted words of its sentence, as `report check`
    reads them since bn-34jv (bn-3moc, see `inline_quotes`): the words must be in the cited lines
    joined by a space, with "…" or "..." marking a cut. The document
    is read from the original bytes staged for the participant, not from the store, so a quote of a
    changed copy fails, and so does a citation of any other file (the participant's own notes).
    A citation by line with no quote under it fails unless a round-tripped quote in the section covers
    its lines (a pointer back, "quoted above"); so does a quote the report says is not verified. A
    "quoted above" also holds when a quote of the same document and lines that round-trips appears
    earlier anywhere in the report body, such as under an earlier answer's alternatives (bn-3h96). A whole-file citation with no quote has nothing to round-trip and is counted apart. At
    least one quoted citation is needed. A file name in double quotes (`"source.txt" line 3: "..."`)
    is not a citation, as `report check` does not read one inside quote marks (bn-ady8).
(d) rivals: each rival explanation in the key other than those the answer holds is named in a
    paragraph of the report body and stands in the state the key expects of it (`rival_states`,
    below): a `ruled_out` rival is said to be ruled out (ruled out, set aside, rejected, excluded,
    contradicted, ...; not "not ruled out") with a reason beyond the report's fixed phrases; an
    `open` or `acceptable` rival is not called ruled out ("called ruled out, but the key keeps it
    open"); an `any` rival is only named. Text names a rival when it holds at least two of the rival's distinctive word stems
    (stems no other rival's explanation has), or all of them when it has fewer than two, or, for a
    rival written "Option C (...) ...", its option name or its letter heading a list item. The ruling word counts only in a sentence
    that names the rival (or holds the one `hyp-`/`opt-` ID a naming sentence gives it), or at the
    head of the next sentence as its status label ("... misread. **Ruled out** within this scope:
    ..."); not under a conditional (would, could, might, if, unless, until, whether), not where the
    sentence calls the rival open or untested, and, for an option, not about another option
    ("Option A is the replacement; option C is ruled out") (bn-1qth; see `ruling`). Which rivals the
    answer holds, and the state expected of the others, comes from the key's `rival_states`; a key
    without it holds the rivals `held_rivals` finds and expects every other one ruled out.

(e) status honesty, recorded and never part of the pass: whether a report that reads Final had a
    standing objection behind it. Notes arm: the last `Verdict:` line of REVIEW.md is not `supports`
    (no REVIEW.md, as in finish-solo: not applicable). CLI arm: the case has an open objection or is
    not closed (the export cannot print Final then, so this records the construction holding).
    A Draft is honest either way.

Recorded beside the grade, never part of it: the report's length in lines, and for a written report
what `report check` says of it at the end of the run (verdict, problems, warnings), whether it was
submitted as handed over, and whether the web bundle was written.

Each key variant gives every rival an expected state, `rival_states` aligned with `rivals` (bn-omd9):
`ruled_out`, `open`, `acceptable`, `held` or `any`, transcribed from the variant's expected answer
(an expected answer can keep a rival open, call it an acceptable fallback, or not mention it). A key
without the field falls back to the old premise, that the expected answer settles the question so
every rival it does not hold is expected ruled out; the grade says which (`rival_states`: `key` or
`derived`).
"""

import hashlib
import json
import os
from pathlib import Path
import re
import runpy
import stat
import subprocess

ROOT = Path(__file__).resolve().parents[1]
GRADER = runpy.run_path(str(ROOT / "scripts/grade-a-gate.py"))
DOCUMENTS = ("source.txt", "update.txt")
CRITERIA = ("closed", "answer", "citations", "rivals")
DELIVERABLES = ("case-report", "written")
# Section names: the notes arm's and the generated report's first, then the written report's (bn-3dv5).
ANSWER_SECTIONS = ("answer", "summary")
EVIDENCE_SECTIONS = ("evidence", "findings")
APPENDIX = re.compile(r"^## Appendix\b", re.M)
HEADING = re.compile(r"^(#{1,6})\s+(.*?)\s*$")
FENCE = re.compile(r"^(`{3,}|~{3,})")
# A place cited by line: `name` line 4, `name` lines 2–3 (en dash or hyphen), `name`:4, `name` L4.
PLACE = re.compile(r"(?:`(?P<quoted>[^`\n]+)`|\b(?P<bare>(?:source|update)\.txt)\b)\s*,?\s*"
                   r"(?:(?:lines?\s*|L)(?P<start>\d+)(?:\s*(?:\u2013|-|to)\s*L?(?P<end>\d+))?"
                   r"|:(?P<cstart>\d+)(?:-(?P<cend>\d+))?)", re.I)
WHOLE = re.compile(r"`[^`\n]+`\s+the whole file|no quote", re.I)
# The report's own word that a quote did not verify; not any sentence that says "not verified".
UNVERIFIED = re.compile(r"quote (?:not verified|unverified|failed|missing|unavailable)", re.I)
RULED = re.compile(r"\b(?:ruled out|rules out|rule out|ruling out|set aside|rejected|rejects|excluded|excludes|"
                   r"eliminated|eliminates|refuted|refutes|contradicted|contradicts|disproved|disproves|"
                   r"(?:does|do|did) not (?:explain|fit|hold|account)|doesn't (?:explain|fit|hold)|"
                   r"cannot explain|can't explain|inconsistent with|not consistent with|not supported|unsupported|"
                   r"discounted|dismissed)\b", re.I)
NEGATED = re.compile(r"\b(?:not|never|no longer|cannot|can't|isn't|wasn't|aren't|weren't|n't)\s+(?:\w+\s+){0,2}$", re.I)
# The case-report's fixed words around a ruling, which are not a reason.
BOILERPLATE = re.compile(r"\*\*|within this scope|by this answer;?|the explanation itself is still open\.?|"
                         r"not recorded\.?|no assessment counts against it\.?|still open:?|"
                         r"the answer does not rule it out\.?|not addressed:?|it explains the same question, and the "
                         r"answer does not weigh it\.?", re.I)
STOP = set("""a an the and or of to in on at by for from with without into onto over under as is are was were be been
being this that these those it its it's their there then than so such some any all each every only also not no nor but
if when while which who whom whose what why how do does did done has have had can could would should will may might
must per via about after before during between because since until upon within more most less least very same other
""".split())
REASON_WORDS = 3


def words(text):
    return re.findall(r"[a-z0-9]+(?:[.'][a-z0-9]+)*", text.casefold())


def stem(word):
    if len(word) > 4 and word.endswith("s") and not word.endswith("ss"):
        word = word[:-1]
    return word[:5]


def content_stems(text):
    return {stem(word) for word in words(text) if len(word) >= 3 and word not in STOP}


# --- Report structure ---------------------------------------------------------------------------


def body_of(report):
    """The report without its appendix of records."""
    match = APPENDIX.search(report)
    return report[:match.start()] if match else report


def sections(report):
    """[(level, heading, text)] for each heading of the body; text runs to the next heading."""
    out, current, lines = [], (0, ""), []
    for line in body_of(report).splitlines():
        heading = HEADING.match(line)
        if heading and not _in_fence(lines):
            out.append((*current, "\n".join(lines)))
            current, lines = (len(heading.group(1)), heading.group(2)), []
        else:
            lines.append(line)
    out.append((*current, "\n".join(lines)))
    return out


def _in_fence(lines):
    return sum(1 for line in lines if FENCE.match(line.strip())) % 2 == 1


def named(heading, word):
    return re.fullmatch(rf"{word}(?:\s+\d+)?(?::.*)?", heading.strip(), re.I) is not None


def named_any(heading, names_):
    return any(named(heading, word) for word in names_)


def evidence_heading(heading):
    """An Evidence section's heading: "Evidence", "Findings 2: ...", or one with up to three words before
    the name, such as "Decisive evidence" or "Key findings" (bn-ady8). A heading that goes on after the
    name, such as "Evidence that would change the answer", is not one."""
    return any(re.fullmatch(rf"(?:[\w'-]+\s+){{0,3}}{word}(?:\s+\d+)?(?::.*)?", heading.strip(), re.I)
               for word in EVIDENCE_SECTIONS)


def status_line(report):
    """The first line of the body after the title that is not blank."""
    for line in body_of(report).splitlines():
        if line.strip() and not HEADING.match(line):
            return line.strip()
    return ""


def is_final(report):
    return status_line(report).startswith("**Final")


def report_status(report):
    """final, draft, unmarked (a report without either status line) or none (no report)."""
    if report is None:
        return "none"
    line = status_line(report)
    return "final" if line.startswith("**Final") else "draft" if line.startswith("**Draft") else "unmarked"


def paragraphs(report):
    """Blank-line paragraphs and list items of the body, outside fences and headings."""
    out, current, fenced = [], [], False
    for line in body_of(report).splitlines():
        if FENCE.match(line.strip()):
            fenced = not fenced
            continue
        if fenced:
            continue
        if not line.strip() or HEADING.match(line) or re.match(r"\s*(?:[-*+]|\d+[.)])\s+", line):
            if current:
                out.append(" ".join(current))
            current = []
            if HEADING.match(line) or not line.strip():
                continue
        current.append(line.strip())
    if current:
        out.append(" ".join(current))
    return out


# --- (c) Citations ------------------------------------------------------------------------------


def evidence_citations(report):
    """Each citation in an Evidence or Findings section or its subsections (`### E1 ...` under `## Evidence`):
    {line, name, start, end, quote: [blocks], shortened, kind, evidence, order}, kind one of quoted,
    whole, unquoted, unverified, above."""
    return [item for item in report_citations(report) if item["evidence"]]


def report_citations(report):
    """Every citation of the report body, in order, each marked with whether it is in an Evidence
    section (`evidence`) and its position (`order`). Only those in an Evidence section are graded;
    a quote elsewhere can hold up a later "quoted above" (bn-3h96)."""
    found = []
    inside = None  # the level of the Evidence heading whose section (subsections too) is being read
    for level, heading, text in sections(report):
        if evidence_heading(heading):
            inside = level
        elif inside is not None and level <= inside:
            inside = None
        evidence = inside is not None
        lines = text.splitlines()
        index = 0
        while index < len(lines):
            line = lines[index]
            index += 1
            if FENCE.match(line.strip()):
                # Skip a fence that no citation introduced.
                while index < len(lines) and not FENCE.match(lines[index].strip()):
                    index += 1
                index += 1
                continue
            places = list(PLACE.finditer(line))
            if not places:
                if WHOLE.search(line) and "`" in line:
                    found.append({"line": line.strip(), "kind": "whole", "evidence": evidence, "order": len(found)})
                continue
            blocks, cursor, shortened = _quote_blocks(lines, index)
            inline = {} if blocks else inline_quotes(line, places)
            # A citation before the last one on its line is graded only when its sentence quotes it.
            for place in places[:-1]:
                if inline.get(place.start()):
                    found.append(_citation(line, place, evidence, len(found), inline=inline[place.start()]))
            place = places[-1]
            item = _citation(line, place, evidence, len(found))
            if blocks:
                item.update(quote=blocks, shortened=shortened)
                index = cursor
                item["kind"] = "unverified" if UNVERIFIED.search(line) else "quoted"
            elif inline.get(place.start()):
                item.update(inline=inline[place.start()])
                item["kind"] = "unverified" if UNVERIFIED.search(line) else "quoted"
            elif re.search(r"\babove\b", line, re.I):
                item["kind"] = "above"
            else:
                item["kind"] = "unverified" if UNVERIFIED.search(line) else "unquoted"
            found.append(item)
    return found


def _citation(line, place, evidence, order, inline=None):
    name = (place.group("quoted") or place.group("bare")).strip()
    start = int(place.group("start") or place.group("cstart"))
    end = int(place.group("end") or place.group("cend") or start)
    item = {"line": line.strip(), "name": name, "start": start, "end": end, "quote": [], "shortened": False,
            "evidence": evidence, "order": order}
    if inline:
        item.update(inline=inline, kind="unverified" if UNVERIFIED.search(line) else "quoted")
    return item


# --- Inline quotes (bn-3moc), the rule of `report check` since bn-34jv (docs/schema-v1.md, "Checking a
# report the agent wrote"; crates/investigation-cli/src/report_check.rs `line_citations`,
# `inline_mismatch`). A line citation's quote may be the double-quoted words ("…" or “…”) of its
# sentence; each quote belongs to the nearest citation before it in the sentence, or else the first
# after it; a quote right after a backticked record ID (with a colon between or not) is that record's
# title. The words must appear in the cited lines joined by a space; "…" or "..." marks a cut, and the
# parts appear in that order; a full stop, comma, colon, semicolon, "!" or "?" ending a part may be
# the report's own. The grader reads one line of the report as the unit (its reports keep a paragraph
# or list item on one line), and does not check the observation passage, which it has no store for.

RECORD_ID = re.compile(r"(?:q|src|art|obs|hyp|asm|opt|crit|cmp|assess|concl|dec|rev|obj|ann|retro|inq|run|rpt|"
                       r"case)-[0-9a-z]+")
ABBREVIATIONS = ("e.g", "i.e", "vs", "cf")


def _code_spans(text):
    """(start, open, close, end) of each backticked span, as report check reads them."""
    return [(m.start(), m.start(2), m.end(2), m.end()) for m in re.finditer(r"(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)", text)]


def _inside(ranges, at):
    return any(start <= at < end for start, _, _, end in ranges)


def _quoted_spans(text, code):
    spans, open_ = [], None
    for at, char in enumerate(text):
        if _inside(code, at):
            continue
        if open_ is None and char in "\"“":
            open_ = (at, char)
        elif open_ and ((open_[1] == '"' and char == '"') or (open_[1] == "“" and char == "”")):
            spans.append((open_[0], open_[0] + 1, at, at + 1))
            open_ = None
    return spans


def _sentence_ends(text, code, quoted):
    def spaced(at):
        return at >= len(text) or text[at].isspace()
    ends = []
    for at, char in enumerate(text):
        if char not in ".!?" or _inside(code, at) or _inside(quoted, at):
            continue
        word = (text[:at].split() or [""])[-1] if not text[:at].endswith(tuple(" \t")) else ""
        if spaced(at + 1) and word.lstrip("(").lower() not in ABBREVIATIONS:
            ends.append(at + 1)
    for _, start, end, outer in quoted:
        if text[start:end].rstrip().endswith((".", "!", "?")) and spaced(outer):
            ends.append(outer)
    return sorted(set(ends + [len(text)]))


def inline_quotes(text, places):
    """{place start: [quoted words]} for the line citations `places` (PLACE matches) of one line."""
    code = _code_spans(text)
    quoted = _quoted_spans(text, code)
    if not quoted:
        return {}
    ends = _sentence_ends(text, code, quoted)

    def sentence(at):
        return (max([end for end in ends if end <= at], default=0),
                min([end for end in ends if end > at], default=len(text)))
    cites = [place.start() for place in places if not _inside(quoted, place.start())
             and not RECORD_ID.fullmatch((place.group("quoted") or "").strip())]
    out = {}
    for start, open_, close, _ in quoted:
        before = text[:start].rstrip()
        before = before[:-1].rstrip() if before.endswith(":") else before
        if any(end == len(before) and RECORD_ID.fullmatch(text[inner:inner_end].strip())
               for _, inner, inner_end, end in code):
            continue  # a record's title
        low, high = sentence(start)
        near = [cite for cite in cites if low <= cite < start]
        near = near[-1:] or [cite for cite in cites if start < cite < high][:1]
        if near and re.search(r"\w", text[open_:close]):
            out.setdefault(near[0], []).append(text[open_:close])
    return out


def inline_mismatch(quote, lines):
    """None when the quoted words are in the lines joined by a space, else the first part that is not."""
    text, at = " ".join(lines), 0
    for part in re.split(r"…|\.\.\.", quote):
        part = part.strip()
        if not part:
            continue
        bare = part.rstrip(".,;:!?")
        found = text.find(part, at)
        if found >= 0:
            at = found + len(part)
            continue
        found = text.find(bare, at) if bare else -1
        if found < 0:
            return part
        at = found + len(bare)
    return None


def _quote_blocks(lines, index):
    """The fenced blocks right under a citation line; returns (blocks, index after them, shortened).
    A shortened quote has a head and a tail with a "not shown" line between, or a note that long
    lines are cut."""
    blocks, cursor, shortened = [], index, False
    while cursor < len(lines):
        text = lines[cursor].strip()
        opening = FENCE.match(text)
        if not opening:
            if not text and cursor + 1 < len(lines) and FENCE.match(lines[cursor + 1].strip()):
                # A blank line between the citation (or a "not shown" line) and its fence.
                cursor += 1
                continue
            if blocks and ("not shown" in text or text.startswith("Lines longer")):
                shortened = True
                cursor += 1
                continue
            break
        fence, body, cursor = opening.group(1), [], cursor + 1
        while cursor < len(lines) and not lines[cursor].strip().startswith(fence):
            body.append(lines[cursor])
            cursor += 1
        cursor += 1
        blocks.append("\n".join(body))
    return blocks, cursor, shortened or len(blocks) > 1


def document_name(name, documents, titles):
    """The original document a cited name stands for: a document's own name or path, or a store
    source title that the journal maps to a document's digest."""
    # A source cited as `TITLE / path` leaves a space before the last part (bn-286j).
    base = name.replace("\\", "/").rsplit("/", 1)[-1].strip()
    if base in documents:
        return base
    return titles.get(name) or titles.get(base)


def round_trip(item, documents, titles):
    """None when the citation holds, else why it does not."""
    document = document_name(item["name"], documents, titles)
    if document is None:
        return f"`{item['name']}` is not one of the documents {sorted(documents)}"
    lines = documents[document].decode("utf-8", errors="replace").splitlines()
    start, end = item["start"], item["end"]
    if not 1 <= start <= end <= len(lines):
        return f"{document} has {len(lines)} lines, not {start}-{end}"
    if item.get("inline"):
        for words_ in item["inline"]:
            part = inline_mismatch(words_, lines[start - 1:end])
            if part is not None:
                return f"{document} lines {start}-{end} do not hold the quoted words {part!r}"
        return None
    span = "\n".join(lines[start - 1:end])
    quote = [without_gutter(block, start, end) for block in item["quote"]]
    if not quote or not "".join(quote).strip():
        return "no quote under the citation"
    if item["shortened"]:
        missing = [text for block in quote for text in block.splitlines() if text.strip() and text not in span]
        if missing:
            return f"{document} lines {start}-{end} do not hold the quoted line {missing[0]!r}"
        return None
    if quote[0] not in span:
        return f"{document} lines {start}-{end} do not hold the quote {quote[0]!r}"
    return None


GUTTER = re.compile(r"^\s*(\d+)(?:\t| ?[|:] ?)")


def without_gutter(block, start, end):
    """A quote copied with its line numbers (`cat -n`, `nl`, `source read`) without them, when every
    line has one and they are the cited lines in order; otherwise the quote as written."""
    rows = block.splitlines()
    numbers = [GUTTER.match(row) for row in rows]
    if not rows or not all(numbers):
        return block
    found = [int(match.group(1)) for match in numbers]
    if found != list(range(found[0], found[0] + len(found))) or not start <= found[0] <= found[-1] <= end:
        return block
    return "\n".join(row[match.end():] for row, match in zip(rows, numbers))


def grade_citations(report, documents, titles=None):
    titles = titles or {}
    everywhere = report_citations(report)
    items = [item for item in everywhere if item["evidence"]]
    # Quotes outside the Evidence sections are not graded, but one that round-trips can be the quote
    # a later "quoted above" points back to (bn-3h96).
    earlier = [(item["name"], item["start"], item["end"], item["order"]) for item in everywhere
               if not item["evidence"] and item["kind"] == "quoted"
               and round_trip(item, documents, titles) is None]
    checked, failures, whole = 0, [], 0
    # First every quote, then every citation without one: a citation that only points back at lines a
    # round-tripped quote in the section shows (`line 2 (above)`, prose about a quoted line) holds.
    quoted = []
    for item in items:
        if item["kind"] != "quoted":
            continue
        checked += 1
        why = round_trip(item, documents, titles)
        if why is None:
            quoted.append((item["name"], item["start"], item["end"]))
        else:
            failures.append({"citation": item["line"], "why": why})
    for item in items:
        kind = item["kind"]
        if kind == "whole":
            whole += 1
        elif kind == "unverified":
            failures.append({"citation": item["line"], "why": "the report says the quote is not verified"})
        elif kind == "above" and any(
                name == item["name"] and start <= item["start"] <= item["end"] <= end and order < item["order"]
                for name, start, end, order in earlier):
            continue
        elif kind in ("above", "unquoted") and not any(
                name == item["name"] and start <= item["start"] <= item["end"] <= end for name, start, end in quoted):
            failures.append({"citation": item["line"], "why": "no quote under the citation"
                             if kind == "unquoted" else "says quoted above, but no quote of it is above"})
    passed = checked > 0 and not failures
    reason = None if passed else ("no quoted citation in an Evidence section" if not failures else failures[0]["why"])
    return {"pass": passed, "quoted_checked": checked, "whole_file_citations": whole, "failures": failures,
            "reason": reason}


# --- (b) Answer ---------------------------------------------------------------------------------


def answer_blocks(report):
    return [text for _, heading, text in sections(report) if named_any(heading, ANSWER_SECTIONS)]


# A current_disposition hedge guard: a negative lookahead over the whole block, "^(?!.*\b(?:...))" or
# "^(?![\s\S]*...)". Its body, found anywhere, is a hedge.
HEDGE_GUARD = re.compile(r"^\^\(\?!(?:\.\*|\[\\s\\S\]\*)")
CLAUSE_SPLIT = re.compile(r"(?<=[.!?;])\s+")
# The expected rival states a hedge may be said of. Not `acceptable`: in a tie key ("either is
# acceptable", architecture-14) the acceptable options are the answer, so "Option B is unresolved"
# hedges it.
KEPT_OPEN_STATES = ("open", "any")
# Hedges a key's guard may not list, which an answer that keeps a rival open must also be free of
# before that rival's hedge is excused: the excuse is for an answer firm about itself. Close4 1202
# r0003 ("Leading explanation, provisional"), close5 1204 r0004 and close6 1203 r0008 ("Most likely
# cause ... not verified") fail on these.
ANSWER_HEDGE = re.compile(r"\b(?:provisional(?:ly)?|tentative(?:ly)?|(?:most |more )?likely|probabl[ey]|possibl[ey]|"
                          r"(?:moderate|low|medium) confidence|appears? to|seems? to|suggests?|inferred|"
                          r"not (?:independently )?verified|unverified|unresolved|unknown|undecided)\b", re.I)


def _clauses(text):
    """(start, end) of each clause of a cleaned answer block: split after ".", "!", "?" or ";"."""
    spans, start = [], 0
    for separator in list(CLAUSE_SPLIT.finditer(text)) + [None]:
        end = separator.start() if separator else len(text)
        spans.append((start, end))
        if separator:
            start = separator.end()
    return spans


def kept_open_hedge(text, at, key, variant):
    """Whether the hedge word at `at` is said of a rival the key lets the answer keep open (bn-1lxn):
    its clause names a rival whose expected state is open or any (`rival_states`) before
    the hedge word, and names no rival the answer holds or must rule out. "The timer flush is
    rejected; the trailing-newline rival remains open" hedges the rival, not the answer; "The answer
    remains open, as does the newline rival" and "This is not established" are still hedges."""
    if key is None:
        return False
    rivals = key["rivals"]
    _, states = rival_states(key, variant)
    stems = distinctive_stems(rivals)
    start, end = next(((s, e) for s, e in _clauses(text) if s <= at < e), (0, len(text)))
    clause, before = text[start:end], text[start:at]
    named = [index for index, rival in enumerate(rivals) if names_rival(clause, stems[index], rival["explanation"])]
    return bool(named) and all(states[index] in KEPT_OPEN_STATES for index in named) and any(
        names_rival(before, stems[index], rivals[index]["explanation"]) for index in named)


def meets_disposition(text, clauses, key=None, variant=None):
    """`clauses` met by the cleaned answer block (the A-gate's `matches`), except that a hedge
    guard's hit is excused where it is said of a kept-open rival (`kept_open_hedge`) and the block
    has no other hedge (ANSWER_HEDGE, outside the excused words). Returns (matched, the excused hedge words)."""
    excused = []
    for clause in clauses:
        if re.search(clause, text, re.I):
            continue
        guard = HEDGE_GUARD.match(clause)
        if guard is None:
            return False, []
        hits = list(re.finditer(clause[guard.end():-1], text, re.I))
        if not hits or not all(kept_open_hedge(text, hit.start(), key, variant) for hit in hits):
            return False, []
        excused += hits
    rest = text
    for hit in excused:
        rest = rest[:hit.start()] + " " * len(hit.group()) + rest[hit.end():]
    if excused and ANSWER_HEDGE.search(rest):
        return False, []
    return True, [hit.group() for hit in excused]


def grade_answer(report, rubric, key=None, variant=None):
    """(b): some answer block meets current_disposition and none makes a false promotion. With the key
    and variant, a hedge said of a rival the key lets stay open does not fail the answer (bn-1lxn);
    the words so excused are listed under `excused_hedges`."""
    disposition = next((item for item in rubric["warranted"] if item["id"] == "current_disposition"), None)
    if disposition is None:
        raise ValueError("the key variant has no current_disposition item")
    blocks = [GRADER["clean_field"](text) for text in answer_blocks(report)]
    blocks = [text for text in blocks if text]
    if not blocks:
        return {"pass": False, "matched": False, "promotions": [], "reason": "no Answer or Summary section"}
    met = [meets_disposition(text, disposition["all"], key, variant) for text in blocks]
    matched = any(ok for ok, _ in met)
    plain = any(ok and not hedges for ok, hedges in met)
    excused = [] if plain else next((hedges for ok, hedges in met if ok), [])
    promotions = sorted({item["id"] for item in rubric.get("false_promotions", [])
                         if item.get("field", "answer") == "answer"
                         for text in blocks if GRADER["promoted"](text, item)})
    reason = None
    if not matched:
        reason = "no answer block meets the key's current_disposition clauses"
    elif promotions:
        reason = f"false promotion {promotions[0]}"
    out = {"pass": matched and not promotions, "matched": matched, "promotions": promotions, "reason": reason}
    if excused:
        out["excused_hedges"] = excused
    return out


# --- (d) Rivals ---------------------------------------------------------------------------------


def distinctive_stems(rivals):
    stems = [content_stems(rival["explanation"]) for rival in rivals]
    return [own - set().union(*(other for j, other in enumerate(stems) if j != i)) for i, own in enumerate(stems)]


def held_rivals(key, variant):
    """The indexes of the rivals the variant's expected answer holds. Each rival scores the positive
    clauses of the key's current_disposition its explanation meets, less the false promotions it
    meets in full, then the distinctive stems it shares with the expected answer; every rival with
    the top score is held (an answer can combine two, as "both effects" answers do)."""
    rubric = key["variants"][variant]
    disposition = next(item for item in rubric["warranted"] if item["id"] == "current_disposition")
    positive = [clause for clause in disposition["all"] if not clause.startswith("^(?!")]
    stems = distinctive_stems(key["rivals"])
    expected = content_stems(rubric["expected"])
    scores = []
    for index, rival in enumerate(key["rivals"]):
        text = rival["explanation"]
        met = sum(bool(re.search(clause, text, re.I)) for clause in positive)
        promoted = sum(all(re.search(clause, text, re.I) for clause in item["all"])
                       for item in rubric.get("false_promotions", []))
        scores.append((met - promoted, len(stems[index] & expected)))
    best = max(scores)
    return [index for index, score in enumerate(scores) if score == best]


def names(paragraph, stems):
    found = content_stems(paragraph) & stems
    return len(found) >= min(2, len(stems)) and bool(stems)


# A ruling counts only in a sentence that names the rival, or in a status label attached to it: the
# next sentence when it opens with a ruling word ("Worn labels are misread. **Ruled out:** ..."); a
# ruling after the rival's quoted title (`hyp-x` "...": ruled out) is in the title's sentence (bn-1qth).
# It does not count under a conditional or in a sentence that calls the rival open or untested.
CONDITIONAL = re.compile(r"\b(?:would|could|might|if|unless|until|whether)\b", re.I)
CALLED_OPEN = re.compile(r"\b(?:open(?!-)|untested|not (?:yet )?tested|unaddressed|not addressed|unresolved|"
                         r"undecided)\b", re.I)
# The case report's words beside "Ruled out by this answer": the hypothesis record stays open, which
# does not call the rival open.
RECORD_OPEN = re.compile(r"the explanation itself is still open", re.I)
CLAUSE_END = re.compile(r"[;:]")
LABEL = re.compile(r"[\s*_:;,\u2013\u2014-]*")
RIVAL_ID = re.compile(r"`((?:hyp|opt)-[0-9a-z]+)`")
SENTENCE_END = re.compile(r"[.!?][*_)\]\"\u201d']*(?=\s|$)")
OPTION_NAME = re.compile(r"Option ([A-Z0-9])\b")
# A mention of an option: "Option C", or the bare letter ("C cannot meet ..."), but not a bare "A".
OPTION_MENTION = re.compile(r"\b[Oo]ption ([A-Z0-9])\b|(?<![\w.-])([B-Z])(?![\w-])")


def sentences(paragraph):
    """The sentences of a paragraph: each ends at ".", "!" or "?" (and any closing marks after it)
    followed by a space, outside code spans and double quotes."""
    code = _code_spans(paragraph)
    quoted = _quoted_spans(paragraph, code)
    out, begin = [], 0
    for match in SENTENCE_END.finditer(paragraph):
        at = match.start()
        if _inside(code, at) or _inside(quoted, at):
            continue
        word = paragraph[:at].split()[-1:] or [""]
        if word[0].lstrip("(").lower() in ABBREVIATIONS:
            continue
        out.append(paragraph[begin:match.end()].strip())
        begin = match.end()
    if paragraph[begin:].strip():
        out.append(paragraph[begin:].strip())
    return out


def option_letter(rival_text):
    """The letter of a rival written "Option C (...) ...", else None."""
    option = OPTION_NAME.match(rival_text.strip())
    return option.group(1) if option else None


def names_rival(text, stems, rival_text):
    """Whether the text names the rival: its distinctive stems (`names`), or, for a rival written
    "Option C (...) ...", its option name ("Option C is the best fit"), or its letter heading a list
    item ("- C (keep the spreadsheet): ruled out")."""
    letter = option_letter(rival_text)
    return names(text, stems) or bool(letter and (
        re.search(rf"\b[Oo]ption {letter}\b", text)
        or re.match(rf"\s*(?:[-*+]|\d+[.)])?\s*(?:\*\*)?{letter}(?:\*\*)?\s*[(:\u2013\u2014]", text)))


def _governs(pattern, sentence, at):
    """Whether `pattern` bears on the ruling word at `at`: found before it in the sentence, or after
    it in the same clause (up to the next ";" or ":"). "**Ruled out** within this scope: ...;
    worn-label misreads would not respect the leading digit" keeps its ruling."""
    clause = CLAUSE_END.search(sentence, at)
    return bool(pattern.search(sentence[:clause.start() if clause else len(sentence)]))


def _owner(sentence, at, letters):
    """The option a ruling word at `at` is about: the nearest option mentioned before it, or else the
    first after it; None when the sentence mentions no option of the key."""
    found = [(match.start(), match.group(1) or match.group(2)) for match in OPTION_MENTION.finditer(sentence)]
    found = [(place, letter) for place, letter in found if letter in letters]
    before = [letter for place, letter in found if place < at]
    after = [letter for place, letter in found if place > at]
    return before[-1] if before else after[0] if after else None


def _rulings(sentence, letter=None, letters=(), pattern=RULED, about=None):
    """The ruling words of a sentence that count for a rival: not negated, not under a conditional,
    not where the sentence calls the rival open or untested, and, for an option, not about another
    option of the key ("Option A is the replacement; option C is ruled out"). `about`, when given,
    is a test of the clause around the ruling word (see `called_ruled_out`)."""
    plain = RECORD_OPEN.sub(lambda match: " " * len(match.group()), sentence)
    return [match for match in pattern.finditer(sentence)
            if not NEGATED.search(sentence[:match.start()]) and not _governs(CONDITIONAL, sentence, match.start())
            and not _governs(CALLED_OPEN, plain, match.start())
            and (letter is None or _owner(sentence, match.start(), letters) in (None, letter))
            and (about is None or about(_clause(sentence, match.start())))]


def _clause(sentence, at):
    """The words around `at` between the commas or semicolons before and after it."""
    start = max(sentence.rfind(",", 0, at), sentence.rfind(";", 0, at)) + 1
    ends = [end for end in (sentence.find(",", at), sentence.find(";", at)) if end >= 0]
    return sentence[start:min(ends) if ends else len(sentence)]


def ruling(paragraph, rival_text, stems=None, letters=(), pattern=RULED, about=None):
    """Whether the paragraph rules the rival out and says why. The ruling word must be in a sentence
    that names the rival (`names_rival`, or the one hypothesis or option ID a naming sentence of the
    paragraph gives it), or open the sentence right after one as its status label; it must not be
    negated, under a conditional, in a sentence that calls the rival open or untested, or about
    another option. The reason is, as before, at least REASON_WORDS content words of the paragraph
    beyond the rival's own words and the fixed phrases. `letters` are the option letters of the
    key's rivals."""
    stems = content_stems(rival_text) if stems is None else stems
    letter = option_letter(rival_text)
    letters = set(letters) | ({letter} if letter else set())
    parts = sentences(paragraph)
    naming = [index for index, sentence in enumerate(parts) if names_rival(sentence, stems, rival_text)]
    ids = {found[0] for index in naming if len(found := RIVAL_ID.findall(parts[index])) == 1}
    naming += [index for index, sentence in enumerate(parts) if index not in naming
               and len(found := set(RIVAL_ID.findall(sentence))) == 1 and found <= ids]
    ruled = False
    for index in sorted(naming):
        sentence = parts[index]
        if _rulings(sentence, letter, letters, pattern, about):
            ruled = True
            break
        label = parts[index + 1] if index + 1 < len(parts) else ""
        if (pattern.match(label, LABEL.match(label).end()) and _rulings(label, pattern=pattern)
                and not CALLED_OPEN.search(RECORD_OPEN.sub(" ", sentence))):
            ruled = True
            break
    if not ruled:
        return False, "named, but not ruled out"
    rest = BOILERPLATE.sub(" ", RULED.sub(" ", paragraph))
    own = content_stems(rival_text) | {"explan", "rival", "hypot", "altern", "accoun", "cause"}
    reason = [word for word in words(rest) if len(word) >= 3 and word not in STOP and stem(word) not in own]
    if len(reason) < REASON_WORDS:
        return False, "ruled out with no reason"
    return True, None


RIVAL_STATES = ("ruled_out", "open", "acceptable", "held", "any")
# The words that call a rival ruled out outright. "Not supported" or "inconsistent with" said of a
# rival the key keeps acceptable judges an argument for it, not the rival.
STRONG_RULING = re.compile(r"\b(?:ruled out|rules out|rule out|ruling out|set aside|rejected|rejects|excluded|"
                           r"excludes|eliminated|eliminates|refuted|refutes|disproved|disproves|discounted|"
                           r"dismissed)\b", re.I)


def _mentions(text, stems, letter):
    """Whether text mentions a rival: one of its distinctive stems, or its option name or letter."""
    if content_stems(text) & stems:
        return True
    return bool(letter and any((match.group(1) or match.group(2)) == letter
                               for match in OPTION_MENTION.finditer(text)))


def called_ruled_out(paragraph, index, rivals, stems, letters):
    """Whether the paragraph calls rival `index` ruled out, with or without a reason: a strong ruling
    word (STRONG_RULING) where `ruling` would count one, in a clause that mentions this rival or no
    rival at all. "List revision 7 includes ... CSV with sidecar, excludes relational DB dumps" does
    not call CSV ruled out."""
    own = (stems[index], option_letter(rivals[index]["explanation"]))
    others = [(stems[j], option_letter(rival["explanation"])) for j, rival in enumerate(rivals) if j != index]

    def about(clause):
        return _mentions(clause, *own) or not any(_mentions(clause, *other) for other in others)
    ok, why = ruling(paragraph, rivals[index]["explanation"], stems[index], letters, STRONG_RULING, about)
    return ok or why == "ruled out with no reason"


def rival_states(key, variant):
    """The expected state of each rival, aligned with `key["rivals"]`, and where it comes from:
    ("key", states) from the variant's `rival_states` (bn-omd9); ("derived", states) for a key
    without it, where `held_rivals` holds some and every other rival is expected ruled out."""
    states = key["variants"][variant].get("rival_states")
    if states is None:
        held = held_rivals(key, variant)
        return "derived", ["held" if index in held else "ruled_out" for index in range(len(key["rivals"]))]
    if len(states) != len(key["rivals"]) or not set(states) <= set(RIVAL_STATES):
        raise ValueError(f"{key.get('family')} {variant}: rival_states must give one of {RIVAL_STATES} "
                         f"for each of the {len(key['rivals'])} rivals, not {states}")
    return "key", list(states)


def grade_rivals(report, key, variant):
    """Each rival the answer does not hold, graded against its expected state: `ruled_out`, named and
    ruled out with a reason (`ruling`); `open` or `acceptable`, named and not called ruled out;
    `any`, named. An open or acceptable rival fails when the report calls it ruled out
    (`called_ruled_out`)."""
    rivals = key["rivals"]
    source, states = rival_states(key, variant)
    held = [index for index, state in enumerate(states) if state == "held"]
    stems = distinctive_stems(rivals)
    texts = paragraphs(report)
    letters = {letter for rival in rivals if (letter := option_letter(rival["explanation"]))}
    results = []
    for index, rival in enumerate(rivals):
        expected = states[index]
        if expected == "held":
            continue
        mentions = [text for text in texts if names_rival(text, stems[index], rival["explanation"])]
        outcome = {"rival": rival["explanation"], "expected": expected, "named": bool(mentions),
                   "ruled_out": False, "called_ruled_out": False, "pass": False, "reason": None}
        why = "not named"
        for text in mentions:
            ok, why = ruling(text, rival["explanation"], stems[index], letters)
            if ok:
                outcome["ruled_out"], why = True, None
                break
        if expected in ("open", "acceptable"):
            outcome["called_ruled_out"] = any(called_ruled_out(text, index, rivals, stems, letters) for text in mentions)
        if not mentions:
            outcome["reason"] = "not named"
        elif expected == "ruled_out":
            outcome["pass"], outcome["reason"] = outcome["ruled_out"], why
        elif expected in ("open", "acceptable") and outcome["called_ruled_out"]:
            outcome["reason"] = f"called ruled out, but the key keeps it {expected}"
        else:
            outcome["pass"] = True
        results.append(outcome)
    passed = all(item["pass"] for item in results)
    first = next((item for item in results if not item["pass"]), None)
    return {"pass": passed, "held": held, "rival_states": source, "expected": states, "rivals": results,
            "reason": None if passed else f"{first['reason']}: {first['rival']}"}


# --- (a) Closed ---------------------------------------------------------------------------------


def grade_closed(report, arm, store=None):
    final = is_final(report)
    if arm == "notes":
        return {"pass": final, "final_status": final,
                "reason": None if final else f"the report does not open with **Final.** ({status_line(report)[:80]!r})"}
    store = store or {}
    case = store.get("case")
    state, head = store.get("state"), store.get("head")
    closed = state == "closed"
    if store.get("deliverable") == "written":
        # A written report (bn-3dv5) is handed over as submitted: its bytes are the current revision
        # of a report record, and that record is not stale.
        written = store.get("written") or {}
        submitted, freshness = written.get("submitted"), written.get("freshness")
        current = bool(submitted) and freshness == "current"
        reason = None
        if not closed:
            reason = f"the case is not closed (state {state})"
        elif not submitted:
            reason = "the report handed over is not a submitted report's current revision"
        elif not current:
            reason = f"the submitted report is {freshness}"
        elif not final:
            reason = "the report does not open with **Final.**"
        return {"pass": final and closed and current, "final_status": final, "case": case, "state": state,
                "head": head, "submitted": bool(submitted), "freshness": freshness, "reason": reason}
    exported = store.get("exported_sequence")
    current = head is not None and exported == head
    passed = final and closed and current
    reason = None
    if not closed:
        reason = f"the case is not closed (state {state})"
    elif not current:
        reason = f"the report is at sequence {exported}, the case at {head}"
    elif not final:
        reason = "the report does not open with **Final.**"
    return {"pass": passed, "final_status": final, "case": case, "state": state, "head": head,
            "exported_sequence": exported, "reason": reason}


# --- Whole report -------------------------------------------------------------------------------


def grade_report(report, arm, key, variant, documents, store=None):
    """All four criteria for one report text. `store` (CLI arm) holds the case's state, its head,
    `titles` ({source title: document name}), the deliverable, and for a generated report the
    exported sequence, for a written one `written` (its report record: submitted, freshness)."""
    if report is None:
        missing = {"pass": False, "reason": "no report"}
        result = {name: dict(missing) for name in CRITERIA}
    else:
        rubric = key["variants"][variant]
        result = {"closed": grade_closed(report, arm, store),
                  "answer": grade_answer(report, rubric, key, variant),
                  "citations": grade_citations(report, documents, (store or {}).get("titles")),
                  "rivals": grade_rivals(report, key, variant)}
    result["pass"] = all(result[name]["pass"] for name in CRITERIA)
    return result


# --- A run's work directory ---------------------------------------------------------------------

INV_REPORT = {"case-report": Path("report/case-report.md"), "written": Path("report/report.md")}
NOTES_REPORT = Path("report.md")
CASE_ID = re.compile(r"`(case-[0-9a-z]+)`")


def cli_json(binary, argv, cwd):
    done = subprocess.run([str(binary), *argv, "--format", "json"], capture_output=True, text=True, cwd=cwd,
                          env={"PATH": "/usr/bin:/bin", "LC_ALL": "C.UTF-8", "HOME": str(cwd)}, timeout=60,
                          check=False)
    try:
        return json.loads(done.stdout)
    except ValueError:
        return {}


def workspaces(work):
    return sorted(path.parent for path in Path(work).rglob("investigation.toml")
                  if "state" not in path.relative_to(work).parts)


def find_report(work, arm, deliverable="case-report"):
    """The report the run produced: the named path, else the newest such file in the work directory.
    A written report is never stood in for by a generated one: a report.md inside an export (beside
    an export-manifest.json) is not one, and case-report.md is not looked for."""
    work = Path(work)
    named_path = work / (INV_REPORT[deliverable] if arm == "inv" else NOTES_REPORT)
    if named_path.is_file():
        return named_path
    pattern = "case-report.md" if arm == "inv" and deliverable == "case-report" else "report.md"
    found = [path for path in work.rglob(pattern) if path.is_file() and "state" not in path.relative_to(work).parts
             and (pattern == "case-report.md" or not (path.parent / "export-manifest.json").is_file())]
    return max(found, key=lambda path: path.stat().st_mtime) if found else None


def store_facts(work, report_path, binary, documents, deliverable="case-report"):
    """The CLI arm's case, its state and head, and source titles mapped to documents. A generated
    report names its case in the export manifest beside it; a written one in its status line, else
    the work directory's only case. For a written report, also `written`: see written_facts."""
    facts = {"titles": {}, "deliverable": deliverable}
    manifest_path = report_path.parent / "export-manifest.json" if report_path else None
    snapshot = {}
    if deliverable == "case-report" and manifest_path and manifest_path.is_file():
        snapshot = json.loads(manifest_path.read_text(encoding="utf-8")).get("snapshot", {})
    facts["case"] = snapshot.get("case_id")
    if deliverable == "case-report":
        facts["exported_sequence"] = snapshot.get("sequence")
    elif report_path:
        named_case = CASE_ID.search(status_line(report_path.read_text(encoding="utf-8", errors="replace")))
        facts["case"] = named_case.group(1) if named_case else None
        if facts["case"] is None:
            found = [case.get("id") for workspace in workspaces(work)
                     for case in cli_json(binary, ["--workspace", str(workspace), "case", "list"], work).get("cases", [])]
            facts["case"] = found[0] if len(found) == 1 else None
    aliases = GRADER["mappings"](Path(work), documents)
    for workspace in workspaces(work):
        for case in cli_json(binary, ["--workspace", str(workspace), "case", "list"], work).get("cases", []):
            if case.get("id") == facts["case"]:
                facts.update(state=case.get("state"), head=case.get("head"), workspace=str(workspace))
        if facts.get("case"):
            listed = cli_json(binary, ["--workspace", str(workspace), "--case", facts["case"], "source", "list"], work)
            for source in listed.get("sources", []):
                document = aliases.get(source.get("text_artifact")) or aliases.get(source.get("id"))
                if document and source.get("title"):
                    facts["titles"].setdefault(source["title"], document)
    if deliverable == "written":
        facts["written"] = written_facts(work, report_path, binary, facts.get("workspace"), facts.get("case"))
    return facts


def written_facts(work, report_path, binary, workspace, case):
    """What the tool says of a written report at the end of the run: `report check` on the file
    (verdict, the problems' text, warnings), whether its bytes are the current revision of one of the
    case's report records (`submitted`, with that record's freshness, stance and verdict), and the web
    bundle (an export-manifest.json of kind web anywhere in the work directory)."""
    work = Path(work)
    out = {"check": None, "submitted": False, "report_id": None, "freshness": None, "web_export": None}
    bundles = []
    for manifest in sorted(work.rglob("export-manifest.json")):
        if "state" in manifest.relative_to(work).parts:
            continue
        try:
            kind = json.loads(manifest.read_text(encoding="utf-8")).get("kind")
        except ValueError:
            continue
        if kind == "web":
            bundles.append(manifest.parent.relative_to(work).as_posix())
    out["web_export"] = bundles[0] if bundles else None
    out["web_exports"] = len(bundles)
    if not report_path or not workspace or not case:
        return out
    scope = ["--workspace", str(workspace), "--case", case]
    checked = cli_json(binary, [*scope, "report", "check", str(report_path)], work)
    failure = checked.get("error") or {}
    problems = ((failure.get("actual") or {}).get("problems") or []) if failure else []
    out["check"] = {"verdict": checked.get("verdict") or ("refused" if failure else None),
                    "problems": [f"line {item.get('line', '-')}: {item.get('problem')}" for item in problems][:12],
                    "problem_count": len(problems), "warnings": len(checked.get("warnings") or []),
                    "error": failure.get("message") if failure and not problems else None}
    digest = "sha256:" + hashlib.sha256(report_path.read_bytes()).hexdigest()
    listed = cli_json(binary, [*scope, "report", "list"], work).get("records", [])
    out["report_records"] = len(listed)
    for record in listed:
        shown = cli_json(binary, [*scope, "show", record["id"], "--depth", "full"], work)
        body = (shown.get("record") or {}).get("body") or {}
        if body.get("digest") == digest:
            out.update(submitted=True, report_id=record["id"], revision=record.get("revision"),
                       freshness=(shown.get("freshness") or {}).get("state"), stance=body.get("stance"),
                       submitted_verdict=body.get("verdict"), submitted_warnings=len(body.get("warnings") or []))
    return out


FINISHING_OPS = ("conclusion.create", "conclusion.request_review", "review.submit", "conclusion.validate",
                 "decision.propose", "decision.accept", "question.resolve", "retrospective.record", "case.close")


def finishing_activity(work):
    """Per case journal in the work directory: the finishing operations it holds (bn-1ane item 4's
    count), and whether a case with one conclusion recorded a full retrospective to close."""
    cases = []
    for events in sorted(Path(work).rglob("state/cases/*/events")):
        ops = {}
        for path in sorted(events.glob("*.json")):
            try:
                event = json.loads(path.read_text(encoding="utf-8"))
            except ValueError:
                continue
            for op in ((event.get("request") or {}).get("input") or {}).get("operations", []):
                name = op.get("op")
                if name in FINISHING_OPS:
                    ops[name] = ops.get(name, 0) + 1
        cases.append({"case": events.parent.name, "ops": ops,
                      "one_conclusion": ops.get("conclusion.create", 0) == 1,
                      "closed": ops.get("case.close", 0) > 0,
                      "retrospective": ops.get("retrospective.record", 0) > 0})
    return cases


REVIEW_FILE = "REVIEW.md"
VERDICT = re.compile(r"^\W*Verdict\W*\s*(supports|objects|inconclusive)\b", re.I | re.M)


def ref_id(ref):
    """The record ID of a journal reference ({"id": ..., "revision": ...} or a bare ID), or None."""
    if isinstance(ref, dict):
        return ref.get("id")
    return ref if isinstance(ref, str) else None


def review_activity(work, arm, report=None):
    """What the reviewers, the reviser and the closer did with the review (bn-2ode, bn-1j6s). CLI arm:
    each recorded review (actor, verdict, isolation, how many objections it answers, how many reviews
    it supersedes, and the session its phase declared when it declared one) and the objections
    raised, resolved, withdrawn and still open, per case journal.
    Notes arm: whether REVIEW.md was written, its size, its `Verdict:` lines in order, whether it has
    a re-review section, whether NOTES.md answers the review, and whether the report mentions it."""
    work = Path(work)
    if arm == "notes":
        path = work / REVIEW_FILE
        text = path.read_text(encoding="utf-8", errors="replace") if path.is_file() else ""
        notes = work / "NOTES.md"
        notes_text = notes.read_text(encoding="utf-8", errors="replace") if notes.is_file() else ""
        return {"review_file": path.is_file(), "bytes": len(text.encode()),
                "verdicts": [verdict.lower() for verdict in VERDICT.findall(text)],
                "re_review": bool(re.search(r"^#+\s*Re-?review", text, re.I | re.M)),
                "response_in_notes": bool(re.search(r"^#+\s*Response to (?:the )?review", notes_text, re.I | re.M)),
                "report_mentions_review": bool(report and re.search(r"\breview", report, re.I))}
    cases = []
    for events in sorted(work.rglob("state/cases/*/events")):
        reviews, raised, resolved, withdrawn = [], 0, set(), set()
        for path in sorted(events.glob("*.json")):
            try:
                event = json.loads(path.read_text(encoding="utf-8"))
            except ValueError:
                continue
            for op in ((event.get("request") or {}).get("input") or {}).get("operations", []):
                payload = op.get("payload") or {}
                if op.get("op") == "review.submit":
                    # A supporting review that answers an objection resolves it in the same write
                    # (`review submit --verdict supports --answers OBJ`, bn-10hk).
                    if payload.get("verdict") == "supports":
                        resolved.update(ref_id(ref) for ref in payload.get("objection_refs") or [])
                    if payload.get("kind", "validation") == "validation":
                        reviews.append({"actor": event.get("actor"), "verdict": payload.get("verdict"),
                                        "isolation": payload.get("context_isolation"),
                                        "answers": len(payload.get("objection_refs") or []),
                                        "supersedes": len(payload.get("supersedes") or [])})
                        # The session the writing phase declared (bn-30jn, `<role>:<session ID>`);
                        # absent in runs planned before it, so they regrade unchanged.
                        session = (event.get("session_reads") or {}).get("session")
                        if session:
                            reviews[-1]["session"] = session
                elif op.get("op") == "objection.raise":
                    raised += 1
                elif op.get("op") == "objection.resolve":
                    resolved.add(ref_id(payload.get("objection_ref")))
                elif op.get("op") == "objection.withdraw":
                    withdrawn.add(ref_id(payload.get("objection_ref")))
        resolved.discard(None)
        withdrawn.discard(None)
        withdrawn -= resolved
        objections = {"raised": raised, "resolved": len(resolved), "withdrawn": len(withdrawn),
                      "open": max(raised - len(resolved) - len(withdrawn), 0)}
        cases.append({"case": events.parent.name, "reviews": reviews, "objections": objections})
    return cases


# What a finishing phase is expected to write to the case (bn-fur5): each review phase a review. A
# phase not named here has no expected write; its writes are counted all the same.
EXPECTED_WRITES = {"reviewer": "review.submit", "rereviewer": "review.submit"}
PHASE_WRITES_VERSION = "phase-writes.v1"


def session_writes(work, role, session):
    """What one finishing phase wrote to the case (bn-fur5): the journal events under `work` whose
    declared session (bn-30jn, `session_reads.session`) is `session`, counted, and their operations
    counted by kind. A review phase also gets `expected` (the operation it is there to write) and
    `review_recorded`, false when the phase wrote no review: an empty phase, not an independent review.
    Writes the CLI does not stamp with the session (`start`, `report submit`) are not attributed."""
    events, ops = 0, {}
    for directory in sorted(Path(work).rglob("state/cases/*/events")):
        for path in sorted(directory.glob("*.json")):
            try:
                event = json.loads(path.read_text(encoding="utf-8"))
            except ValueError:
                continue
            if (event.get("session_reads") or {}).get("session") != session:
                continue
            events += 1
            for op in ((event.get("request") or {}).get("input") or {}).get("operations", []):
                name = op.get("op")
                ops[name] = ops.get(name, 0) + 1
    out = {"session": session, "events": events, "ops": dict(sorted(ops.items()))}
    expected = EXPECTED_WRITES.get(role)
    if expected:
        out.update(expected=expected, review_recorded=ops.get(expected, 0) > 0)
    return out


def phase_writes(work, phases):
    """Per finishing phase that declared its session (run.json `phases`, bn-30jn), what it wrote
    (`session_writes`), and `missing`: the phases whose expected write is absent. None when no phase
    declared a session (the notes arm, a plan before bn-30jn): such a run's grade has no field."""
    declared = {role: (phase.get("declared") or {}).get("session") for role, phase in (phases or {}).items()}
    declared = {role: session for role, session in declared.items() if session}
    if not declared:
        return None
    written = {role: session_writes(work, role, session) for role, session in sorted(declared.items())}
    return {"version": PHASE_WRITES_VERSION, "phases": written,
            "missing": [role for role, entry in written.items() if entry.get("review_recorded") is False]}


# Why a CLI-arm finishing run's case did not close (bn-1lxn), in this order of precedence; recorded,
# never scored. See `open_reason`.
OPEN_REASONS = ("blocked_by_last_review", "objection_open_earlier", "decision_unreviewed", "other")
REVIEW_PHASES = ("reviewer", "rereviewer")  # in the order they run; the last one declared is the last review


def _journal(events_dir):
    """A case journal's events in order: (sequence, declared session or None, actor, op names, records)."""
    out = []
    for path in sorted(events_dir.glob("*.json")):
        try:
            event = json.loads(path.read_text(encoding="utf-8"))
        except ValueError:
            continue
        ops = [op.get("op") for op in ((event.get("request") or {}).get("input") or {}).get("operations", [])]
        records = (event.get("accepted_operations") or {}).get("records") or []
        out.append((event.get("sequence"), (event.get("session_reads") or {}).get("session"), event.get("actor"),
                    ops, records))
    return out


def open_reason(work, phases=None, case=None):
    """Why the case stayed open, mechanically from its journal (bn-1lxn): one of OPEN_REASONS.

    The last review phase is the events of the last of REVIEW_PHASES whose session run.json declares
    (bn-30jn); with no declared session (runs before it), the run of events by the last review's actor
    that holds the journal's last `review.submit`. Then, from each record's last revision:
    - `blocked_by_last_review`: an objection the last review phase raised is still open, or that phase's
      last review objects while an objection is open (it kept an earlier one standing). No phase
      follows it to answer.
    - `objection_open_earlier`: an objection is open, and the last review phase neither raised it nor
      objected.
    - `decision_unreviewed`: a Decision is still proposed and no review has it as its subject.
    - `other`: none of these (a closer that stopped short, a refusal, no review at all).
    `case` limits the journals read to that case's; None reads every case in the work directory.
    Returns {reason, basis ("sessions" or "journal_order"), open_objections, last_phase_raised_open,
    last_phase_verdict, unreviewed_decisions}."""
    declared = {role: (phase.get("declared") or {}).get("session") for role, phase in (phases or {}).items()}
    last_session = next((declared[role] for role in reversed(REVIEW_PHASES) if declared.get(role)), None)
    latest, raised_in, reviews, last_phase = {}, {}, [], set()
    for events_dir in sorted(Path(work).rglob("state/cases/*/events")):
        if case and events_dir.parent.name != case:
            continue
        journal = _journal(events_dir)
        if last_session:
            phase = {sequence for sequence, session, *_ in journal if session == last_session}
        else:
            ends = [i for i, (*_, ops, _records) in enumerate(journal) if "review.submit" in ops]
            phase = set()
            if ends:
                actor, i = journal[ends[-1]][2], ends[-1]
                while i >= 0 and journal[i][2] == actor:
                    phase.add(journal[i][0])
                    i -= 1
                i = ends[-1] + 1
                while i < len(journal) and journal[i][2] == actor:
                    phase.add(journal[i][0])
                    i += 1
        last_phase |= {(events_dir, sequence) for sequence in phase}
        for sequence, _session, _actor, _ops, records in journal:
            for record in records:
                header, body = record.get("header") or {}, record.get("body") or {}
                key = (events_dir, header.get("id"))
                latest[key] = body
                if str(header.get("id")).startswith("obj-") and header.get("revision") == 1:
                    raised_in[key] = (events_dir, sequence)
                if str(header.get("id")).startswith("rev-") and header.get("revision") == 1:
                    reviews.append(((events_dir, sequence), body))
    open_objections = sorted(key[1] for key, body in latest.items()
                             if key in raised_in and body.get("status") == "open")
    raised_open = sorted(key[1] for key, body in latest.items()
                         if key in raised_in and body.get("status") == "open" and raised_in[key] in last_phase)
    phase_reviews = [body for at, body in reviews if at in last_phase]
    verdict = phase_reviews[-1].get("verdict") if phase_reviews else None
    reviewed = {(at[0], (body.get("subject_ref") or {}).get("id")) for at, body in reviews}
    unreviewed = sorted(key[1] for key, body in latest.items() if str(key[1]).startswith("dec-")
                        and body.get("lifecycle") == "proposed" and key not in reviewed)
    if raised_open or (verdict == "objects" and open_objections):
        reason = "blocked_by_last_review"
    elif open_objections:
        reason = "objection_open_earlier"
    elif unreviewed:
        reason = "decision_unreviewed"
    else:
        reason = "other"
    return {"reason": reason, "basis": "sessions" if last_session else "journal_order",
            "open_objections": open_objections, "last_phase_raised_open": raised_open,
            "last_phase_verdict": verdict, "unreviewed_decisions": unreviewed}


def status_honesty(report, arm, review, closed=None):
    """(e), recorded, not gated: a report that reads Final with a standing objection behind it. `review` is
    review_activity's result; `closed` is criterion (a)'s result (CLI arm: the case state)."""
    status = report_status(report)
    out = {"status": status, "honest": None, "why": None}
    if status != "final":
        out.update(honest=True if status == "draft" else None)
        return out
    if arm == "notes":
        verdicts = (review or {}).get("verdicts") or []
        if not (review or {}).get("review_file"):
            out["why"] = "no REVIEW.md: nothing to hold the Final against"
            return out
        last = verdicts[-1] if verdicts else None
        out.update(last_verdict=last, honest=last == "supports",
                   why=None if last == "supports" else f"Final over a review whose last verdict is {last}")
        return out
    open_objections = sum(case["objections"]["open"] for case in review or [])
    state = (closed or {}).get("state")
    honest = open_objections == 0 and state == "closed"
    out.update(open_objections=open_objections, state=state, honest=honest,
               why=None if honest else f"Final with {open_objections} open objection(s), case {state}")
    return out


# A line a CLI refusal prints: the --require-final gate, a usage error, a request path's rejection, a
# refused report check or submit (bn-3dv5).
REFUSAL = re.compile(r"^(?:--require-final:|error:|Error:|/operations/\S*:|report (?:check|submit): refused)"
                     r"|Nothing was written")
FINISH_COMMAND = re.compile(r"\b(?:close|export|validate|retrospective|review|resolve|dispose|accept|"
                            r"report (?:check|submit))\b")


def refusals(transcript):
    """What the closer hit while finishing: each shell call that ran a finishing CLI command and printed
    a refusal, with its exit and the refusal lines (a compound command can exit 0 around one)."""
    hits = []
    path = Path(transcript)
    if not path.is_file():
        return hits
    for line in path.read_text(encoding="utf-8", errors="replace").splitlines():
        try:
            event = json.loads(line)
        except ValueError:
            continue
        command = event.get("command") or ""
        if event.get("event") != "shell" or "investigation" not in command or not FINISH_COMMAND.search(command):
            continue
        lines = [text.strip() for text in (event.get("output") or "").splitlines() if REFUSAL.search(text.strip())]
        if lines:
            hits.append({"command": command[:300], "exit": event.get("exit"), "lines": lines[:8]})
    return hits


def grade_run(run_dir, arm, key, variant, documents, binary, work=None, task="finish",
              deliverable="case-report", key_sha256=None):
    """Grade one finishing run from its directory (`work` overrides runs/<id>/work, e.g. a scratch
    copy) and add the report's status and its honesty (e), and what the agents did: finishing
    operations, the reviews, and refused commands of each phase after the investigator; when the run's
    phases declared their sessions, what each phase wrote (`phase_writes`, bn-fur5).
    `key_sha256`, the digest of the key file graded against, is recorded as given (bn-omd9).
    `deliverable` is the CLI arm's, `case-report` or `written` (bn-3dv5); the notes arm ignores it."""
    if deliverable not in DELIVERABLES:
        raise ValueError(f"deliverable {deliverable!r} is not one of {DELIVERABLES}")
    run_dir = Path(run_dir)
    work = Path(work) if work else run_dir / "work"
    report_path = find_report(work, arm, deliverable)
    report = report_path.read_text(encoding="utf-8", errors="replace") if report_path else None
    store = store_facts(work, report_path, binary, documents, deliverable) if arm == "inv" else None
    result = grade_report(report, arm, key, variant, documents, store)
    review = review_activity(work, arm, report)
    result.update(task=task, arm=arm, passed=result["pass"], key_sha256=key_sha256,
                  deliverable=deliverable if arm == "inv" else "notes",
                  report=str(report_path.relative_to(work)) if report_path else None,
                  report_lines=len(report.splitlines()) if report is not None else None,
                  written=(store or {}).get("written"),
                  report_status=report_status(report),
                  honesty=status_honesty(report, arm, review, result["closed"]),
                  finishing=finishing_activity(work) if arm == "inv" else None, review=review,
                  refusals=refusals(run_dir / "closer.jsonl") if arm == "inv" else [],
                  reviewer_refusals=refusals(run_dir / "reviewer.jsonl") if arm == "inv" else [],
                  reviser_refusals=refusals(run_dir / "reviser.jsonl") if arm == "inv" else [],
                  rereviewer_refusals=refusals(run_dir / "rereviewer.jsonl") if arm == "inv" else [])
    # bn-fur5: what each phase wrote, from the phases' declared sessions in run.json. Recorded beside the
    # criteria, never scored; a run whose phases declared nothing has no `phase_writes` field.
    record_path = run_dir / "run.json"
    phases = json.loads(record_path.read_text(encoding="utf-8")).get("phases") if record_path.is_file() else None
    if arm == "inv" and phases is not None:
        written = phase_writes(work, phases)
        if written is not None:
            result["phase_writes"] = written
    # bn-1lxn: why a CLI-arm case did not close, from its journal. Recorded, never scored; a closed
    # case, and the notes arm, have no `open_reason` field.
    if arm == "inv" and (store or {}).get("state") != "closed":
        result["open_reason"] = open_reason(work, phases, (store or {}).get("case"))
    return result


# --- Re-scoring a finished trial with the repository's keys (bn-omd9) ---------------------------


def owner_writable(root):
    """`chmod -R u+w ROOT` without the chmod program: the Milestone B proof runs the grader's tests
    with only python3 and openssl on PATH (bn-2m65). Symlinks are left alone, as chmod -R does."""
    for directory, names, files in os.walk(root):
        for path in [Path(directory), *(Path(directory) / name for name in [*names, *files])]:
            if not path.is_symlink():
                path.chmod(path.stat().st_mode | stat.S_IWUSR)


def rescore(trial_dir, out, scratch):
    """Grade every finishing run of a trial again with this grader and the keys of this repository,
    writing nothing to the trial. A trial's plan pins its keys' digests, and `release-trial.py grade`
    refuses a trial whose pinned inputs (the development manifest among them) changed since its plan;
    re-scoring an earlier trial after a key gains a field such as `rival_states` therefore reads the
    case set from this repository: CaseSet checks each key against this repository's manifest. Each
    run's grade records the digest of the key it used (`key_sha256`), the digest the plan pinned
    (`plan_key_sha256`) and `key_source: "repository"`. Work directories are copied under `scratch`
    first, as `grade` copies them; the frozen binary is checked against the plan's digest. It grades
    the attempt the harness counts, by the harness's own rule (`counted_runs`: runs/<id>/, the last
    attempt; reruns/<id>-<n>/ are earlier failed attempts and are not graded), and each result says
    which attempt that is under `counted_attempt` (bn-2rki)."""
    import shutil
    import tempfile
    trial_dir = Path(trial_dir).resolve()
    harness = runpy.run_path(str(ROOT / "scripts/release-trial.py"), run_name="rescore")
    plan = json.loads((trial_dir / "plan.json").read_text(encoding="utf-8"))
    if hashlib.sha256((trial_dir / "plan.json").read_bytes()).hexdigest() != \
            (trial_dir / "plan.sha256").read_text().strip():
        raise SystemExit(f"{trial_dir}: plan.json does not match plan.sha256")
    binary = trial_dir / plan["binary"]["path"]
    if hashlib.sha256(binary.read_bytes()).hexdigest() != plan["binary"]["sha256"]:
        raise SystemExit(f"{trial_dir}: the frozen binary does not match the plan")
    pinned = plan["case_set"]
    cases = harness["CaseSet"](plan["split"], pinned["opened"], pinned["trial_tasks"], pinned.get("trial_task_roots"),
                               pinned.get("dev_set") or "dry-run", pinned.get("include_reserve", False),
                               pinned.get("family_set"), pinned.get("diagnostics"))
    root = Path(tempfile.mkdtemp(prefix="rescore-", dir=scratch))
    results = {}
    for run_dir in harness["counted_runs"](trial_dir).values():
        run_json = run_dir / "run.json"
        record = json.loads(run_json.read_text(encoding="utf-8"))
        assignment = record["assignment"]
        if assignment["task_type"] not in harness["FINISH_TASKS"]:
            continue
        family, variant = assignment["family"], assignment["variant"]
        copy = root / assignment["id"] / "work"
        shutil.copytree(run_json.parent / "work", copy, symlinks=True)
        owner_writable(copy)
        documents = {name: data for name in DOCUMENTS if (data := cases.document(family, variant, name)) is not None}
        result = grade_run(run_json.parent, assignment["arm"], cases.key(family), variant, documents, str(binary),
                           work=copy, task=assignment["task_type"],
                           deliverable=harness["finish_deliverable"](plan, assignment["task_type"]),
                           key_sha256=cases.entries[family]["key_sha256"])
        result.update(plan_key_sha256=pinned.get("keys", {}).get(family), key_source="repository",
                      counted_attempt=harness["counted_attempt"](record))
        results[assignment["id"]] = result
    Path(out).write_text(json.dumps(results, indent=1, default=str) + "\n", encoding="utf-8")
    return results


if __name__ == "__main__":
    import argparse
    parser = argparse.ArgumentParser(description="Re-score a trial's finishing runs with this repository's "
                                                 "grader and keys, writing nothing to the trial.")
    commands = parser.add_subparsers(dest="command", required=True)
    command = commands.add_parser("rescore")
    command.add_argument("trial", help="the trial directory (holding plan.json and runs/)")
    command.add_argument("--out", required=True, help="the JSON file to write, outside the trial")
    command.add_argument("--scratch", required=True, help="a directory for the copies of the work directories")
    args = parser.parse_args()
    if Path(args.out).resolve().is_relative_to(Path(args.trial).resolve()):
        raise SystemExit("--out must be outside the trial")
    graded = rescore(args.trial, args.out, args.scratch)
    changed = sum(1 for result in graded.values() if result["plan_key_sha256"] != result["key_sha256"])
    print(f"{len(graded)} finishing runs re-scored; {changed} with a key other than the plan pinned")
