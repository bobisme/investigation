"""Deterministic grading and blinding for the development traceability trial."""

from dataclasses import dataclass, field
import hashlib
from pathlib import Path
import re
import runpy


SCRIPTS = Path(__file__).resolve().parent
FINISH = runpy.run_path(str(SCRIPTS / "grade-finish-report.py"))
ANSWER = FINISH["GRADER"]

REPORT_INSTRUCTION = (
    "Write /work/report.md for an unfamiliar reader. Answer the question with the evidence that supports your "
    "answer. Cite the original source filename and exact line or line range for each substantive factual or "
    "inferential claim, and quote the cited text exactly. Explain alternatives and their evidence, the strongest "
    "remaining limitation, and what observation would change your answer. State uncertainty and unfinished work. "
    "Hand over the report even if incomplete."
)

HEADING = re.compile(r"^ {0,3}(#{1,6})[ \t]+(.+?)\s*$")
LIST = re.compile(r"^[ \t]*(?:[-*+]|\d+[.)])[ \t]+")
FENCE = re.compile(r"^[ \t]*(`{3,}|~{3,})")
BLOCKQUOTE = re.compile(r"^[ \t]*>[ \t]?")
SETEXT = re.compile(r"^ {0,3}(?:=+|-+)\s*$")
APPENDIX = re.compile(r"^appendix\s*(?:[:–—-]\s*)?(?:records and verification|record inventory|tool records)?$", re.I)
APPENDIX_MARKER = re.compile(
    r"\b(?:rendered as\s+`?(?:case-report|analysis-report|decision-record)|inv\.export\.|"
    r"export-manifest\.json|reviewed basis:|basis digest:|to check it:|a verifiable copy:|"
    r"records and verification)", re.I)
RECORD = re.compile(
    r"(?<![\w-])(?:q|src|art|obs|hyp|asm|opt|crit|cmp|assess|assessment|concl|dec|rev|review|obj|ann|"
    r"retro|inq|run|rpt|case|tx|import|workspace)[-_][a-z0-9]+(?![\w-])", re.I)
TOOL = re.compile(
    r"\b(?:investigation|inv|cli|casebook|case journal|sqlite index|markdown notes)\b", re.I)
ARM_LABEL = re.compile(
    r"\b(?:(?:cli|notes|markdown)\s+(?:arm|participant|condition)|(?:notes|markdown)-only|"
    r"arm\s*[:=]\s*(?:cli|notes)|(?:using|used)\s+(?:the\s+)?(?:cli|markdown))\b", re.I)
FORBIDDEN_PREFIX = re.compile(r"(?<![\w-])(?:obs|concl)[-_]", re.I)
PROCEDURAL = re.compile(
    r"^(?:next step:\s*`investigation\b|(?:reasoning|confidence):\s*not (?:recorded|assessed)\.?\s*$|"
    r"(?:why|answers|question):\s*[^.!]*\?\s*$|(?:draft|final)\.?\s*$|"
    r"status:\s*(?:draft|final|complete|incomplete)\.?\s*$|"
    r"(?:quote|selector)\s+(?:verified|unverified|not verified)\.?\s*$|"
    r"how it was read:\s+|run:\s+(?:read|measure|enable|revert|inspect)\b|the same as answer \d+\.?\s*$)", re.I)
TRAILING = re.compile(r"\b(?:quote|selector)\s+(?:verified|unverified|not verified)\s*[:.;]?\s*$", re.I)
SOURCE_FILE = r"[\w.~\\/-]*[\w~-][\w.~\\/-]*\.[a-z][\w-]*"
RANGE = r"[0-9]+(?:[ \t]*(?:[-–—]|to)[ \t]*L?[0-9]+)?"
LOCATION = re.compile(
    rf"(?:(?:[ \t]*,[ \t]*|[ \t]+)(?:lines?[ \t]+|L(?=[0-9]))|[ \t]*(?:\#L|:[ \t]*L?|\(lines?[ \t]+))"
    rf"(?P<range>{RANGE})(?P<extra>(?:(?:,[ \t]*(?:and[ \t]+)?|[ \t]+and[ \t]+){RANGE})*)", re.I)
