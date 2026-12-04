# ADR 0036 – `search --under` ranks a thread's records by meaning; an any-word ranking comes first

Proposed with bn-2311, 2026-12-04, by the lead under the owner's delegation. Not accepted until the session test in item 8 passes. Uses the "optional later" clause of plan §8.4. Keeps ADR 0007 (v1 contracts change only by addition). [Probe output](0036-evidence/) · [Thread walk](../../crates/investigation-core/src/thread.rs) · [Search](../../crates/investigation-cli/src/search.rs) · [Dogfood note](../../notes/dogfood/2026-12-03-query-scope.md)

**Problem.** An agent must often find one record whose words differ from the words of its question. The query-scope work (bn-34a9, bn-2wg5, bn-2x13, case `case-28a`) measured this on a 3,060-record case with six questions, two of them paraphrases:

- q13 asks for the observation that says "no job exceeded its clock limit, none died, and no log was cut short". The record says "No notes run in either trial timed out, crashed or had a truncated shell output".
- q14 asks for "previous experiments, executed during an identical overnight window, [that] produced different scores". The record uses other words.

`--under ID` cut the case from 1,606 observations to the 25 in the question's thread. After that, and after the root title and the harness fix, Haiku answered 20 of 24 (part 9). All four misses were q13: Haiku filtered the 25 rows with grep for the question's words, and no word matched. Today's `search` gives no help, because it needs every word to match. Inside the thread, the q13 and q14 queries Haiku typed return "0 of 0". Across the case, the few that match find only `obs-2yx8f`, a near-copy in another line of work that uses the question's words; Haiku gave that decoy as its answer in part 8.

**Evidence.** An offline probe (no agent sessions) ranked the 1,606 observations with the models that bones already uses ([output](0036-evidence/semprobe-out.txt)). Rank of the answer (1 is best):

| Query | Scope | BM25 | MiniLM-L6 | potion-base-8M | RRF (BM25 + MiniLM) |
| --- | --- | --- | --- | --- | --- |
| q11, q12, q15, q16 sentence | thread | 1 | 1 | 1 | 1 |
| q13 sentence | thread | 16 | 1 | 1 | 5 |
| q14 sentence | thread | not found | 1 | 1 | 5 |
| q13 sentence | case | 428 | 12 | 47 | 39 |
| q14 sentence | case | not found | 5 | 35 | 30 |

With Haiku's own 32 q13 queries and grep word lists, MiniLM ranks the answer first in the thread for 26 of them, and 7th to 836th in the whole case ([output](0036-evidence/semprobe2-out.txt)). So:

1. In a thread, a ranking by meaning finds the paraphrased record. In the whole case it does not: near-copies in other lines of work rank above it. This is the lesson of part 5 again: scope first, then rank.
2. The bones hybrid (reciprocal rank fusion of lexical and vector lists) is worse than vectors alone in a thread: the lexical list pulls the answer down from 1st to 5th.
3. A static-embedding model (potion-base-8M) does as well as the transformer in a thread.

Limits of the evidence: one synthetic case, paraphrases written by the same author as the fixture, English only, and ranks, not agent answers.

**Decision.**

1. *Scope.* Ranking by meaning applies only to `search WORDS --under ID`. Search over a case or over all cases stays FTS5, as plan §8.4 says. We look again when real threads grow past a few hundred records.

2. *An any-word ranking comes first and needs no model.* When a scoped search finds no record that has every word, it ranks the thread's records by BM25 over any of the words and says so in the count line, for example `0 records have every word; 25 under q-iz8 ranked by any word`. This ships first, on its own bone, and is the fallback when no model is present.

3. *Static embeddings, not a transformer runtime.* The model is a static token-embedding model of the model2vec kind: a table lookup, a mean and a cosine, in plain Rust. Reasons:
   - It needs no native runtime. `ort` is a pre-release, and by default it downloads ONNX Runtime at build time, which breaks the offline, reproducible build (docs/packaging.md).
   - It is small (tens of MB) and fast on a CPU. The shared GPU is not used.
   - The same build gives the same ranking for the same bytes.
   - In the probe it ranked as well as MiniLM in a thread.

   The tokenizer is implemented in the crate if a review of the `tokenizers` crate's dependency graph finds native code (bones hit a C runtime conflict from `esaxx-rs` on Windows). Before implementation, a current survey picks the model: the names above come from what bones ships, not from a survey.

4. *No network.* The program never downloads a model. A model is a file the operator installs, verified by its SHA-256, at a path named in the workspace configuration or by an install command. A release can offer the model as a separate archive. When no model is installed, scoped search uses item 2 and prints one line that says so.

5. *Derived data only.* Vectors live in the rebuildable index, keyed by record revision and model digest. They are never in the journal. `repair index` rebuilds them. Nothing else depends on them: not identity, correctness, deduplication, gaps, freshness or reports (plan §8.4).

6. *What a reader sees.* A ranking changes order, not content. The count line names the ranking (`ranked by meaning, model potion-base-8M`). Results stay pointers, and verification still needs `show` or a source read. JSON adds `ranking` (`all_words`, `any_word` or `meaning`) and `model_sha256`, additive under ADR 0007.

7. *Not decided here.* We do not add a hybrid in scoped search (item 2 of the evidence). We do not add ranking by meaning to case-wide search or to `NOUN list`. We do not add similarity thresholds: a thread is small, so the reader gets the whole ranked thread up to `--limit`.

8. *Acceptance.* This ADR is accepted only if both of these hold:
   - In the query-test harness, 48 sessions (q11 to q16, Haiku and gpt-6-luna, 4 repetitions) with item 2 and then items 2 and 3 show a gain on q13 and q14 over part 9 (Haiku 20/24, gpt-6-luna 19/24), with no loss on q11, q12, q15 or q16 beyond the measured run-to-run spread (about 3 of 24).
   - A paraphrase set of at least 20 questions over at least three threads, taken where possible from real dogfood cases, shows the same thread-level ranking result.

   If item 2 alone closes the gap, item 3 stays proposed.

**Consequences.** A scoped search no longer ends at "0 of 0" for a paraphrase. The product keeps working with no model, with no network and with no GPU. The cost is a model file to install and verify, a derived vector table, and a second ranking that tests must cover with and without the model. The bones crates (`bones-search`) show the cache, freshness-by-content-hash and fallback patterns. We reuse those patterns, not its download-on-first-use or its fusion.
