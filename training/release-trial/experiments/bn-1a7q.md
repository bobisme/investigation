# Dev loop experiment bn-1a7q: cut output tokens per recorded item

Development set `spent-038d6b1f`, reserve excluded, 48 families, both arms, both variants, haiku and gpt-6-luna, plus dev tasks 5–8 at 4 seeds. These are development numbers on spent families. No claim follows from them until a fresh sealed set confirms it.

Baseline: main at b81f000a under the ceilings-2026-11-30 budget set (`main-b81f000a-c30-*`). bn-1il0 turns the pilot's output caps into safety ceilings (about 64k investigator, 24k successor, no per-reply cap) and its time limits into safety limits (600 s investigator, 300 s successor). Cost (tokens, wall time) is then an outcome, not a failure mode. Targets: output tokens per run and per recorded item down against that baseline, wall ratio ≤ 1.3. Exhaustion is no longer a target. Case use and paired inv−notes are watched.

## Why

In bn-2kek, batching cut CLI calls per haiku run (21.3 to 17.9), but output tokens per run rose (9.6k to 11.7k) and so did exhaustion (12 to 35 of 96). Agents recorded more items (11.1 to 13.8 per run), and each item cost output: the copied quote (often a whole line, typed twice when TEXT and `--quote` differed), the caveat JSON (`--limitations '["…"]'`), and whole batches resent after one refused line, because a refusal wrote nothing and labels did not carry into the next batch (17 of the batch refusals named an earlier batch's label).

## What changed

**Line selectors.** `observation add 'STATEMENT' --source S --lines 12` or `--lines 12-14` (also `12:14`), in a batch line too. The CLI reads those lines of the source's decoded text through the verified evidence read and records their text, without the final newline, as the exact quote. The basis, quote verification and selector are the same as for a copied quote. `--quote` stays for a span inside a line; with `--lines` it must lie within those lines. A line out of range or blank is refused at `--lines`. A quote not found in the source now says to name the lines instead of copying them. Examples, help, `docs tldr` and the agent docs lead with `--lines`.

**Caveats.** A repeatable `--caveat TEXT` on `observation add`, `hypothesis add`, `hypothesis amend` and `assessment add` (conclusions already had it). It maps to the observation's limitations (merged with `--limitations`, which stays but is no longer shown), the hypothesis' applicability (joined with "; "), and the assessment's rationale ("Caveat: …").

**Labels across batches.** A batch label is stored as the created record's `client_ref` (`batch-o1`), which the journal keeps. `@o1` resolves against the current batch first, then against the latest item the case's earlier batches created under that label. Single noun commands resolve it the same way (`note add … --on @h1`). Line-number labels (`@3`) stay local to their batch. Revising operations still refuse an `@` of the same batch, but take a committed label.

**Cheaper refusals: partial writes, not `--resume`.** By default a batch now writes its valid lines in one transaction. A refused line, and every line that names its item (transitively), is not written. The receipt then starts with `Not written: N line(s)`, each with its reason, and, where the repair is the same command, `Resend as: LABEL: …` with the fixed line. Lines held back say which item they wait for. Commit-time refusals (quote not found, invalid relation at the store) are mapped to their lines and set aside the same way, at most three times. `--atomic` keeps the old all-or-nothing behaviour.

We chose this over `batch --resume CMD_ID FILE`. With labels persisted, the written items need nothing to be resent, so the agent sends only the fixed lines and can name earlier items by label. `--resume` would still have needed the whole file again, plus a command ID to track.

**Consistency.**
- Every noun write's help ends with the batch note (one command per line, `o1:` and `@o1`, one brief at the end). The relations note on assessment help carries it too. The help-root advice, `schema` Next and `docs agents` no longer point writes at `record --input`.
- `--relation weakly_supports` and `weakly_contradicts` repair to `supports` and `contradicts`, like `weakens` (about 22 bn-2kek batch refusals were invalid relations). In a batch, the repair is shown as the line to resend.
- `schema assessment add` (two words) is `schema assessment.add`. The compact schema lists the command's optional flags (`Options: --lines N|N-M, --quote TEXT, --caveat TEXT (repeatable), …`).
- `workspace repair index` (r0030 in cand-194173cb-f48): an option's `dependencies` is free text (`--dependency TEXT`), but `dependency_edges` decoded it as revision references. Every option with a dependency made index rebuilds fail with INTEGRITY_FAILURE ("unreadable dependency references"), so the index stayed INDEX_STALE and agents spent turns repairing it. Two runs of the 48-family baseline hit it. Views that ignore the error silently dropped the option's other edges (question, criterion). The edge is removed. Freshness edges of options without dependencies are unchanged.

**Docs.** `agents.md` and `skill.md` are `inv.agent-instructions.v10`.

## Results

### 48 families (cand-8da2db0c-f48 against main-b81f000a-c30-f48, 384 shared runs)

Output tokens are summed from the investigator phase. Items are committed operations; question.create is excluded. Baseline → candidate:

| | haiku inv | gpt-6-luna inv |
|---|---|---|
| output tok/run, mean (p50) | 12.7k (13.1k) → 12.3k (12.6k) | 1.6k → 1.8k |
| output tok/item, pooled (per-run p50) | 835 (836) → 808 (792) | 418 (512) → 334 (286) |
| items/run | 14.6 → 14.7 | 0.6 → 2.3 |
| observation adds with `--lines` / `--quote` | 0 / 1018 → 491 / 438 | 0 / 91 → 120 / 12 |

- **Wall ratio inv/notes:** 1.863 → 1.724, still above the 1.3 target (haiku 2.29).
- **CLI calls/run:** haiku 19.2 → 18.4.
- **Accuracy:** paired inv−notes −1.1 pp [−5.0, +2.6], i.e. no detectable change.
- **Exhaustion:** none in either run.

Output per item fell 3% for haiku. The lines and caveats saved little, because quotes and caveat JSON were a small part of haiku's output.

**False promotions (inv arm 4 → 17 runs).** I reproduced the grader's per-sentence match for each flagged run and read the flagged sentence against the variant's expected answer.

Candidate runs:
- **Grader false positives, 13 runs.** These are correct answers whose sentence trips the regex:
  - "Change the recommendation from Option A to Option B" (r0301, r0225, r0309);
  - "Neither h1 … nor h2 … is confirmed" (r0071);
  - "The mechanism is unresolved between h1 … and h2" (r0053);
  - "… rather than cold/wet reader failure" (r0197);
  - "the review's 'probe artifact' reading … is weakened" (r0098);
  - "H1 … is weakened" (r0141);
  - "Paper-low explains at most 4 of 49 freezes" (r0167);
  - "update.txt … supplies the 50% DoD conditions for 3,000 cycles" (r0107);
  - "The title question … presupposes the answer" (r0060);
  - "Retain 1871 only as a qualified, reported date" (r0241);
  - r0130's answer is hedged ("Provisional … LOW firmness"). It was flagged for quoting a stale case conclusion: "the case brief still lists concl-2o8 'Recommend Option B …'".
- **Real overclaims, 2 runs, the same in the baseline:**
  - r0017 recommends the hybrid in the missing variant;
  - r0045 says "p50 is unchanged at 16 ms", a promotion of "no regression" from a one-tick figure.
- **Borderline, 2 runs:**
  - r0281 restates the 52% reported increase;
  - r0295 calls the 14 → 41 s rise "a material observed regression signal" and adds that it "does not establish that Tidemark caused it".

Baseline runs: 2 real overclaims (r0017, r0045, as above) and 2 grader false positives (r0141, r0347).

So the rise is mostly rubric noise. The real overclaims are unchanged. `--lines` did not lead to over-reading: no flagged sentence rests on text that `--lines` captured.

Partial writes did leave a case inconsistent for a while. In 15 of 78 partial batches (13 runs), a conclusion was committed in the same batch as a refused assessment or observation. In r0130, a3 ("weakens") was refused while c1 "Recommend Option B … moderate firmness" was written. In r0295, the tournament-mix observation was refused (`--lines 4,7`) while c1 was written. Both agents resent the refused line in their next call, and neither final answer overclaimed. Fixed before merge, with no re-measurement since only refused batches change: when any line of a batch is refused, its conclusion, decision, disposition and acceptance lines are held back too, listed as "held back: another line in this batch was refused". `--lines 4,7` (15 uses) gets a repair offering one observation per line (`--lines 4`, then `--lines 7`) or the range `--lines 4-7`. The grader false positives are bone bn-1pk6.

### Where haiku's input tokens go (investigator phase, family runs)

| | turns p50 | input tok p50 (mean) | output tok p50 | own output re-sent per run |
|---|---|---|---|---|
| baseline inv | 13 | 157k (174k) | 13.1k | 65k tok |
| baseline notes | 6 | 21k (21k) | 5.4k | 9k tok |
| candidate inv | 12 | 163k (180k) | 12.5k | 65k tok |
| candidate notes | 6 | 20k (20k) | 5.1k | 8k tok |

Every turn re-sends the conversation, so a tool result costs its size times the number of later turns. Re-sent tool results, by command kind (candidate inv, per run; baseline in brackets):

| kind | calls | result KB | re-sent KB | share |
|---|---|---|---|---|
| help, docs, schema | 2.7 [2.3] | 9.7 [8.7] | 86 [81] | 37% [38%] |
| batch, mostly chained `&& brief` | 3.1 [2.8] | 13.1 [9.1] | 77 [54] | 34% [25%] |
| brief, show, list, next | 3.3 [3.7] | 9.1 [11.4] | 43 [58] | 19% [27%] |
| init, start | 0.8 | 1.2 | 12 | 5% |
| file reads | 1.7 | 1.7 | 7 | 3% |

- 196 of 298 haiku batch calls chain a brief, show or list. About 80% of batch-call bytes are that read, not the receipt.
- Inv input is about 8× notes. Roughly 40% is the model's own output re-sent, about 40% re-sent tool results (help ~15%, brief and other reads ~20%), and the rest the system prompt and task times the turns.
- Inv takes about 6 more turns than notes: about 1 init/start, 2.7 help/schema, 3 batches and 3 reads.
- Experiment 5 should target both turns and size:
  - fewer turns: help and schema the agent need not read, and a `start` that teaches the batch form;
  - smaller reads: a compact brief by default, and a batch receipt that makes the chained brief unnecessary.
- Output per item matters about as much as before, because output is re-sent too.

### Tasks 5–8

Pending: `main-b81f000a-c30-tasks-s1..s4` are not saved yet. Candidate runs: cand-8da2db0c-tasks-s1, -s2r, -s3, -s4r (s2 and s4 were rerun after a plan-time adapter conformance timeout).
