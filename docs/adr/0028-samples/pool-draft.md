# What held the connection?

**Draft.** 5 steps stand between this and a final answer:
1. One alternative is still open: A leak elsewhere exhausted the pool. †
2. The answer has not been reviewed.
3. The question is still open.
4. No retrospective is recorded.
5. The case is not closed.

Next step: settle the open alternative, by ruling it out with its evidence or keeping it with a reason. `investigation --case case-3sb next` prints the command.

## Answer

**The callback wait held the connection.** Candidate: put forward as an answer, not yet reviewed.
- Scope: This log. Significance: not recorded.

## Why

- Confirmed explanation: The callback wait held the only connection. †
- Reasoning: The timeout falls inside the held checkout. †

## Evidence

Job 41 held conn-7 while it awaited a callback. `pool.log` lines 1–2, quote verified:
```text
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
```
The pool then ran out of connections. `pool.log` line 3, quote verified:
```text
12:00:31 pool: wait timeout, 0 free connections
```
Job 41 released conn-7 only when the callback arrived. `pool.log` line 4, quote verified:
```text
12:00:45 job 41: callback received, conn-7 released
```

## Alternatives considered

A leak elsewhere exhausted the pool. **Still open:** the answer does not rule it out. † One assessment counts against it: conn-7 came back when the callback arrived, so nothing leaked. Evidence: `pool.log` line 4, quoted above.

## Caveats and what would change this

- Caveat: One job in one log.
- Would change it: A free connection during the wait. †

## Appendix: records and verification

- Case `case-3sb`, snapshot 3, head `sha256:65c9d0f6419b35ef1b5ba2b50717890a44cb41346830080c7eed0167150450f9`. Rendered by `inv.export.case-report.v7` from this snapshot alone, with no model call.
- Audience: internal. Nothing was withheld.
- Question `q-1nv` r1: open.
- Answer `concl-pfp` r1: candidate. No review. Confidence: not assessed.
- Explanations: `hyp-1hu` r1, confirmed by the answer †, supported by `assess-9rz` r1; `hyp-9u0` r1, proposed, contradicted by `assess-lp3` r1.
- Evidence: `obs-2hi`, `obs-13g` and `obs-10w`, each r1, valid (default: quoted). Each quotes `pool.log`: source `src-9g9` r1, text `art-3hy` r1, original `art-4d2` r1, bytes `sha256:1d4fba901c5d13a7a1034a1eba9f99a45199238c03fd14dbc991e26d56a625e4`.
- Not cited: `src-2ka`, the initial attachment.
- Methods: no plan or run is recorded.
- Retrospective: none recorded.
- Limits: this report shows what the case records; it does not replace the evidence. A quote shows what the cited bytes say, not that the statement is true. States were computed on the whole case before anything was withheld.
- To check it: `investigation --case case-3sb brief --snapshot 3 --head-hash sha256:65c9d0f6419b35ef1b5ba2b50717890a44cb41346830080c7eed0167150450f9`

---

Sample notes (not part of the report):

- This is the pool case exactly as the bn-3n92 recipe leaves it after the evidence batch, with one change that needs bn-1amh: the conclusion line is taken to carry `--confirms @h1` (but not `--rules-out @h2`).
- † Needs bn-1amh. Without `--confirms`, no record links `concl-pfp` to `hyp-1hu`, so "Why" and "Would change it" would read "not recorded", and item 1 of the banner would have no explanation to compare the rival against. Today's `next` lists none of the five steps (bn-2p6n); the banner uses the same rules once they exist (bn-hs4l).
- The next step is the first banner item in plain words. Today `next` prints no gap here; under bn-2p6n it prints this step's command, for example `hypothesis dispose hyp-9u0 --lifecycle rejected_within_scope --reason … --evidence obs-10w`.
