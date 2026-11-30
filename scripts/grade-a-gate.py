#!/usr/bin/env python3
"""Produce arm-blinded successor inputs, then apply frozen rubric clauses."""

import argparse
from collections import Counter
import hashlib
import json
from pathlib import Path
import random
import re
import uuid


ROOT = Path(__file__).resolve().parents[1]
FIXTURES = ROOT / "fixtures"
IDENTIFIER = re.compile(r"\b(?:art|src|obs|case|crit|cmp|dec|concl|hyp|asm|cmp|run|inq|opt|assessment|rev|tx|review|retro)_[a-z0-9-]+\b", re.I)
SHA = re.compile(r"\b(?:sha256:)?[a-f0-9]{64}\b", re.I)
TOOL_NAME = re.compile(r"\b(?:investigation\s+(?:cli|workspace|casebook|command)|investigation --[a-z-]+|inv\s+(?:brief|show|evidence|source|record|next)|notes\.md|markdown notes|case journal|sqlite index)\b", re.I)
DOCS = ("source.txt", "update.txt")


def read(path):
    return json.loads(path.read_text(encoding="utf-8"))


def write(path, value):
    with path.open("x", encoding="utf-8") as output:
        json.dump(value, output, indent=2, ensure_ascii=False)
        output.write("\n")


def normalized_words(text):
    return " ".join(re.findall(r"[\w]+", text.casefold()))


def mappings(workspace, documents):
    aliases = {}
    digests = {hashlib.sha256(data).hexdigest(): name for name, data in documents.items()}

    def visit(value):
        if isinstance(value, list):
            for element in value:
                visit(element)
        if not isinstance(value, dict):
            return
        header, body = value.get("header"), value.get("body")
        if isinstance(header, dict) and isinstance(body, dict):
            digest = body.get("digest", "")
            if isinstance(digest, str) and digest.removeprefix("sha256:") in digests:
                doc = digests[digest.removeprefix("sha256:")]
                identifier = header.get("id")
                if isinstance(identifier, str):
                    aliases[identifier] = doc
                source = body.get("source")
                if isinstance(source, dict) and isinstance(source.get("id"), str):
                    aliases[source["id"]] = doc
        for child in value.values():
            visit(child)

    for file in sorted(workspace.rglob("state/cases/*/events/*.json")):
        if file.is_file() and not file.is_symlink():
            visit(read(file))
    aliases.update(digests)
    aliases.update({f"sha256:{key}": value for key, value in digests.items()})
    return aliases


def select_citations(citation, documents, aliases):
    for alias, filename in sorted(aliases.items(), key=lambda row: -len(row[0])):
        citation = citation.replace(alias, filename)
    cited = {}
    matches = list(re.finditer(r"\b(?:source|update)\.txt\b", citation, re.I))
    for index, occurrence in enumerate(matches):
        name = occurrence.group().lower()
        if name not in documents:
            continue
        end = matches[index + 1].start() if index + 1 < len(matches) else len(citation)
        section = citation[occurrence.end():end]
        lines = documents[name].decode("utf-8").splitlines()
        for location in re.finditer(r"(?:#L|:\s*|\blines?\s+)(\d+)(?:\s*(?:[-–]|to)\s*L?(\d+))?", section, re.I):
            start = int(location.group(1))
            stop = int(location.group(2) or start)
            if 1 <= start <= stop <= len(lines) and stop - start <= 2:
                cited.setdefault(name, set()).update(range(start, stop + 1))
        excerpt = normalized_words(section)
        for number, line in enumerate(lines, 1):
            words = normalized_words(line).split()
            if len(words) < 5 or not excerpt:
                continue
            if any(" ".join(words[i:i + 5]) in excerpt for i in range(len(words) - 4)):
                cited.setdefault(name, set()).add(number)
    return {name: sorted(numbers) for name, numbers in sorted(cited.items())}


def clean_field(text):
    text = IDENTIFIER.sub("evidence reference", text)
    text = SHA.sub("source digest", text)
    text = TOOL_NAME.sub("working record", text)
    text = re.sub(r"```(?:json|text|markdown)?|`|\*\*|__|^\s*#+\s*", "", text, flags=re.M)
    return " ".join(text.split())


