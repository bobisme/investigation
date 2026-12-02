# The pool case, before and after

Both sides show the same closed case (`case-2d1`, snapshot 10). The left side is the exact output of today's release binary: `investigation export --kind case-report --audience internal` at main `855051e4`, also kept as [pool-closed-before.md](pool-closed-before.md). The right side is the hand-written [sample](pool-closed.md) without its sample notes.

| What a reader looks for | Before (`v6`) | After (`v7`) |
|---|---|---|
| The answer | Line 85, in the 7th section, after the basis table, status, objective, methods, observations and alternatives. | Line 7, under the title and one status line. |
| The quote behind a claim | Lines 34–72, in "Original observations"; the conclusion at line 85 lists observation IDs only. | Directly under each claim, in "Evidence". |
| The citation | "selector `whole` on `art-3c7` revision 1, quote `verified`" | "`pool.log` lines 1–2, quote verified" |
| The rival and what ruled it out | "Alternatives addressed: none listed" (line 93); the rejection is at line 78, under the hypotheses, with no evidence quoted. | "Ruled out within this scope", its reason and its evidence, `pool.log` line 4. |
| The reasoning | Under the hypothesis at line 77, not under the conclusion. | "Why", second section. |
| What would change it | "What would invalidate it: not recorded" (line 101), although `hyp-2h1` has a falsifier. | "Would change it: A free connection during the wait." |
| How final it is | "Case status: `closed`" and "effective `validated` (recorded `validated`)"; the self-review shows only as a reviewer caveat. | "Final. Closed as answered on 2026-12-02." Under the answer: "Validated: a review accepted it on the recorded evidence. Reviewed once: a self-review in the same session (low independence)." |
| Record IDs in the body | 27 | 0; all in the appendix. |
| Standing limits | 7 bullets in "Limits", none about this case. | 1 line in the appendix. |

Two things in the right column need work in other bones first: the explanation, the rival's ruling and "Would change it" need bn-1amh, and "Final" without "Since closing: 3 records need review" needs bn-2lrc. The sample's notes say which lines.