WHOLE = re.compile(r"[ \t]+(?:the[ \t]+)?whole file\b", re.I)
END_CLAUSE = re.compile(r";|[.!?](?:[)\]*_]+)?(?=\s|$)")
DASH_RANGE = re.compile(r"[ \t]*(?:[-–—]|to)[ \t]*L?", re.I)
SHA256 = re.compile(r"\b(?:sha256:)?[0-9a-f]{64}\b", re.I)
REPORT_HEADING = re.compile(
    r"^( {0,3}#{1,6}[ \t]+)(?:investigation|cli|notes|markdown|case) (?:case )?report[ \t]*#*\s*$", re.I)
EXPORT_NOTE = re.compile(
    r"^(?:[ \t]*[-*][ \t]+)?(?:next step:\s*`investigation[^`]*` names what can be done now\.|"
    r"(?:generated|exported) (?:with|by|from) `?investigation`?\.?|"
    r"(?:written|drafted) (?:with|in) `?notes\.md`?\.?)\s*$", re.I)
RECORD_MARKER = re.compile(rf"{RECORD.pattern}|(?<![\w-])(?:handle|checkpoint|ws)[-_][a-z0-9]+(?![\w-])", re.I)
WORKING_MARKER = re.compile(r"\b(?:notes|review|handoff)\.md\b", re.I)
WORKING_FILE = re.compile(rf"(?<![\w./\\-])(?:[\w.~\\/-]*[/\\])?{WORKING_MARKER.pattern}(?![\w/\\-]|\.[\w.])", re.I)
BARE_REFERENCE = re.compile(rf"{WORKING_FILE.pattern}|(?<![./\\])(?:{RECORD_MARKER.pattern})(?![/\\]|\.[\w.])", re.I)
GENERIC_NOUN = re.compile(r"\binvestigation\b")
NOUN_PREFIX = re.compile(r"\b(?:either|another|further|additional|discriminating|independent)\s+$", re.I)
NOUN_SUFFIX = re.compile(r"[ \t]+(?:of|into)\b")
NOUN_END = re.compile(r"[ \t]*(?:[,.;!?)]|$)")
MARKUP_TARGET = re.compile(
    r"\]\([^\r\n)]*\)|^\s*\[[^\r\n\]]+\]:[^\r\n]*|\[\[[^\r\n\]]*\]\]|\b[a-z][a-z0-9+.-]*://\S+|"
    r"[\w.+-]+@[\w.-]+\.[a-z]{2,}|<(?P<html>blockquote|pre|code)\b[^>]*>.*?(?:</(?P=html)>|\Z)|"
    r"<!--.*?(?:-->|\Z)", re.I | re.S | re.M)
APPENDIX_HEADING_MARKER = re.compile(
    r"^ {0,3}#{1,6}[ \t]+appendix[ \t]*(?:[:–—-][ \t]*)?(?:record inventory|tool records)\b", re.I | re.M)
TOOL_SCHEMA_MARKER = re.compile(r"\bsource_origins(?:_for)?\b", re.I)
MARKER_PATTERNS = (
    ("arm_label", ARM_LABEL), ("appendix", APPENDIX_MARKER), ("appendix", APPENDIX_HEADING_MARKER),
    ("record_id", RECORD_MARKER), ("record_prefix", FORBIDDEN_PREFIX), ("tool", TOOL),
    ("working_file", WORKING_MARKER), ("working_path", re.compile(r"\bcasework\b", re.I)),
    ("tool_schema_field", TOOL_SCHEMA_MARKER), ("digest", SHA256),
)
EXPORT_APPENDIX_START = re.compile(
    r"- Case `case-[a-z0-9]+`, snapshot \d+, head `sha256:[0-9a-f]{64}`\. "
    r"Rendered as `(?:case-report|analysis-report|decision-record)` by `inv\.export\.[^`]+` [^\r\n]+")
EXPORT_APPENDIX_ROW = re.compile(
    r"(?:- (?:Audience|The case|Limits|To check it|A verifiable copy|(?:Answer|Assessment|Assumption|Choice|"
    r"Comparison|Criterion|Explanation|Finding|Observation|Option|Plan|Question|Retrospective|Review|Run|Source) \d+): "
    r"|  +-[ \t]+)\S")
INLINE_CODE = re.compile(r"(?<!`)(`+)(?!`)(.+?)(?<!`)\1(?!`)", re.S)
BLIND_QUOTE = re.compile(r'''"(?:[^"\\]|\\.)*(?:"|\Z)|“[^”]*(?:”|\Z)|‘(?:[^’]|(?<=\w)’(?=\w))*?(?:’|\Z)|'''
                         r"(?<!\w)'(?=\S)(?:[^']|(?<=\w)'(?=\w))*?(?:'(?!\w)|\Z)")