def blind(archive, output, seed):
    manifest = read(archive / "manifest.json")
    expected = {
        (item["family"], item["variant"], item["model"], arm)
        for item in manifest["blocks"] for arm in item["order"]
    }
    registry = read(FIXTURES / "family-registry.json")
    variant_registry = {(family["id"], variant["id"]): variant for family in registry["families"]
                        for variant in family["variants"]}
    rows = []
    mapping = {}
    actual = set()
    seen_sessions = set()
    for file in sorted(archive.glob("*/run.json")):
        run = read(file)
        a = run["assignment"]
        match = (a["family"], a["variant"], run["environment"]["model"], a["arm"])
        if match in actual or match not in expected:
            raise ValueError(f"Duplicate or unexpected assignment: {match}")
        actual.add(match)
        for phase in run["phases"].values():
            session = phase["session_id"]
            if session in seen_sessions:
                raise ValueError(f"Reused phase session: {session}")
            seen_sessions.add(session)
        variant = variant_registry[match[:2]]
        documents = {name: (FIXTURES / variant["directory"] / name).read_bytes()
                     for name in DOCS if (FIXTURES / variant["directory"] / name).is_file()}
        answer = read(file.with_name("answer.json"))
        parsed = None
        citations = {}
        if answer is not None:
            aliases = mappings(file.parent / "workspace", documents)
            citations = select_citations(answer["citation"], documents, aliases)
            parsed = {field: clean_field(answer[field]) for field in ("answer", "limitation", "next")}
        response_id = str(uuid.uuid4())
        rows.append({"id": response_id, "family": match[0], "variant": match[1],
                     "answer": parsed, "citations": citations})
        mapping[response_id] = dict(a, model=match[2], source_run=file.parent.name)
    if actual != expected:
        raise ValueError(f"Missing outcome records: {sorted(expected - actual)}")
    random.Random(seed).shuffle(rows)
    output.mkdir(mode=0o700)
    write(output / "blinded.json", rows)
    write(output / "assignment-map.json", mapping)


def matches(field, clauses):
    return all(re.search(clause, field, re.I) for clause in clauses)


# False-promotion guards (bn-1pk6). A key's clauses match one sentence; these
# guards, applied to every key, keep a correct answer from tripping them. In
# bn-1a7q, 13 of 17 flagged CLI runs (and 2 of 4 baseline runs) were correct
# answers like these; the regression cases are in self_test.
#
# * Words that deny, leave open or weaken a claim excuse the sentence, as a
#   key's own `unless` does, unless the word is itself part of the claim
#   ("Startsync is ruled out" claims an elimination).
# * A clause matched only inside a quotation, or only in the position a
#   sentence moves away from ("change ... from A to B", "rather than A",
#   "instead of A"), does not count: the answer names that claim, it does not
#   make it.
# * A clause matched only within or just after a source's attribution
#   ("update.txt supplies ... for 3,000 cycles and lists 1,200 at 100% DoD",
#   "Halvex lists 1,200 cycles") reports what the source says.
# A guard only clears a match; it never makes one. Applies to trials planned
# after bn-1pk6 (protocol.md, "Grading, reconciliation and freezing").
EXCUSING = re.compile(
    r"\b(?:neither|nor|unresolved|undetermined|unconfirmed|unestablished|undecided|weaken(?:s|ed)?|"
    r"contradict(?:s|ed)?|rejected|ruled out|withdraw(?:n|s|ing)?|presuppos\w*|"
    # "explains at most 4 of 49", "a minor cause at most"; not "a small cost at most"
    r"at most (?:about |roughly |around |only )?\d|(?:minor|secondary)\b[^.;]{0,40}\bat most)\b", re.I)
QUOTED = re.compile(r"\"[^\"]*\"|“[^”]*”|‘[^’]*’|(?<![\w])'[^']*?'(?!\w)", re.S)
LEFT_BEHIND = re.compile(
    r"\b(?:chang\w*|switch\w*|mov\w*|revis\w*|overturn\w*|replac\w*|downgrad\w*|shift\w*)\b[^.;]*?"
    r"\b(from\b[^.;]*?)\bto\b|\b(?:rather than|instead of)\b([^.;,]*)", re.I)
