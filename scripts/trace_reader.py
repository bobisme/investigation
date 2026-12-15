"""Deterministic grading of blinded reader answers from private, authored rubrics."""
import re

IDS = ("q1", "q2", "q3", "q4")


def _valid_selector(s):
    return (isinstance(s, dict) and isinstance(s.get("document"), str) and bool(s["document"])
            and type(s.get("start_line")) is int and type(s.get("end_line")) is int
            and 1 <= s["start_line"] <= s["end_line"])


def validate_rubric(rubric):
    if not isinstance(rubric, dict) or rubric.get("version") != 1:
        raise ValueError("reader rubric must be a version 1 object")
    questions = rubric.get("questions")
    if not isinstance(questions, list) or [q.get("id") for q in questions if isinstance(q, dict)] != list(IDS):
        raise ValueError("reader rubric must contain q1 through q4 in order")
    for q in questions:
        if not isinstance(q.get("question"), str) or not q["question"].strip():
            raise ValueError("question wording is required")
        components = q.get("components")
        if not isinstance(components, list) or not components:
            raise ValueError("every question needs required components")
        seen = set()
        for c in components:
            if not isinstance(c, dict) or not isinstance(c.get("id"), str) or not c["id"] or c["id"] in seen:
                raise ValueError("component IDs must be unique nonempty strings")
            seen.add(c["id"])
            if c.get("kind") == "text":
                alternatives = c.get("alternatives")
                if not isinstance(alternatives, list) or not alternatives:
                    raise ValueError("text component needs alternatives")
                for alt in alternatives:
                    if not isinstance(alt, list) or not alt or any(not isinstance(p, str) or not p for p in alt):
                        raise ValueError("alternative must be a nonempty list of regex clauses")
                    for pattern in alt:
                        re.compile(pattern)
                reject = c.get("reject", [])
                if not isinstance(reject, list) or any(not isinstance(p, str) for p in reject):
                    raise ValueError("reject must be a list of patterns")
                for pattern in reject:
                    re.compile(pattern)
            elif c.get("kind") == "selector":
                selectors = c.get("any_of")
                if not isinstance(selectors, list) or not selectors or not all(_valid_selector(s) for s in selectors):
                    raise ValueError("selector component needs acceptable selectors")
            else:
                raise ValueError("unknown component kind")
        if not isinstance(q.get("allow_not_applicable", False), bool):
            raise ValueError("allow_not_applicable must be boolean")
        if q.get("allow_not_applicable") and not q.get("not_applicable_reason"):
            raise ValueError("N/A requires an explicit rationale")
    return rubric


def public_questions(rubric):
    validate_rubric(rubric)
    return [{"id": q["id"], "question": q["question"]} for q in rubric["questions"]]


def reader_prompt(rubric):
    questions = public_questions(rubric)
    return ("Read report.md and the supplied original sources. Answer each question independently. "
            "Submit your answer using submit_reader_answers as a JSON object with keys q1, q2, q3, q4. Each value must be an object "
            "with a text string, a citations array and a not_applicable boolean. Each citation must have "
            "document, start_line and end_line (one-based inclusive). If a question does not apply, say so "
            "in text and set not_applicable to true. Set it to false for an applicable question.\n\n" +
            "\n".join(f"{q['id']}: {q['question']}" for q in questions))


def grade_reader(rubric, answers):
    """Grade structured answers; selectors must be contained in a keyed range.

    Known contradictory additions require authored reject patterns. Lexical matching
    cannot establish semantic correctness in general.
    """
    validate_rubric(rubric)
    if not isinstance(answers, dict):
        answers = {}
    grades = []
    for q in rubric["questions"]:
        answer = answers.get(q["id"])
        valid = (isinstance(answer, dict) and isinstance(answer.get("text"), str)
                 and bool(answer["text"].strip()) and isinstance(answer.get("citations"), list)
                 and all(_valid_selector(s) for s in answer["citations"])
                 and type(answer.get("not_applicable", False)) is bool)
        na = valid and answer.get("not_applicable", False)
        if na:
            valid = bool(re.search(r"\b(?:not applicable|does not apply|n/?a)\b", answer["text"], re.I))
        components = []
        for c in q["components"]:
            matched = False
            if valid and (not na or q.get("allow_not_applicable", False)) and c["kind"] == "text":
                matched = (any(all(re.search(p, answer["text"], re.I) for p in alt)
                               for alt in c["alternatives"])
                           and not any(re.search(p, answer["text"], re.I) for p in c.get("reject", [])))
            elif valid and (not na or q.get("allow_not_applicable", False)) and c["kind"] == "selector":
                matched = any(a["document"] == b["document"] and b["start_line"] <= a["start_line"]
                              and a["end_line"] <= b["end_line"]
                              for a in answer["citations"] for b in c["any_of"])
            components.append({"id": c["id"], "matched": bool(matched)})
        grades.append({"id": q["id"], "question": q["question"], "answer": answer,
                       "components": components, "score": sum(c["matched"] for c in components) / len(components)})
    return {"questions": grades, "score": sum(q["score"] for q in grades) / len(grades)}
