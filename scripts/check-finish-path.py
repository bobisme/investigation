#!/usr/bin/env python3
"""Take the pool case from start to a closed case and a checked report, from help alone.

Usage: check-finish-path.py [BINARY] [--log FILE] [--verbose]

bn-11k5, the proof of the finishing sub-goal bn-2vo3. In a new empty
directory with AGENT unset it writes pool.log (the 4 lines of bn-3n92) and
runs only commands that root `--help`, a command's `--help`, a receipt's
`Next:` line or `next` teaches; a comment above each command names that
line. The writes after `start` are the evidence batch, the conclusion, the
review batch and the close batch; after the close come `report draft`, the
report written into its slots, `report check` and `report submit` (ADR
0035). It asserts:

- no command exits non-zero, no output says "Not written", and no JSON
  transaction (`record`, `--input`) is used;
- at most 4 writes after `start` until the case is closed;
- `next` has no finishing item before the conclusion, names the review after
  it, names the question and the close after the validation, and is empty
  once the report is submitted;
- `gaps audit` lists the conclusion's findings before the finishing batches
  and none of them after (the self-review flag stays, on purpose);
- `brief` reads `closed / current` with needs_review 0;
- `show CONCL` names the confirmed hypothesis, the ruled-out rival and what
  would change the answer;
- the report the draft's quotes are moved into passes `report check` with no
  warning, and `report submit` records it;
- each finishing batch resent with its command ID returns its first receipt
  and writes nothing.

A second run hands just the case ID to a successor after the evidence batch.
The successor reads the live case and completes the same checks and report.

A negative run in a third directory: `case close` on the unfinished case
returns one refusal that lists every missing step, and the store is
unchanged. Every command, exit code, stdout and stderr goes to the log
(default: a file in the temporary directory, printed whole on failure).
"""

import argparse
import hashlib
import json
import os
from pathlib import Path
import re
import shlex
import subprocess
import sys
import tempfile


ROOT = Path(__file__).resolve().parents[1]
ACTOR = "agent:investigator"
POOL_LOG = (
    "12:00:01 pool: checkout conn-7 for job 41\n"
    "12:00:01 job 41: awaiting callback\n"
    "12:00:31 pool: wait timeout, 0 free connections\n"
    "12:00:45 job 41: callback received, conn-7 released\n"
)
# The gaps audit findings about an answer that the finishing steps clear
# (builtin-blindspot.v2, bn-bj1g; ADR 0031 addendum).
ANSWER_FINDINGS = (
    "conclusion.not_reviewed",
    "conclusion.rivals_unaddressed",
    "conclusion.nothing_would_change_it",
    "conclusion.statement_only_support",
    "question.answer_recorded_but_open",
)
# What a refused close or a finishing `next` must name, step by step.
REFUSAL_STEPS = (
    "hypothesis dispose",
    "conclusion request-review",
    "review submit",
    "conclusion validate",
    "question resolve",
    "retrospective record",
)


class Run:
    """One directory, one binary, every command logged."""

    def __init__(self, binary, cwd, log):
        self.binary, self.cwd, self.log = binary, cwd, log
        self.env = dict(os.environ, TMPDIR=str(cwd))
        for name in ("AGENT", "FORMAT", "INVESTIGATION_SESSION", "INVESTIGATION_READ_ONLY"):
            self.env.pop(name, None)
        self.writes = []
        self.commands = []

    def __call__(self, *args, stdin=None, write=False, expect=0):
        argv = [str(arg) for arg in args]
        self.commands.append(argv)
        result = subprocess.run([str(self.binary), *argv], cwd=self.cwd, env=self.env, input=stdin,
                                capture_output=True, text=True)
        self.log.write(f"$ investigation {shlex.join(argv)}\n")
        for line in (stdin or "").splitlines():
            self.log.write(f"  < {line}\n")
        self.log.write(f"  exit {result.returncode}\n")
        for name, text in (("stdout", result.stdout), ("stderr", result.stderr)):
            for line in text.splitlines():
                self.log.write(f"  {name}| {line}\n")
        self.log.flush()
        assert result.returncode == expect, \
            f"`investigation {shlex.join(argv)}` exited {result.returncode}, expected {expect}"
        if expect == 0:
            assert "Not written" not in result.stdout + result.stderr, f"Not written: {shlex.join(argv)}"
        if write:
            self.writes.append(argv)
        return result.stdout + result.stderr

    def store_hash(self):
        """The committed store: every file under casework/state, by path and bytes."""
        digest = hashlib.sha256()
        state = self.cwd / "casework" / "state"
        for path in sorted(state.rglob("*")):
            if path.is_file():
                digest.update(str(path.relative_to(state)).encode() + b"\0" + path.read_bytes() + b"\0")
        return digest.hexdigest()