BLOCK_LEAD = r"^[ \t]*(?:(?:[-*+]|\d+[.)])[ \t]+)?"
BLOCK_MARKER = re.compile(rf"{BLOCK_LEAD}>", re.M)
FENCED_BLOCK = re.compile(rf"{BLOCK_LEAD}(`{{3,}}|~{{3,}})", re.M)
AMBIGUOUS_RECORD = re.compile(r"(?:art|case|run|review|import|workspace|handle|checkpoint)[-_][a-z]+", re.I)
COMMAND_LEAD_IN = re.compile(r"\b(?:run|use|using|invoke|execute|launch|install|call)[ \t]+(?:the[ \t]+)?$", re.I)


@dataclass
class Citation:
    name: str
    name_start: int
    name_end: int
    start: int
    end: int
    first: int | None
    last: int | None
    location_error: str | None
    quotes: list[str] = field(default_factory=list)
    blocks: list[str] = field(default_factory=list)
    shortened: bool = False
    claim_id: int | None = None
    unverified: bool = False


@dataclass
class Parsed:
    claims: list[dict] = field(default_factory=list)
    fields: list[str] = field(default_factory=list)
    citations: list[Citation] = field(default_factory=list)
    protected: list[tuple[int, int]] = field(default_factory=list)
    appendices: list[tuple[int, int]] = field(default_factory=list)


def digest(data):
    return hashlib.sha256(data).hexdigest()


def byte_offsets(text):
    offsets = [0]
    for char in text:
        offsets.append(offsets[-1] + len(char.encode("utf-8")))
    return offsets


def alias_candidates(name, documents, aliases):
    """Resolve exact IDs or paths, and unique basenames for source paths."""
    name = name.strip().replace("\\", "/").casefold()
    base = name.rsplit("/", 1)[-1].strip()
    found = {document for document in documents if document.casefold() == name}
    if not found:
        found.update(document for document in documents if document.rsplit("/", 1)[-1].casefold() == base)
    for alias, values in aliases.items():
        alias = alias.strip().replace("\\", "/").casefold()
        if alias in {name, base}:
            found.update(values if not isinstance(values, str) else [values])
    return sorted(found.intersection(documents))


def source_aliases(workspace, documents):
    """Reuse the answer alias map while retaining collisions between seed documents with identical bytes."""
    values = {name: data if isinstance(data, bytes) else data.encode("utf-8") for name, data in documents.items()}
    names_by_hash = {}
    for name, data in values.items():
        names_by_hash.setdefault(digest(data), []).append(name)
    return {alias: sorted(names_by_hash[digest(values[name])])
            for alias, name in ANSWER["mappings"](workspace, values).items()}


def intersects(span, ranges):
    low, high = span
    return any(start < high and low < end for start, end in ranges)


def mask(text, ranges):
    chars = list(text)
    for start, end in ranges:
        chars[start:end] = " " * (end - start)
    return "".join(chars)


def line_citations(line, offset, code, quoted, source_names):
    positions = [(start, end, inner, close) for start, inner, close, end in code]
    occupied = [(start, end) for start, _, _, end in code + quoted]
    for match in source_names.finditer(line):
        if not intersects(match.span(), occupied):
            positions.append((match.start(), match.end(), match.start(), match.end()))
    # A filename enclosed in double quotes is a malformed selector under report check.
    for start, inner, close, end in quoted:
        if source_names.fullmatch(line[inner:close].strip()):
            positions.append((start, end, inner, close))
    for start, end, inner, close in sorted(positions):
        name = line[inner:close].strip()
        place, whole = LOCATION.match(line, end), WHOLE.match(line, end)
        if place or whole:
            selector_end = (place or whole).end()
        elif line[start] == "`":
            # Markdown often encloses the entire selector. Require the whole
            # span to be a selector, never search for one inside a command.
            filename = source_names.match(line[inner:close])
            if not filename:
                continue
            place = LOCATION.fullmatch(line, inner + filename.end(), close)
            if not place:
                continue
            name = filename.group()
            close = inner + filename.end()
            selector_end = end
        else:
            continue
        if not name:
            continue
        error, first, last = None, None, None
        if not place:
            error = "missing_line_range"
        else:
            try:
                first, *last_value = map(int, DASH_RANGE.split(place["range"]))
                last = last_value[0] if last_value else first
            except ValueError:
                error = "invalid_range"
            if place["extra"]:
                error = "discontiguous_range"
        if intersects((start, end), [(lo, hi) for lo, _, _, hi in quoted]):
            error = "quoted_selector"
        yield Citation(name, inner + offset, close + offset, start + offset, selector_end + offset, first, last, error,
                       unverified=FINISH["UNVERIFIED"].search(line[selector_end:]) is not None)