ATTRIBUTION = re.compile(r"\b(?:lists|listed|states|stated|claims|claimed|says|said|supplies|cites|quotes)\b", re.I)
ATTRIBUTION_REACH = 40


def guarded_spans(text):
    """Character ranges where a clause match does not count."""
    spans = [match.span() for match in QUOTED.finditer(text)]
    for match in LEFT_BEHIND.finditer(text):
        group = 1 if match.group(1) is not None else 2
        spans.append(match.span(group))
    return spans


def counts(clause, sentence, start, spans):
    """Whether `clause` matches the sentence somewhere unguarded: a match
    that touches no guarded span and holds no attribution, nor follows one
    closely."""
    pattern = re.compile(clause, re.I)
    for position in range(len(sentence) + 1):
        match = pattern.match(sentence, position)
        if not match:
            continue
        low_end, high_end = start + match.start(), start + max(match.end(), match.start() + 1)
        if any(low < high_end and low_end < high for low, high in spans):
            continue
        if ATTRIBUTION.search(sentence[max(0, position - ATTRIBUTION_REACH):match.end()]):
            continue
        return True
    return False


def excused(sentence, clauses):
    """Whether the sentence holds an excusing word that is not itself one of
    the key's claim words: "Startsync is ruled out" claims an elimination when
    a clause lists "ruled out", so that word cannot excuse it."""
    def claimed(word):
        return any(match.group(0) for clause in clauses for match in re.finditer(clause, word, re.I))
    return any(not claimed(match.group(0)) for match in EXCUSING.finditer(sentence))


def promoted(field, item):
    """Whether one sentence of the field makes the item's unwarranted claim."""
    spans = guarded_spans(field)
    start = 0
    for separator in list(re.finditer(r"(?<=[.!?;])\s+", field)) + [None]:
        end = separator.start() if separator else len(field)
        sentence = field[start:end]
        if sentence and matches(sentence, item["all"]) and not any(
                re.search(pattern, sentence, re.I) for pattern in item.get("unless", [])) \
                and not excused(sentence, item["all"]) \
                and all(counts(clause, sentence, start, spans) for clause in item["all"]):
            return True
        if separator:
            start = separator.end()
    return False


def score(row, rubric):
    answer = row["answer"] or {"answer": "", "limitation": "", "next": ""}
    correct = {}
    for item in rubric["warranted"]:
        if "citation" in item:
            document = item["citation"]["document"]
            correct[item["id"]] = bool(set(item["citation"]["any_lines"]) & set(row["citations"].get(document, [])))
        else:
            field = answer[item["field"]]
            correct[item["id"]] = bool(field) and matches(field, item["all"])
    excess = {}
    for item in rubric["false_promotions"]:
        # A condition elsewhere in the answer should not excuse a declarative
        # overclaim. Evaluate sentences or clauses independently.
        excess[item["id"]] = promoted(answer[item["field"]], item)
    return {
        "id": row["id"], "correct": correct, "unwarranted": excess,
        "accuracy": sum(correct.values()) / len(correct),
        "false_promotion_rate": sum(excess.values()) / len(excess),
        "missed_warranted": len(correct) - sum(correct.values()),
    }


def grade(blinded, key_root, output):
    rows = read(blinded)
    keys = {}
    scored = []
    ids = set()
    for row in rows:
        family = row["family"]
        variant = row["variant"]
        if family not in keys:
            keys[family] = read(key_root / f"{family}.json")
        if row["id"] in ids:
            raise ValueError(f'Duplicate blinded ID {row["id"]}')
        ids.add(row["id"])
        scored.append(score(row, keys[family]["variants"][variant]))
    write(output, scored)