def one(pattern, text, what):
    found = re.findall(pattern, text, re.MULTILINE)
    assert len(found) == 1, f"{what}: expected one match of {pattern!r}, found {found}\n{text}"
    return found[0]


def items(receipt):
    """A batch receipt's `Items:` block: label to ID."""
    block = re.search(r"^Items:(.*?)(?=^\S)", receipt, re.MULTILINE | re.DOTALL)
    return dict(re.findall(r"@(\w+) (\w+-\w+)", block.group(1))) if block else {}


def finishing(next_text):
    """The `Finishing:` block of `next`, or '' when it has none."""
    match = re.search(r"^Finishing: .*?(?=^Counts:)", next_text, re.MULTILINE | re.DOTALL)
    return match.group(0) if match else ""


def audit_rules(text):
    return set(re.findall(r"^\S+:([a-z_]+\.[a-z_]+):", text, re.MULTILINE))


def evidence(inv):
    """start, then the evidence batch: the case's IDs by label."""
    Path(inv.cwd, "pool.log").write_text(POOL_LOG, encoding="utf-8")
    # Root --help, QUICK REFERENCE "Open a case on one file".
    started = inv("start", "What held the connection?", "--attach", "./pool.log", "--actor", ACTOR)
    # start prints "source  src-...  (the SOURCE_ID for observation add --source)".
    source = one(r"^source  (src-\w+)  \(the SOURCE_ID", started, "start's source line")
    ids = {"case": one(r"^case  (case-\w+)$", started, "start's case line"), "s1": source}
    # The batch that start prints ("Record each arrival of evidence with one batch"),
    # with root --help's "Propose an explanation, then weigh evidence on it" and
    # "Relations: supports, contradicts".
    receipt = inv("--workspace", "./casework", "batch", "-", write=True, stdin=f"""\
o1: observation add 'Job 41 held conn-7 while it awaited a callback' \\
    --source {source} --lines 1-2
o2: observation add 'The pool then ran out of connections' --source {source} --lines 3
o3: observation add 'Job 41 released conn-7 only when the callback arrived' \\
    --source {source} --lines 4
h1: hypothesis add 'The callback wait held the only connection' \\
    --falsifier 'A free connection during the wait'
h2: hypothesis add 'A leak elsewhere exhausted the pool'
assessment add @h1 --relation supports --evidence @o1 --evidence @o2 --evidence @o3 \\
    --reason 'The timeout falls inside the held checkout'
assessment add @h2 --relation contradicts --evidence @o3 \\
    --reason 'conn-7 came back when the callback arrived, so nothing leaked'
""")
    ids.update(items(receipt))
    assert {"o1", "o2", "o3", "h1", "h2"} <= ids.keys(), receipt
    return ids


def conclude(inv, ids):
    # Root --help, QUICK REFERENCE "Answer: name the explanation it confirms, each rival
    # it rules out and what would change it".
    receipt = inv("--workspace", "./casework", "conclusion", "add", "The callback wait held the connection",
                  "--support", ids["o1"], "--support", ids["o2"], "--support", ids["o3"],
                  "--scope", "This log", "--caveat", "One job in one log",
                  "--confirms", ids["h1"], "--rules-out", ids["h2"],
                  "--would-change", "A free connection during the wait", write=True)
    return one(r"^(concl-\w+)  revision 1$", receipt, "conclusion add receipt")


def review_batch(ids):
    # `next` after the conclusion: step 1's Run line (hypothesis dispose), step 2's
    # "request a review, review it and validate it" with its Self-review route
    # (review submit ... --isolation same_session_self_review) and "then validate or
    # accept on the review it creates". It prints no command for the request itself:
    # root --help lists conclusion (request-review, validate) and their --help the
    # arguments. A labelled line (v1:) and @v1 come from start's batch text.
    return f"""\
hypothesis dispose {ids['h2']} --lifecycle rejected_within_scope \\
    --reason 'conn-7 came back when the callback arrived'
conclusion request-review {ids['c1']}
v1: review submit {ids['c1']} --verdict supports \\
    --method 'Re-read the cited log lines against the answer' --isolation same_session_self_review
conclusion validate {ids['c1']} --review @v1
"""