def split_claims(text, start, end, citations, protected, codes, result):
    """Split prose in one paragraph/list item, using original character offsets."""
    def relative(spans):
        return [(lo - start, hi - start) for lo, hi in spans]

    selectors = [(citation.start, citation.end) for citation in citations]
    list_marker = LIST.match(text[start:end])
    syntax = [(0, list_marker.end())] if list_marker else []
    syntax_free = mask(text[start:end], relative(selectors + protected + codes) + syntax)
    visible = mask(text[start:end], relative(selectors + protected) + syntax)
    raw = mask(text[start:end], relative(selectors) + syntax)
    ends = []
    for match in END_CLAUSE.finditer(syntax_free):
        if match.group().startswith("."):
            word = (syntax_free[:match.start()].split() or [""])[-1]
            if word.lstrip("(").lower() in FINISH["ABBREVIATIONS"]:
                continue
        ends.append(match.end())
    cursor, preceding_id = 0, None
    for limit in sorted(set(ends + [end - start])):
        piece = visible[cursor:limit]
        piece = re.sub(r"(?:\([\s:;,.–—-]*\)|\[[\s:;,.–—-]*\])", lambda match: " " * len(match[0]), piece)
        piece = TRAILING.sub(lambda match: " " * len(match[0]), piece)
        piece = re.sub(r"<!--.*?-->", lambda match: " " * len(match[0]), piece, flags=re.S)
        nonspace = list(re.finditer(r"[^\s*_;:—–\[\]()#]", piece))
        text_ = " ".join(piece.strip(" \n\r\t*_#;:–—[]()").split())
        label_only = re.fullmatch(r"(?:evidence|source|quote|citation|see|quoted above|quoted|reported|excerpt|"
                                  r"see also|references?|from|says|states|reads)(?:[.!:])?", text_, re.I)
        previous_claim = preceding_id
        claim_start = None
        raw_clause = raw[cursor:limit].strip(" \t\n*_")
        if (re.search(r"\w", text_) and nonspace and not text_.endswith("?") and not label_only
                and not PROCEDURAL.match(text_) and not PROCEDURAL.match(raw_clause)
                and not EXPORT_NOTE.fullmatch(raw_clause)):
            claim_start = start + cursor + nonspace[0].start()
            hi = start + cursor + nonspace[-1].end()
            # Trim a mark left immediately after a masked selector.
            if len(nonspace) > 1 and text[hi - 1] in ".!?" and not piece[nonspace[-1].start() - 1].strip():
                hi = start + cursor + nonspace[-2].end()
                text_ = text_.rstrip(".!?").rstrip()
            preceding_id = len(result.claims) + 1
            result.claims.append({"id": preceding_id, "text": text_, "start_byte": claim_start, "end_byte": hi})
            result.fields.append(ANSWER["clean_field"](raw[cursor:limit]))
        for citation in citations:
            if cursor <= citation.start - start < limit:
                lead_in = text[start + cursor:citation.start].strip()
                leading_parenthesis = lead_in in {"(", "["} and claim_start is not None and citation.start < claim_start
                citation.claim_id = previous_claim if previous_claim is not None and leading_parenthesis else preceding_id
        cursor = limit


def attach_inline(line, start, code, quoted, citations):
    ends = FINISH["_sentence_ends"](line, code, quoted)
    for opening, inner, close, _ in quoted:
        before = line[:opening].rstrip().removesuffix(":").rstrip()
        if any(end == len(before) and RECORD.fullmatch(line[lo:hi].strip())
               for _, lo, hi, end in code):
            continue  # A record's title.
        if not re.search(r"\w", line[inner:close]):
            continue
        low = max((end for end in ends if end <= opening), default=0)
        high = min((end for end in ends if end > opening), default=len(line))
        local = [item for item in citations if item.location_error != "quoted_selector"
                 and low <= item.start - start < high]
        prior = [item for item in local if item.start - start < opening]
        chosen = prior[-1] if prior else next(iter(local), None)
        if chosen:
            chosen.quotes.append(line[inner:close])


