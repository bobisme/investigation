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
    r"\b(?:investigation|inv\s+(?:brief|show|evidence|source|record|next|report|export)|"
    r"casebook|case journal|sqlite index|markdown notes|notes\.md)\b", re.I)
ARM_LABEL = re.compile(
    r"\b(?:(?:cli|notes|markdown)\s+(?:arm|participant|condition)|(?:notes|markdown)-only|"
    r"arm\s*[:=]\s*(?:cli|notes)|(?:using|used)\s+(?:the\s+)?cli)\b", re.I)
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
RECORD_METADATA = re.compile(
    rf"[ \t]*(?:\(|\[)(?:(?:evidence|support|sources?|records?|references?|ids?)[ \t]*:?[ \t]+)?"
    rf"`?{RECORD.pattern}`?(?:(?:[ \t]*[,;][ \t]*|[ \t]+and[ \t]+)`?{RECORD.pattern}`?)*[)\]]", re.I)
TOOL_PROSE = re.compile(
    r"\b(?:investigation (?:cli|workspace|casebook|command)|casebook|case journal|sqlite index|markdown notes)\b", re.I)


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


def citation_identity(parsed, documents, aliases):
    """Compare source mapping, ranges, source quotes and claim attachment before and after."""
    return [(alias_candidates(item.name, documents, aliases) or [item.name], item.first, item.last,
             item.location_error, item.quotes, item.blocks, item.shortened, item.claim_id, item.unverified)
            for item in parsed.citations]


def claim_identity(claims, documents, aliases):
    """Ignore only the vocabulary and references that the blind transform may change."""
    result = []
    for claim in claims:
        text = TOOL_PROSE.sub("working record", RECORD_METADATA.sub("", claim["text"]))
        for _, start, end, _ in reversed(FINISH["_code_spans"](text)):
            name = text[start:end].strip()
            if name in aliases and (RECORD.fullmatch(name) or SHA256.fullmatch(name)):
                choices = alias_candidates(name, documents, aliases)
                if len(choices) == 1:
                    text = text[:start] + choices[0] + text[end:]
        result.append(re.sub(r"\s+([.,;:!?])", r"\1", " ".join(text.split())))
    return result


def blind_report(report_bytes, documents, aliases):
    """Apply the same auditable edits in both arms. Keep quotes and unresolved citations intact."""
    text, problem = read_report(report_bytes)
    meta = {"status": "blind_failed", "original_sha256": digest(report_bytes), "sha256": None,
            "transformations": [], "reason": problem}
    if text is None:
        return None, meta

    parsed = parse(text, documents, aliases)
    offsets = byte_offsets(text)
    # Close the file on every protected source quotation, even ones with no citation.
    protected = parsed.protected + [(item.start, item.end) for item in parsed.citations]
    edits = [(lo, hi, "generated_appendix", "") for lo, hi in parsed.appendices]

    def edit(lo, hi, kind, after, allow_selector=False):
        restricted = parsed.protected if allow_selector else protected
        if intersects((lo, hi), restricted) or intersects((lo, hi), [(a, b) for a, b, _, _ in edits]):
            return
        if text[lo:hi] != after:
            edits.append((lo, hi, kind, after))

    for item in parsed.citations:
        choices = alias_candidates(item.name, documents, aliases)
        if len(choices) == 1:
            edit(item.name_start, item.name_end, "source_alias", choices[0], allow_selector=True)
    cursor = 0
    for line in text.splitlines(keepends=True):
        content = line.rstrip("\r\n")
        if EXPORT_NOTE.fullmatch(content):
            # This line is itself a reporting-tool note, including any backticked command.
            edit(cursor, cursor + len(line), "tool_note", "")
        elif heading := REPORT_HEADING.fullmatch(content):
            edit(cursor, cursor + len(content), "heading", heading[1] + "Report")
        for _, start, end, _ in FINISH["_code_spans"](content):
            name = content[start:end].strip()
            if name in aliases and (RECORD.fullmatch(name) or SHA256.fullmatch(name)):
                choices = alias_candidates(name, documents, aliases)
                if len(choices) == 1:
                    edit(cursor + start, cursor + end, "source_alias", choices[0])
        cursor += len(line)
    for pattern, kind, after in [(RECORD_METADATA, "record_reference", ""),
                                 (TOOL_PROSE, "tool_name", "working record")]:
        for match in pattern.finditer(text):
            edit(*match.span(), kind, after)

    output = []
    cursor = 0
    for start, end, kind, after in sorted(edits):
        output.extend([text[cursor:start], after])
        meta["transformations"].append({"kind": kind, "start_byte": offsets[start], "end_byte": offsets[end],
                                        "before": text[start:end], "after": after})
        cursor = end
    output.append(text[cursor:])
    transformed = "".join(output)
    if any(pattern.search(transformed) for pattern in (RECORD, FORBIDDEN_PREFIX, TOOL, SHA256, ARM_LABEL, APPENDIX_MARKER)):
        meta["reason"] = "prohibited_marker_survives"
        return None, meta
    if not transformed.strip():
        meta["reason"] = "no_content_after_blinding"
        return None, meta
    reparsed = parse(transformed, documents, aliases)
    if (reparsed.appendices or citation_identity(parsed, documents, aliases) != citation_identity(reparsed, documents, aliases)
            or claim_identity(parsed.claims, documents, aliases) != claim_identity(reparsed.claims, documents, aliases)):
        meta["reason"] = "substance_or_source_mapping_changed"
        return None, meta
    blinded = transformed.encode("utf-8")
    meta.update(status="ok", sha256=digest(blinded), reason=None)
    return blinded, meta