def close_batch(ids):
    # `next` after the validation: step 1's Run line (question resolve), step 2 "take
    # the draft and record the account" (retrospective record --help), step 3 "close
    # it" (case close --help: --retrospective-ref).
    return f"""\
question resolve {ids['q']} --answer 'The callback wait held conn-7' --evidence {ids['c1']}
r1: retrospective record --method 'Log tracing' --worked 'Reading the log in order' \\
    --none-misled 'Every step held' --residual 'One log of one job' --costs 'Ten minutes' \\
    --no-lesson-reason 'One log teaches nothing portable'
case close --outcome answered --reason 'The log settles it' --retrospective-ref @r1
"""


QUOTE = re.compile(r"^`pool\.log` lines? [0-9–]+ \(`(obs-\w+)`\):\n```text\n.*?\n```$", re.MULTILINE | re.DOTALL)


def write_report(draft, ids):
    """The draft's slots written with fixed text; its quotes moved out as they are."""
    assert draft.startswith("# What held the connection?\n"), draft
    head, rest = draft.split("\n## Summary\n", 1)
    assert "**Final.**" in head, head
    quotes = {match.group(1): match.group(0) for match in QUOTE.finditer(draft)}
    assert {ids["o1"], ids["o2"]} <= quotes.keys(), f"draft quotes {sorted(quotes)}\n{draft}"
    return f"""{head}
## Summary

Job 41 held conn-7, the only connection, while it waited for a callback, and the pool ran \
out during that wait (`{ids['c1']}`). A leak elsewhere did not cause it.

**What to do:** Release the connection before a job waits for a callback.

## Findings

### 1. The callback wait held the only connection

Job 41 checked out conn-7 and then waited for its callback (`{ids['h1']}`):

{quotes[ids['o1']]}

Thirty seconds later the pool timed out with no free connection:

{quotes[ids['o2']]}

## What else we considered

A leak elsewhere that exhausted the pool (`{ids['h2']}`) is ruled out: conn-7 came back as \
soon as the callback arrived (`{ids['o3']}`).

## Limits

This rests on one job in one log; other jobs may hold connections in other ways.

## What would change this

A free connection during the wait would show that something else exhausted the pool.

---
Terms: a connection pool is a fixed set of connections that jobs borrow and return.
"""


def resume(inv, case):
    """Recover the evidence and rivals from the case, without the first actor's receipt."""
    args = ("--workspace", "./casework", "--case", case)
    stored = inv.store_hash()
    brief = inv(*args, "brief", "--level", "deep")
    assert brief.startswith(f"{case}  active / current "), brief
    assert "No recorded answer" in inv(*args, "case", "finish")
    rivals = inv(*args, "hypothesis", "list")
    assert inv.store_hash() == stored, "resuming an unfinished case wrote to the store"
    ids = {"case": case}
    for label, quote in (("o1", "awaiting callback"), ("o2", "0 free connections"),
                         ("o3", "callback received, conn-7 released")):
        ids[label] = one(rf"^cite (obs-\w+) .*{quote}", brief, label)
    for label, title in (("h1", "The callback wait held the only connection"),
                         ("h2", "A leak elsewhere exhausted the pool")):
        ids[label] = one(rf'^(hyp-\w+) .*"{title}"$', rivals, label)
    return ids