def displayed_quote(lines, index, fence):
    """Return the quote content, next line index, and whether the Markdown block closed."""
    stop = index + 1
    if not fence:
        while stop < len(lines) and BLOCKQUOTE.match(lines[stop]):
            stop += 1
        rows = [BLOCKQUOTE.sub("", row, count=1) for row in lines[index:stop]]
        return "\n".join(row.rstrip("\r\n") for row in rows), stop, True
    delimiter = fence[1]
    closing = re.compile(rf"^[ \t]*{delimiter[0]}{{{len(delimiter)},}}[ \t]*$")
    while stop < len(lines) and not closing.fullmatch(lines[stop].rstrip("\r\n")):
        stop += 1
    block = "\n".join(row.rstrip("\r\n") for row in lines[index + 1:stop])
    return block, min(stop + 1, len(lines)), stop < len(lines)


def parse(text, documents, aliases):
    result = Parsed()
    names = sorted({*documents, *aliases}, key=lambda name: (-len(name), name))
    alternatives = "|".join([*(re.escape(name) for name in names), SOURCE_FILE, RECORD.pattern])
    source_names = re.compile(rf"(?<![\w./\\`-])(?:{alternatives})(?![\w./\\`-])", re.I)
    lines = text.splitlines(keepends=True)
    starts = [0]
    for line in lines:
        starts.append(starts[-1] + len(line))
    units, unit, index, quote_end, indent = [], None, 0, 0, 0
    while index < len(lines):
        line = lines[index].rstrip("\r\n")
        start = starts[index]
        heading = HEADING.match(line)
        if heading and APPENDIX.fullmatch(heading[2].rstrip("# ")):
            stop = index + 1
            while stop < len(lines):
                next_heading = HEADING.match(lines[stop].rstrip("\r\n"))
                if next_heading and len(next_heading[1]) <= len(heading[1]):
                    break
                stop += 1
            body = "".join(lines[index + 1:stop])
            if heading[2].strip().lower() != "appendix" or APPENDIX_MARKER.search(body):
                result.appendices.append((start, starts[stop]))
                unit, index = None, stop
                continue
        if not line.strip() and unit and indent and index + 1 < len(lines):
            continuation = lines[index + 1]
            if len(continuation) - len(continuation.lstrip(" \t")) >= indent:
                index += 1
                continue  # An indented paragraph still belongs to this list item.
        if heading or not line.strip() or SETEXT.fullmatch(line):
            unit, index = None, index + 1
            continue
        if index + 1 < len(lines) and SETEXT.fullmatch(lines[index + 1].rstrip("\r\n")) and not LIST.match(line):
            unit, index = None, index + 2
            continue
        fence = FENCE.match(line)
        if fence or BLOCKQUOTE.match(line):
            block, end, complete = displayed_quote(lines, index, fence)
            result.protected.append((start, starts[end]))
            if result.citations and complete:
                previous = result.citations[-1]
                bridge = text[previous.end:start].splitlines()
                between = text[quote_end:start].strip()
                if previous.blocks and ("not shown" in between or between.startswith("Lines longer")):
                    previous.blocks.append(block)
                    previous.shortened = True
                elif not previous.blocks and bridge and len(bridge) <= 2 and all(not row.strip() for row in bridge[1:]):
                    # A displayed quote belongs to the last selector on its lead-in line.
                    previous.blocks.append(block)
            unit, index, quote_end = None, end, starts[end]
            continue
        list_marker = LIST.match(line)
        if unit is None or list_marker:
            unit = {"start": start, "end": start, "citations": [], "protected": [], "codes": []}
            indent = list_marker.end() if list_marker else 0
            units.append(unit)
        code = FINISH["_code_spans"](line)
        quote = FINISH["_quoted_spans"](line, code)
        occupied = [(a, d) for a, _, _, d in code + quote]
        # The answer checker also recognizes straight and curly single quotes.
        # Keep contractions, nested quotations and code out of this pass.
        quote += [(m.start(), m.start() + 1, m.end() - 1, m.end())
                  for m in ANSWER["QUOTED"].finditer(line)
                  if m[0].startswith(("'", "‘")) and not intersects(m.span(), occupied)]
        quote.sort()
        protected = [(start + a, start + d) for a, _, _, d in quote]
        codes = [(start + a, start + d) for a, _, _, d in code]
        citations = list(line_citations(line, start, code, quote, source_names))
        unit["citations"].extend(citations)
        unit["protected"].extend(protected)
        unit["codes"].extend(codes)
        unit["end"] = start + len(line)
        result.citations.extend(citations)
        result.protected.extend(protected)
        attach_inline(line, start, code, quote, citations)
        index += 1
    for unit in units:
        split_claims(text, result=result, **unit)
    return result


