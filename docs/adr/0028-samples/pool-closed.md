# What held the connection?

**Final.** Closed as answered on 2026-12-02. ‡

## Answer

**The callback wait held the connection.** Validated: a review accepted it on the recorded evidence. Reviewed once: a self-review in the same session (low independence).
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

A leak elsewhere exhausted the pool. **Ruled out** within this scope: conn-7 was released when the callback arrived, so no connection leaked. † Evidence: `pool.log` line 4, quoted above.

## Caveats and what would change this

- Caveat: One job in one log.
- Would change it: A free connection during the wait. †
- Still unknown: Whether other jobs wait on callbacks while holding a connection.

## Appendix: records and verification

- Case `case-2d1`, snapshot 10, head `sha256:47847081e94c266deec77307e3cae554a33282fd3d18c747cc6fbc0f991d10aa`. Rendered by `inv.export.case-report.v7` from this snapshot alone, with no model call.
- Audience: internal. Nothing was withheld.
- Question `q-19r` r2: answered, citing `concl-3jf` r3. Closed by `case-2d1` r2.
- Answer `concl-3jf` r3: validated with review `rev-2u7` r1 (verdict supports; method: Re-read pool.log lines 1-4 against each cited observation; caveat: The reviewer also wrote the conclusion). Reviewed basis `sha256:fc130d44d4944a791c5807b96af1c7695b1f3e0db0755210a2300bfcea4c3574`. Confidence: not assessed.
- Explanations: `hyp-2h1` r1, confirmed by the answer †, supported by `assess-i6a` r1; `hyp-36f` r2, rejected within scope, contradicted by `assess-1px` r1.
- Evidence: `obs-3gg`, `obs-3s9` and `obs-3oj`, each r1, valid (default: quoted). Each quotes `pool.log`: source `src-209` r1, text `art-3c7` r1, original `art-hi1` r1, bytes `sha256:1d4fba901c5d13a7a1034a1eba9f99a45199238c03fd14dbc991e26d56a625e4`.
- Not cited: `src-151`, the initial attachment.
- Methods: no plan or run is recorded.
- Retrospective `retro-3mj` r1: method Log reading. Worked: Quoting the log by line put the checkout, timeout and release in order. Nothing misled: Every step held. No reusable lesson: One job in one log; nothing here transfers yet.
- Limits: this report shows what the case records; it does not replace the evidence. A quote shows what the cited bytes say, not that the statement is true. States were computed on the whole case before anything was withheld.
- To check it: `investigation --case case-2d1 brief --snapshot 10 --head-hash sha256:47847081e94c266deec77307e3cae554a33282fd3d18c747cc6fbc0f991d10aa`

---

Sample notes (not part of the report):

- † Needs bn-1amh. Today no record says that `concl-3jf` confirms `hyp-2h1` or rules out `hyp-36f`, so these lines assume the case was recorded with `conclusion add … --confirms @h1 --rules-out @h2`. The reasoning is `assess-i6a`'s; the rival's reason is `hyp-36f`'s disposition reason; "Would change it" is `hyp-2h1`'s falsifier.
- ‡ Needs bn-2lrc. Today this case reads `closed / needs_review` right after the close, because resolving `q-19r` marks `hyp-2h1`, `hyp-36f` and `retro-3mj` as needing review. This sample assumes the fix; until then the line under "Final" would read "Since closing: 3 records need review, because the question was answered after they were written."
- `pool.log` lines are numbered as `investigation source read art-3c7 --lines 1-4` prints them. The quotes are the `text_quote.exact` values of the three observations; the line spans are derived from them, as the brief does today (bn-1sob).