def taught_path(binary, cwd, log, *, handoff=False):
    inv = Run(binary, cwd, log)
    ids = evidence(inv)
    first_writes = 0
    if handoff:
        first_writes = len(inv.writes)
        inv = Run(binary, cwd, log)
        inv.env["AGENT"] = "agent:successor"
        ids = resume(inv, ids["case"])

    # Root --help, QUICK REFERENCE "Resume: read the case, then its next gaps".
    before = inv("--workspace", "./casework", "next")
    assert not finishing(before) and "Report:" not in before, f"next before the conclusion:\n{before}"
    audit_before_conclusion = audit_rules(inv("--workspace", "./casework", "gaps", "audit"))

    ids["c1"] = conclude(inv, ids)
    after = inv("--workspace", "./casework", "next")
    steps = finishing(after)
    assert steps, f"next after the conclusion has no Finishing block:\n{after}"
    assert "request a review, review it and validate it" in steps, steps
    assert f"review submit {ids['c1']}" in steps and "same_session_self_review" in steps, steps
    assert f"hypothesis dispose {ids['h2']}" in after, after
    # Root --help lists gaps (audit, list); README and docs/agents describe it.
    audit = inv("--workspace", "./casework", "gaps", "audit")
    found = audit_rules(audit) & set(ANSWER_FINDINGS)
    assert "conclusion.not_reviewed" in found, f"gaps audit before finishing: {sorted(audit_rules(audit))}"
    assert not audit_before_conclusion & set(ANSWER_FINDINGS), audit_before_conclusion
    ids["q"] = one(r"Question (q-\w+) is still open", steps, "the question step")

    stored = inv.store_hash()
    review = inv("--workspace", "./casework", "batch", "-", "--command-id", "finish-review",
                 stdin=review_batch(ids), write=True)
    ids.update(items(review))
    validated = inv("--workspace", "./casework", "next")
    steps = finishing(validated)
    assert f"question resolve {ids['q']}" in validated, validated
    assert re.search(r"is answered and not closed: close it", steps), steps
    assert "review" not in steps, f"next after validation still names a review:\n{steps}"
    # The batch receipt's Next line names the question step too.
    assert f"question resolve {ids['q']}" in review.split("\nNext: ")[-1], review

    close = inv("--workspace", "./casework", "batch", "-", "--command-id", "finish-close",
                stdin=close_batch(ids), write=True)
    closed_hash = inv.store_hash()
    # Every write after start: the evidence batch, the conclusion and two finishing batches.
    writes_to_close = first_writes + len(inv.writes)
    assert writes_to_close <= 4, f"{writes_to_close} writes after start to the close: {inv.writes}"

    closed = inv("--workspace", "./casework", "next")
    assert not finishing(closed) and not re.search(r"^\d+\. ", closed, re.MULTILINE), closed
    audit = audit_rules(inv("--workspace", "./casework", "gaps", "audit"))
    assert not audit & set(ANSWER_FINDINGS), f"gaps audit after finishing: {sorted(audit)}"
    # A same-session self-review stays flagged as low independence (bn-2vo3).
    assert "review.promoted_self_review_only" in audit, sorted(audit)
    # Root --help: "Save a review or handoff file: brief".
    brief = inv("--workspace", "./casework", "brief")
    assert re.search(rf"^{ids['case']}  closed / current ", brief, re.MULTILINE), brief
    assert re.search(r"^freshness  .*needs_review 0 ", brief, re.MULTILINE), brief
    # Root --help, QUICK REFERENCE "Read one record".
    shown = inv("--workspace", "./casework", "show", ids["c1"])
    assert re.search(rf"^Confirms: {ids['h1']} ", shown, re.MULTILINE), shown
    assert re.search(rf"^Rules out: {ids['h2']} .*\(ruled out within this scope\)", shown, re.MULTILINE), shown
    assert 'Would change it: "A free connection during the wait"' in shown, shown

    # Each finishing batch resent with its command ID: the first receipt, nothing written
    # (batch --help: "a batch again with the same --command-id and its committed lines replay").
    for key, batch, first in (("finish-review", review_batch(ids), review),
                              ("finish-close", close_batch(ids), close)):
        again = inv("--workspace", "./casework", "batch", "-", "--command-id", key, stdin=batch)
        transactions = re.findall(r"\btx-\w+\b", first)
        assert transactions and re.findall(r"\btx-\w+\b", again) == transactions, f"{key}:\n{first}\n---\n{again}"
        assert items(again) == items(first), f"{key}:\n{first}\n---\n{again}"
        assert inv.store_hash() == closed_hash, f"resending {key} wrote to the store"
    assert stored != closed_hash

    # Root --help, QUICK REFERENCE "Finish: ... run report draft, write its slots, run
    # report check, then report submit"; `next` on the closed case lists the same steps.
    assert "report draft" in closed and "report submit report.md" in closed, closed
    draft = inv("--workspace", "./casework", "report", "draft")
    report = write_report(draft, ids)
    Path(cwd, "report.md").write_text(report, encoding="utf-8")
    log.write("report.md:\n" + "".join(f"  | {line}\n" for line in report.splitlines()))
    checked = inv("--workspace", "./casework", "report", "check", "report.md")
    # No warning at all, so none from the Summary's review-status words (bn-1s06) or an
    # unequal discount of sources (bn-3srt): "pass with N warning(s)" and a warnings row otherwise.
    assert checked.startswith(f"report check: pass. {ids['case']} at snapshot "), checked
    assert not re.search(r"^  warnings ", checked, re.MULTILINE), checked
    submitted = inv("--workspace", "./casework", "report", "submit", "report.md", write=True)
    if handoff:
        for receipt in (review, close, submitted):
            assert "Actor: agent:successor (from AGENT)" in receipt, receipt
    ids["report"] = one(r"^report submit: recorded (rpt-\w+) revision 1\. .*, pass$", submitted,
                        "report submit receipt")
    # bn-2vo3: after the evidence batch, at most 4 writes finish the case, its report included.
    after_evidence = first_writes + len(inv.writes) - 1
    assert after_evidence <= 4, f"{after_evidence} writes after the evidence batch: {inv.writes}"
    done = inv("--workspace", "./casework", "next")
    assert not finishing(done) and "Report:" not in done and not re.search(r"^\d+\. ", done, re.MULTILINE), done

    for argv in inv.commands:
        assert "record" not in argv[:4] and "--input" not in argv, f"JSON transaction: {argv}"
    return writes_to_close, ids