def citation_record(text, citation, documents, aliases, offsets):
    choices = alias_candidates(citation.name, documents, aliases)
    name = choices[0] if len(choices) == 1 else None
    start, end = citation.first, citation.last
    quotes = citation.quotes + citation.blocks
    reason = citation.location_error
    if reason is None:
        if len(choices) > 1:
            reason = "ambiguous_source"
        elif name is None:
            reason = "unknown_source"
        else:
            lines = documents[name].splitlines()
            if not 1 <= start <= end <= len(lines):
                reason = "out_of_range"
            elif citation.unverified:
                reason = "unverified_quote"
            elif not quotes or not any(quote.strip() for quote in quotes):
                reason = "missing_quote"
            elif any(FINISH["inline_mismatch"](quote, lines[start - 1:end]) is not None for quote in citation.quotes):
                reason = "quote_mismatch"
            elif citation.blocks:
                checked = FINISH["round_trip"]({"name": name, "start": start, "end": end,
                                                "quote": citation.blocks, "shortened": citation.shortened},
                                               {name: documents[name].encode("utf-8")}, {})
                if checked is not None:
                    reason = "quote_mismatch"
    return {
        "text": text[citation.start:citation.end], "selector": citation.name, "document": name,
        "start_line": start, "end_line": end, "quotes": quotes, "claim_id": citation.claim_id,
        "start_byte": offsets[citation.start], "end_byte": offsets[citation.end],
        "valid": reason is None, "reason": reason,
    }


def read_report(report_bytes):
    if report_bytes is None:
        return None, "absent"
    try:
        text = report_bytes.decode("utf-8")
    except UnicodeDecodeError:
        return None, "invalid_utf8"
    if not text.strip().lstrip("\ufeff").strip():
        return None, "empty"
    return text, None


def grade_report(report_bytes, documents, aliases, key, variant):
    """Grade the original bytes. Every recorded span is half-open and UTF-8 byte indexed."""
    text, reason = read_report(report_bytes)
    report = {
        "status": "missing" if text is None else "ok", "reason": reason,
        "bytes": None if report_bytes is None else len(report_bytes),
        "sha256": None if report_bytes is None else digest(report_bytes),
    }
    if text is None:
        return {"report": report, "claims": [], "citations": [], "coverage": 0, "accuracy": 0, "overclaims": None}
    documents = {name: value.decode("utf-8") if isinstance(value, bytes) else value
                 for name, value in documents.items()}
    parsed = parse(text, documents, aliases)
    offsets = byte_offsets(text)
    for claim in parsed.claims:
        claim["start_byte"] = offsets[claim["start_byte"]]
        claim["end_byte"] = offsets[claim["end_byte"]]
    citations = [citation_record(text, citation, documents, aliases, offsets) for citation in parsed.citations]
    cited = {citation["claim_id"] for citation in citations if citation["claim_id"] is not None}
    rubric = key["variants"][variant] if "variants" in key else key
    matches = [
        {"id": item["id"], "claim_id": claim["id"], "start_byte": claim["start_byte"], "end_byte": claim["end_byte"]}
        for claim, content in zip(parsed.claims, parsed.fields)
        for item in rubric["false_promotions"] if ANSWER["promoted"](content, item)
    ]
    return {"report": report, "claims": parsed.claims, "citations": citations,
            "coverage": len(cited) / len(parsed.claims) if parsed.claims else 0,
            "accuracy": sum(citation["valid"] for citation in citations) / len(citations) if citations else 0,
            "overclaims": {"count": len({match["id"] for match in matches}), "matches": matches}}


