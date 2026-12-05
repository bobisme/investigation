# What held the connection?

**Draft.** 3 steps stand between this and a final answer:
1. The question is still open.
2. No retrospective is recorded.
3. The case is not closed.

Next step: resolve the open question. `investigation --case CASE next` prints the command.

## Answer

**The callback wait held the connection.** Validated: a review accepted it on the recorded evidence. Reviewed only by its author, in the same session (low independence); no one else has checked it.
- Scope: This log. Significance: not recorded.

## Why

- Confirmed explanation: The callback wait held the only connection.
- Reasoning: The timeout falls inside the held checkout.
  - Rests on Assessment 1 (`ID`), which cites Observation 1 (`ID`), Observation 2 (`ID`) and Observation 3 (`ID`).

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

A leak elsewhere exhausted the pool. **Ruled out** within this scope: conn-7 came back. Evidence: `pool.log` line 4, quoted above.

## Caveats and what would change this

- Caveat: One job in one log.
- Would change it: A free connection during the wait.