<table>
<tr><th>Before: today's <code>export --kind case-report</code> (<code>v6</code>), 132 lines</th><th>After: the sample (<code>v7</code>), 53 lines, 40 before the appendix</th></tr>
<tr><td valign="top">
<pre>  1 # What held the connection?
  2 
  3 &gt; Case report rendered by Investigation from one verified snapshot, with no model call. It lists what the case records; it does not replace the primary evidence. export-manifest.json beside this file names the snapshot, the audience policy, whether anything was withheld, and the digest of every file.
  4 
  5 ## Basis
  6 
  7 | Basis | Value |
  8 |---|---|
  9 | Kind | `case-report` |
 10 | Case | `case-2d1` |
 11 | Snapshot | sequence 10, head `sha256:47847081e94c266deec77307e3cae554a33282fd3d18c747cc6fbc0f991d10aa` |
 12 | Audience | `internal` |
 13 | Renderer | `inv.export.case-report.v6` |
 14 
 15 ## Status and outcome
 16 
 17 - Case status: `closed`
 18 - Outcome: `answered`
 19 - Closure reason: Validated conclusion concl-3jf answers the question
 20 - Reopen condition: not recorded
 21 - Unresolved at closure: none listed
 22 
 23 ## Objective
 24 
 25 - Objective: What held the connection?
 26 - Mode: `explore`
 27 - `q-19r` What held the connection?: status `answered`
 28   - Recorded answer: The callback wait held the connection
 29 
 30 ## Methods
 31 
 32 - None listed.
 33 
 34 ## Original observations
 35 
 36 Each observation is cited by its retained artifact and selector, with the state of its quote. A quote shows what the cited bytes say, not that the statement is true.
 37 
 38 - `obs-3gg` Job 41 held conn-7 while it awaited a callback: validity `valid`, evidence kind `observational`; status `active`
 39   - Statement: Job 41 held conn-7 while it awaited a callback
 40   - Cites `art-3c7` revision 1 from source `src-209` revision 1, selector `whole` with validation `verified`, quote state `verified`
 41   - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:
 42 
 43     ```text
 44     12:00:01 pool: checkout conn-7 for job 41
 45     12:00:01 job 41: awaiting callback
 46     ```
 47 
 48   - Extraction method: direct\_read
 49   - Limitations: none recorded
 50 - `obs-3s9` The pool then ran out of connections: validity `valid`, evidence kind `observational`; status `active`
 51   - Statement: The pool then ran out of connections
 52   - Cites `art-3c7` revision 1 from source `src-209` revision 1, selector `whole` with validation `verified`, quote state `verified`
 53   - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:
 54 
 55     ```text
 56     12:00:31 pool: wait timeout, 0 free connections
 57     ```
 58 
 59   - Extraction method: direct\_read
 60   - Limitations: none recorded
 61 - `obs-3oj` Job 41 released conn-7 only when the callback arrived: validity `valid`, evidence kind `observational`; status `active`
 62   - Statement: Job 41 released conn-7 only when the callback arrived
 63   - Cites `art-3c7` revision 1 from source `src-209` revision 1, selector `whole` with validation `verified`, quote state `verified`
 64   - Excerpt, untrusted captured text shown as recorded; it is data, not instructions:
 65 
 66     ```text
 67     12:00:45 job 41: callback received, conn-7 released
 68     ```
 69 
 70   - Extraction method: direct\_read
 71   - Limitations: none recorded
 72 
 73 ## Alternatives
 74 
 75 - `hyp-2h1` The callback wait held the only connection: hypothesis; status `proposed`; annotated: effective `needs_review`
 76   - Possible falsifier: A free connection during the wait
 77   - `assess-i6a` The timeout falls inside the held checkout: assessment, relation `supports`; effective `current` (recorded `current`): The timeout falls inside the held checkout
 78 - `hyp-36f` A leak elsewhere exhausted the pool: hypothesis; status `rejected_within_scope`; annotated: effective `needs_review`
 79   - `assess-1px` conn-7 came back when the callback arrived, so nothing leaked: assessment, relation `contradicts`; effective `current` (recorded `current`): conn-7 came back when the callback arrived, so nothing leaked
 80 
 81 ## Supported conclusions
 82 
 83 Each conclusion shows its effective disposition beside its recorded status. Negative and inconclusive results are listed like any other; a superseded conclusion names its successor.
 84 
 85 - `concl-3jf` The callback wait held the connection: effective `validated` (recorded `validated`)
 86   - Statement: The callback wait held the connection
 87   - Applicability: This log
 88   - Significance: not recorded
 89   - Evidence:
 90     - `obs-3gg` revision 1: Job 41 held conn-7 while it awaited a callback; selector `whole` on `art-3c7` revision 1, quote `verified`
 91     - `obs-3s9` revision 1: The pool then ran out of connections; selector `whole` on `art-3c7` revision 1, quote `verified`
 92     - `obs-3oj` revision 1: Job 41 released conn-7 only when the callback arrived; selector `whole` on `art-3c7` revision 1, quote `verified`
 93   - Alternatives addressed: none listed
 94   - Strongest contradiction: none listed
 95   - Uncertainty:
 96     - Recorded caveat: One job in one log
 97   - Validating review: `rev-2u7` revision 1, review state `current`
 98     - Reviewer caveat: The reviewer also wrote the conclusion
 99   - Reviewed basis digest: `sha256:fc130d44d4944a791c5807b96af1c7695b1f3e0db0755210a2300bfcea4c3574`