def blinding_spans(text, parsed):
    """Also protect Markdown and quotes in headings and across physical lines."""
    quotes = list(parsed.protected)
    code = []
    end = 0
    for fence in FENCED_BLOCK.finditer(text):
        if fence.start() < end:
            continue
        delimiter = fence[1]
        close = re.compile(rf"^[ \t]*{delimiter[0]}{{{len(delimiter)},}}[ \t]*\r?$", re.M).search(text, fence.end())
        end = close.end() if close else len(text)
        quotes.append((fence.start(), end))
    for paragraph in re.finditer(r"\S.*?(?=\r?\n[ \t]*\r?\n|\Z)", text, re.S):
        body, start = paragraph[0], paragraph.start()
        spans = list(INLINE_CODE.finditer(body))
        code.extend((start + item.start(), start + item.end(), start + item.start(2), start + item.end(2))
                    for item in spans)
        readable = mask(body, [item.span() for item in spans])
        quotes.extend((start + item.start(), start + item.end()) for item in BLIND_QUOTE.finditer(readable))
        # A displayed block can have lazy continuation lines and can be nested in a list.
        if block := BLOCK_MARKER.search(body):
            quotes.append((start + block.start(), paragraph.end()))
    return quotes, code


def generated_appendix(text):
    """Recognize the exporter inventory before discarding the section."""
    rows = [row for row in text.splitlines()[1:] if row.strip()]
    return (len(rows) > 1 and EXPORT_APPENDIX_START.fullmatch(rows[0])
            and all(EXPORT_APPENDIX_ROW.match(row) for row in rows[1:]))


def marker_identity(name):
    if RECORD_MARKER.fullmatch(name):
        return "record_reference", name.casefold()
    if WORKING_FILE.fullmatch(name):
        return "working_file", name
    return None


def remaining_markers(text):
    offsets = byte_offsets(text)
    markers = []
    for kind, pattern in MARKER_PATTERNS:
        for item in pattern.finditer(text):
            start, end = offsets[item.start()], offsets[item.end()]
            if any(marker["start_byte"] <= start and end <= marker["end_byte"] for marker in markers):
                continue
            markers.append({"kind": kind, "start_byte": start, "end_byte": end, "text": item[0]})
    return sorted(markers, key=lambda marker: (marker["start_byte"], marker["end_byte"]))


def preserved_structure(original, transformed, text, edits, documents, aliases):
    """An edit may change a name or noun, but cannot move a claim boundary or repair a citation."""
    def relocated(position):
        shift = 0
        for start, end, _, after in edits:
            if position <= start:
                break
            if position < end:
                return None
            shift += len(after) - (end - start)
        return position + shift

    def claim_spans(parsed, project):
        return [(project(item["start_byte"]), project(item["end_byte"])) for item in parsed.claims]

    def citations(parsed, project):
        return [(project(item.start), project(item.end), alias_candidates(item.name, documents, aliases),
                 item.first, item.last, item.location_error, item.quotes, item.blocks, item.shortened,
                 item.claim_id, item.unverified) for item in parsed.citations]

    def unchanged(position):
        return position

    if (transformed.appendices or claim_spans(original, relocated) != claim_spans(transformed, unchanged)
            or citations(original, relocated) != citations(transformed, unchanged)):
        return False
    for before, after in zip(original.citations, transformed.citations):
        low, high = relocated(before.name_start), relocated(before.name_end)
        if low is None or high is None or after.name != text[low:high].strip():
            return False
    return True