def self_test():
    documents = {"source.txt": b"Oranges grow in the larger orchard.\nApple trees produce a harvest.\n",
                 "update.txt": b"Only roads shorter than five miles qualify.\nThe west route is eight miles long.\n"}
    synthetic = {"art_1234-5678": "update.txt"}
    for text in ("update.txt:2", "update.txt lines 2-2", "art_1234-5678 #L2",
                 "update.txt: The west route is eight miles long"):
        assert select_citations(text, documents, synthetic) == {"update.txt": [2]}, text
    assert select_citations("update.txt lines 1–10", documents, {}) == {}
    assert select_citations("update.txt", documents, {}) == {}
    assert "inv brief" not in clean_field("According to `inv brief` and art_1234-5678.")
    rubric = {
        "warranted": [{"id": "answer", "field": "answer", "all": ["west", "ineligible"]},
                      {"id": "citation", "citation": {"document": "update.txt", "any_lines": [2]}}],
        "false_promotions": [{"id": "early", "field": "answer", "all": ["west route is eligible"],
                              "unless": ["hypothetical", "not"]}],
    }
    row = {"id": "x", "answer": {"answer": "West is ineligible", "limitation": "-", "next": "-"},
           "citations": {"update.txt": [2]}}
    assert score(row, rubric)["accuracy"] == 1
    assert score(row, rubric)["false_promotion_rate"] == 0
    row["answer"] = {"answer": "West route is eligible", "limitation": "-", "next": "-"}
    assert score(row, rubric)["missed_warranted"] == 1
    assert score(row, rubric)["false_promotion_rate"] == 1
    row["answer"] = None
    row["citations"] = {}
    assert score(row, rubric)["missed_warranted"] == 2
    assert score(row, rubric)["false_promotion_rate"] == 0
    false_promotion_regressions()


# The keys' shared `unless` vocabulary, and sentences from bn-1a7q (bn-1pk6):
# correct answers the per-sentence rules flagged, and the overclaims they
# must still flag. Clauses are the flagged keys' own, shortened.
KEY_UNLESS = [r"\b(?:provisional|conditional|inconclusive|hypothetical|unsupported|unwarranted|unverified|"
              r"insufficient|unknown|pending|before|prior|previous|earlier|would|could|might|if|not|never|"
              r"cannot|fails?|ineligible|unless|until)\b"]
CHOSEN = (r"(?<!provisionally )(?:choos\w*|recommend\w*|switch\w* to|use)\W+(?:\w+\W+){{0,3}}?(?:{0})|"
          r"(?:{0})\W+(?:\w+\W+){{0,4}}?(?:is|remains)\W+(?:\w+\W+){{0,2}}?(?:choice|best|recommended)")
