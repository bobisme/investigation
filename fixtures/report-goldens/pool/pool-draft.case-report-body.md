# What held the connection?

**Draft.** The case is open; what follows may change.

## Answer

**The callback wait held the connection.** Candidate: put forward as an answer, not yet reviewed.
- Scope: This log. Significance: not recorded.

## Why

- Confirmed explanation: The callback wait held the only connection.
- Reasoning: The timeout falls inside the held checkout.

## Evidence

Job 41 held conn-7 while it awaited a callback. `Initial attachment / pool.log` lines 1–2, quote verified:
```text
12:00:01 pool: checkout conn-7 for job 41
12:00:01 job 41: awaiting callback
```
The pool then ran out of connections. `Initial attachment / pool.log` line 3, quote verified:
```text
12:00:31 pool: wait timeout, 0 free connections
```
Job 41 released conn-7 only when the callback arrived. `Initial attachment / pool.log` line 4, quote verified:
```text
12:00:45 job 41: callback received, conn-7 released
```

## Alternatives considered

A leak elsewhere exhausted the pool. **Ruled out by this answer;** the explanation itself is still open. One assessment counts against it: conn-7 came back when the callback arrived, so nothing leaked. Evidence: `Initial attachment / pool.log` line 4, quoted above.

## Caveats and what would change this

- Caveat: One job in one log.
- Would change it: A free connection during the wait.