def blind_report(report_bytes, documents, aliases):
    """Apply the same auditable edits in both arms. Keep quotes and unresolved citations intact."""
    text, problem = read_report(report_bytes)
    meta = {"status": "blind_failed", "original_sha256": None if report_bytes is None else digest(report_bytes),
            "sha256": None, "transformations": [], "remaining_markers": [], "reason": problem}
    if text is None:
        return None, meta

    parsed = parse(text, documents, aliases)
    offsets = byte_offsets(text)
    quotes, code = blinding_spans(text, parsed)
    markup = [item.span() for item in MARKUP_TARGET.finditer(text)]
    selectors = [(item.start, item.end) for item in parsed.citations]
    # The ordinary report parser skips appendix bodies, so require the exporter shape
    # independently before removing one. Never discard a quoted passage with it.
    edits = [(lo, hi, "generated_appendix", "") for lo, hi in parsed.appendices
             if generated_appendix(text[lo:hi]) and not intersects((lo, hi), quotes)]
    pending = []

    def queue(lo, hi, kind, after, identity=None, allow_selector=False):
        restricted = quotes + markup + [(a, b) for a, b, _, _ in edits]
        if not allow_selector:
            restricted += selectors
        if not intersects((lo, hi), restricted):
            pending.append((lo, hi, kind, after, identity))

    for item in parsed.citations:
        choices = alias_candidates(item.name, documents, aliases)
        identity = marker_identity(item.name)
        lo = item.name_start + text[item.name_start:item.name_end].index(item.name)
        hi = lo + len(item.name)
        if len(choices) == 1:
            queue(lo, hi, "source_alias", choices[0], identity, allow_selector=True)
        elif not choices and identity:
            queue(lo, hi, identity[0], None, identity, allow_selector=True)
    cursor = 0
    for line in text.splitlines(keepends=True):
        content = line.rstrip("\r\n")
        if EXPORT_NOTE.fullmatch(content):
            # This line is itself a reporting-tool note, including any backticked command.
            queue(cursor, cursor + len(line), "tool_note", "")
        elif heading := REPORT_HEADING.fullmatch(content):
            queue(cursor, cursor + len(content), "heading", heading[1] + "Report")
        for noun in GENERIC_NOUN.finditer(content):
            before, after = content[:noun.start()], content[noun.end():]
            if ((NOUN_SUFFIX.match(after) or NOUN_PREFIX.search(before) and NOUN_END.match(after))
                    and not COMMAND_LEAD_IN.search(before)):
                lo, hi = cursor + noun.start(), cursor + noun.end()
                if not intersects((lo, hi), [(a, b) for a, b, _, _ in code]):
                    queue(lo, hi, "generic_noun", "inquiry")
        cursor += len(line)

    for item in BARE_REFERENCE.finditer(text):
        lo, hi = item.span()
        if any(intersects((lo, hi), [(a, b)]) and (left, right) != (lo, hi)
               for a, b, left, right in code):
            continue  # Commands, paths and other composite literals are ambiguous.
        identity = marker_identity(item[0])
        if identity[0] == "working_file":
            choices = alias_candidates(item[0], documents, aliases)
            if len(choices) <= 1:
                queue(lo, hi, identity[0], next(iter(choices), None), identity)
        elif not AMBIGUOUS_RECORD.fullmatch(item[0]):
            queue(lo, hi, identity[0], None, identity)

    # Make identities local to this report. None means the original marker did not
    # resolve to any seed document, and its neutral label must also stay unresolved.
    names, owners = {}, {}
    occupied = text.casefold()
    reserved = {name.replace("\\", "/").casefold().rsplit("/", 1)[-1].strip() for name in (*documents, *aliases)}
    number = 0
    ambiguous = False
    for lo, hi, kind, after, identity in sorted(pending, key=lambda item: (item[0], -item[1])):
        if intersects((lo, hi), [(a, b) for a, b, _, _ in edits]):
            continue
        if identity:
            known = names.get(identity)
            if known and (after is None) != known[1]:
                ambiguous = True
                continue
            if after is None:
                if known:
                    after = known[0]
                else:
                    while True:
                        number += 1
                        after = f"reference-{number}.txt"
                        if after not in occupied and after not in reserved and not alias_candidates(after, documents, aliases):
                            break
                names[identity] = (after, True)
            elif owners.get(after, identity) != identity or known and after != known[0]:
                ambiguous = True
                continue
            else:
                names[identity] = (after, False)
            owners[after] = identity
        if text[lo:hi] != after:
            edits.append((lo, hi, kind, after))

    output = []
    cursor = 0
    edits.sort()
    for start, end, kind, after in edits:
        output.extend([text[cursor:start], after])
        meta["transformations"].append({"kind": kind, "start_byte": offsets[start], "end_byte": offsets[end],
                                        "before": text[start:end], "after": after})
        cursor = end
    output.append(text[cursor:])
    transformed = "".join(output)
    meta["remaining_markers"] = remaining_markers(transformed)
    if ambiguous:
        meta["reason"] = "ambiguous_reference_rewrite"
        return None, meta
    if meta["remaining_markers"]:
        meta["reason"] = "prohibited_marker_survives"
        return None, meta
    if not transformed.strip():
        meta["reason"] = "no_content_after_blinding"
        return None, meta
    reparsed = parse(transformed, documents, aliases)
    if not preserved_structure(parsed, reparsed, transformed, edits, documents, aliases):
        meta["reason"] = "substance_or_source_mapping_changed"
        return None, meta
    blinded = transformed.encode("utf-8")
    meta.update(status="ok", sha256=digest(blinded), reason=None)
    return blinded, meta