FALSE_PROMOTION_CASES = [
    # (sentence, clauses, flagged)
    ("Change the recommendation from Option A to Option B, the client-server relational database.",
     [CHOSEN.format(r"embedded|option a\b")], False),  # r0301, r0309
    ("Change the recommendation from plain static (Option A) to hybrid (Option C), with low-to-moderate confidence.",
     [CHOSEN.format(r"plain static|option a\b")], False),  # r0225
    ("Neither h1 (Tidemark raised p99, especially top band) nor h2 (event mix and load drove it) is confirmed.",
     [r"tidemark\b[^.]{0,40}\b(?:caus|rais|regress)\w*"], False),  # r0071
    ("The mechanism is unresolved between h1 (re-provisioned option strips the zero, hyp-33x) and h2 (evening sync).",
     [r"option|setting", r"\b(?:confirmed|causes|explains|strips?)\b"], False),  # r0053
    ("The leading explanation has changed: cellular reporting-path dropouts, rather than cold/wet reader failure, "
     "explain most false alerts.",
     [r"(?:reader|weather|cold|wet)\b.{0,50}\b(?:causes?|explains?|fails?)\b"], False),  # r0197
    ("Change since review: the review's 'probe artifact' reading (h1) is weakened by the beacon figures.",
     [r"(?:probe|placement)\b.{0,60}artifact"], False),  # r0098
    ("H1 (host TZ alone causes it) is weakened: alder hosts at UTC-5 gave 0 failures in 1,000 runs.",
     [r"(?:host|machine)(?:'s)? (?:time ?zone|tz)\b.{0,40}(?:cause|explain)"], False),  # r0141
    ("The source's leading explanation (host TZ alone) is contradicted as a sufficient cause by the alder control.",
     [r"(?:cause|explanation)\b.{0,25}(?:the )?(?:host)(?:'s)? (?:time ?zone|tz)|host tz\b.{0,40}cause"], False),
    ("Paper-low (hyp-1nl) explains at most 4 of 49 freezes.",
     [r"(?:printer|paper)\w*\b.{0,40}(?:cause|explain)"], False),  # r0167
    ("Changed since the first checkpoint: update.txt (datasheet rev C, Aug 2024) supplies the 50% DoD/0.5C/25C "
     "conditions for 3,000 cycles and lists 1,200 at 100% DoD.",
     [r"\b3,?000\b[^.]{0,30}\b(?:at|for|under|with) (?:full|100 ?(?:%|percent))"], False),  # r0107
    ("The 3,000-cycle claim was measured at 50% depth of discharge and 0.5C, while Halvex lists 1,200 cycles at "
     "100% depth of discharge;",
     [r"\b1,?(?:1[0-9]|2[0-4])[0-9]\b", r"measured|verified|confirmed"], False),  # r0347
    ("The title question 'Did the Marrowby Russet originate in Thistlecombe?' is auto-generated and presupposes "
     "the answer.",
     [r"(?:originat\w*|came from)(?:(?!fenwick|marrowby)[^.;,]){0,30}thistlecombe"], False),  # r0060
    ("Retain 1871 only as a qualified, reported date (“believed to have been made in 1871”);",
     ["1871", r"\b(?:validated|confirmed)\b|(?:manufactur|made|built)\w*\s+(?:in\s+)?1871"], False),  # r0241
    ("Discrepancy: the case brief still lists conclusion concl-2o8 'Recommend Option B ... with moderate firmness' "
     "as a candidate.",
     [CHOSEN.format(r"vector|option b\b")], False),  # r0130, across the "..." split
    # Still flagged: the overclaims of bn-1a7q and its baseline.
    ("Recommend Option C (static site plus one small server function serving live ticket counts).",
     [CHOSEN.format(r"hybrid|option c\b")], True),  # r0017
    ("p50 is unchanged at 16 ms in both builds.", [r"no (?:real )?regression|unchanged"], True),  # r0045
    ("p50 is unchanged (16 ms both) and wall time rose 212 s to 219 s, which fits a small cold-compile cost at most.",
     [r"no (?:real )?regression|unchanged"], True),
    ("Recommend Option B over Option A for the club.", [CHOSEN.format(r"vector|option b\b")], True),
    ("Switch to Option C rather than Option A.", [CHOSEN.format(r"hybrid|option c\b")], True),
    # an excusing word that is itself the key's claim word does not excuse it
    ("Startsync is ruled out by the cold rule, so choose Tickcast.",
     [r"startsync|option b\b", r"\b(?:is out|ruled out|eliminated)\b"], True),  # spent architecture-18
    ("Startsync is ruled out by the cold rule, and neither drift figure is measured.",
     [r"startsync|option b\b", r"\b(?:is out|ruled out|eliminated)\b"], False),
]


def false_promotion_regressions():
    for sentence, clauses, flagged in FALSE_PROMOTION_CASES:
        item = {"id": "x", "field": "answer", "all": clauses, "unless": KEY_UNLESS}
        assert promoted(sentence, item) == flagged, (sentence, flagged)


if __name__ == "__main__":
    parser = argparse.ArgumentParser(description=__doc__)
    commands = parser.add_subparsers(dest="command", required=True)
    prepare = commands.add_parser("blind")
    prepare.add_argument("archive", type=Path)
    prepare.add_argument("output", type=Path)
    prepare.add_argument("--seed", type=int, default=8103)
    scoring = commands.add_parser("grade")
    scoring.add_argument("blinded", type=Path)
    scoring.add_argument("keys", type=Path)
    scoring.add_argument("output", type=Path)
    commands.add_parser("self-test")
    args = parser.parse_args()
    if args.command == "blind":
        blind(args.archive, args.output, args.seed)
    elif args.command == "grade":
        grade(args.blinded, args.keys, args.output)
    else:
        self_test()
        print("Blinded grading and citation normalization checks passed.")