def refused_close(binary, cwd, log):
    """`case close` on the unfinished case: one refusal, every missing step, nothing written."""
    inv = Run(binary, cwd, log)
    ids = evidence(inv)
    ids["c1"] = conclude(inv, ids)
    stored = inv.store_hash()
    refusal = inv("--workspace", "./casework", "case", "close", "--outcome", "answered",
                  "--reason", "The log settles it", expect=5)
    assert inv.store_hash() == stored, "a refused case close changed the store"
    assert len(re.findall(r"steps are left before the close", refusal)) == 1, refusal
    listed = re.findall(r"^(\d+)\. ", refusal, re.MULTILINE)
    assert listed == ["1", "2", "3", "4"], f"steps listed: {listed}\n{refusal}"
    for command in REFUSAL_STEPS:
        assert command in refusal, f"the refusal does not name {command}:\n{refusal}"
    assert "Or take every step and the close in one batch" in refusal, refusal
    assert re.search(r"^  case close --outcome answered .*--retrospective-ref @r1$", refusal, re.MULTILINE), refusal


def built_binary():
    child = subprocess.run(["cargo", "build", "--locked", "--quiet", "-p", "investigation-cli",
                            "--message-format=json"], cwd=ROOT, capture_output=True, text=True)
    if child.returncode:
        raise SystemExit(child.stderr)
    for line in child.stdout.splitlines():
        message = json.loads(line)
        if message.get("reason") == "compiler-artifact" and message["target"]["name"] == "investigation" \
                and message.get("executable"):
            return Path(message["executable"])
    raise SystemExit("cargo built no investigation executable")


def main():
    parser = argparse.ArgumentParser(description=__doc__.splitlines()[0])
    parser.add_argument("binary", type=Path, nargs="?", help="Default: build target/debug/investigation.")
    parser.add_argument("--log", type=Path, help="Write the command log here and keep it.")
    parser.add_argument("--verbose", action="store_true", help="Print the command log on success too.")
    arguments = parser.parse_args()
    binary = (arguments.binary or built_binary()).resolve(strict=True)
    with tempfile.TemporaryDirectory(prefix="investigation-finish-") as parent:
        parent = Path(parent)
        log_path = arguments.log or parent / "finish-path.log"
        taught, negative = parent / "taught", parent / "refused"
        taught.mkdir()
        negative.mkdir()
        with open(log_path, "w", encoding="utf-8") as log:
            try:
                log.write("## The taught path\n")
                writes, ids = taught_path(binary, taught, log)
                log.write("## Handoff to the successor after the evidence batch\n")
                successor = parent / "handoff"
                successor.mkdir()
                taught_path(binary, successor, log, handoff=True)
                log.write("## The refused close\n")
                refused_close(binary, negative, log)
            except AssertionError as error:
                log.flush()
                sys.stderr.write(Path(log_path).read_text(encoding="utf-8"))
                sys.stderr.write(f"\ncheck-finish-path FAILED: {error}\n")
                return 1
        if arguments.verbose:
            sys.stdout.write(Path(log_path).read_text(encoding="utf-8"))
    print(f"Finish path passed: the pool case closed in {writes} writes after start, with no JSON and "
          f"no refusal; next led each step; report {ids['report']} checked with no warning and recorded; "
          "a successor repeated the finish from the case ID alone; both batches replayed without writes; "
          "a close on the unfinished case gave one "
          "refusal listing 4 steps and wrote nothing.")
    return 0


if __name__ == "__main__":
    sys.exit(main())