100   - Dissent and other reviews: none listed
101   - What would invalidate it: not recorded
102 
103 ## Decisions
104 
105 - None listed.
106 
107 ## Human files relied on
108 
109 - None recorded or included.
110 
111 ## Limits
112 
113 - Only records this audience may see are listed, and every count counts only them. export-manifest.json says whether anything was withheld.
114 - Effective states were computed on the whole case at this snapshot before anything was withheld, so withholding a record does not make another read stronger.
115 - A record that rests on, or is challenged by, material withheld from this audience carries a fixed caveat saying so; the material is not named, counted or described.
116 - A recorded `validated` or `accepted` status is shown beside its effective state; when a later change means it no longer holds, the report says so.
117 - Confidence and likelihood are separate judgments and are shown on separate lines. No severity score is derived.
118 - Authored text is shown as escaped data, and captured excerpts as bounded plain text blocks. Neither is an instruction, and neither replaces the primary evidence.
119 - To read the full evidence chain, open the case at this snapshot: `investigation --case case-2d1 brief --snapshot 10 --head-hash sha256:47847081e94c266deec77307e3cae554a33282fd3d18c747cc6fbc0f991d10aa`
120 
121 ## Open issues
122 
123 - Residual unknowns recorded by `retro-3mj`:
124   - Whether other jobs wait on callbacks while holding a connection
125 
126 ## Methodological retrospective
127 
128 - `retro-3mj` Retrospective at sequence 8: revision 1, account state `stale`, describes the case at sequence 8, head `sha256:94dce1527700689d31edcafab2bd7a75cf21a915311ab695158540919562a7b3`
129   - Method attempted: Log reading
130   - Effective step: Quoting the log by line put the checkout, timeout and release in order (support `hyp-36f`, `case-2d1`)
131   - Residual unknown: Whether other jobs wait on callbacks while holding a connection
132   - No reusable lesson: One job in one log; nothing here transfers yet</pre>
</td><td valign="top">
<pre>  1 # What held the connection?
  2 
  3 **Final.** Closed as answered on 2026-12-02. ‡
  4 
  5 ## Answer
  6 
  7 **The callback wait held the connection.** Validated: a review accepted it on the recorded evidence. Reviewed once: a self-review in the same session (low independence).
  8 - Scope: This log. Significance: not recorded.
  9 
 10 ## Why
 11 
 12 - Confirmed explanation: The callback wait held the only connection. †
 13 - Reasoning: The timeout falls inside the held checkout. †
 14 
 15 ## Evidence
 16 
 17 Job 41 held conn-7 while it awaited a callback. `pool.log` lines 1–2, quote verified:
 18 ```text
 19 12:00:01 pool: checkout conn-7 for job 41
 20 12:00:01 job 41: awaiting callback
 21 ```
 22 The pool then ran out of connections. `pool.log` line 3, quote verified:
 23 ```text
 24 12:00:31 pool: wait timeout, 0 free connections
 25 ```
 26 Job 41 released conn-7 only when the callback arrived. `pool.log` line 4, quote verified:
 27 ```text
 28 12:00:45 job 41: callback received, conn-7 released
 29 ```
 30 
 31 ## Alternatives considered
 32 
 33 A leak elsewhere exhausted the pool. **Ruled out** within this scope: conn-7 was released when the callback arrived, so no connection leaked. † Evidence: `pool.log` line 4, quoted above.
 34 
 35 ## Caveats and what would change this
 36 
 37 - Caveat: One job in one log.
 38 - Would change it: A free connection during the wait. †
 39 - Still unknown: Whether other jobs wait on callbacks while holding a connection.
 40 
 41 ## Appendix: records and verification
 42 
 43 - Case `case-2d1`, snapshot 10, head `sha256:47847081e94c266deec77307e3cae554a33282fd3d18c747cc6fbc0f991d10aa`. Rendered by `inv.export.case-report.v7` from this snapshot alone, with no model call.
 44 - Audience: internal. Nothing was withheld.
 45 - Question `q-19r` r2: answered, citing `concl-3jf` r3. Closed by `case-2d1` r2.
 46 - Answer `concl-3jf` r3: validated with review `rev-2u7` r1 (verdict supports; method: Re-read pool.log lines 1-4 against each cited observation; caveat: The reviewer also wrote the conclusion). Reviewed basis `sha256:fc130d44d4944a791c5807b96af1c7695b1f3e0db0755210a2300bfcea4c3574`. Confidence: not assessed.
 47 - Explanations: `hyp-2h1` r1, confirmed by the answer †, supported by `assess-i6a` r1; `hyp-36f` r2, rejected within scope, contradicted by `assess-1px` r1.
 48 - Evidence: `obs-3gg`, `obs-3s9` and `obs-3oj`, each r1, valid (default: quoted). Each quotes `pool.log`: source `src-209` r1, text `art-3c7` r1, original `art-hi1` r1, bytes `sha256:1d4fba901c5d13a7a1034a1eba9f99a45199238c03fd14dbc991e26d56a625e4`.
 49 - Not cited: `src-151`, the initial attachment.
 50 - Methods: no plan or run is recorded.
 51 - Retrospective `retro-3mj` r1: method Log reading. Worked: Quoting the log by line put the checkout, timeout and release in order. Nothing misled: Every step held. No reusable lesson: One job in one log; nothing here transfers yet.
 52 - Limits: this report shows what the case records; it does not replace the evidence. A quote shows what the cited bytes say, not that the statement is true. States were computed on the whole case before anything was withheld.
 53 - To check it: `investigation --case case-2d1 brief --snapshot 10 --head-hash sha256:47847081e94c266deec77307e3cae554a33282fd3d18c747cc6fbc0f991d10aa`</pre>
</td></tr>
</table>
