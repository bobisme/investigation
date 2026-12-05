# ADR 0036 – `search --under` ranks a thread's records by meaning; an any-word ranking comes first

Proposed with bn-2311, 2026-12-04, by the lead under the owner's delegation; amended with bn-1af1 the same day (model comparison, item 3) and bn-eua9 (English only for now; the model is swappable). **Rejected for meaning ranking with bn-1ut5, 2026-12-04; the any-word ranking (item 2) stands.** See "Outcome" at the end. Uses the "optional later" clause of plan §8.4. Keeps ADR 0007 (v1 contracts change only by addition). [Probe output](0036-evidence/) · [Thread walk](../../crates/investigation-core/src/thread.rs) · [Search](../../crates/investigation-cli/src/search.rs) · [Dogfood note](../../notes/dogfood/2026-12-03-query-scope.md)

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
3. Static-embedding models do well on the full question sentence but badly on the short keyword queries agents type. A second probe (amendment, bn-1af1) compared six models on the same corpus and thread, with the 30 q13 and 25 q14 queries and grep word lists Haiku typed (trial-ID-only queries left out), on a CPU in float32 ([output](0036-evidence/semprobe3-out.txt)). Answer ranked first in the thread, and in the top three:

   | Model | Kind, size, license | q13 1st / top 3 (of 30) | q14 1st / top 3 (of 25) | q13 sentence, thread / case |
   | --- | --- | --- | --- | --- |
   | all-MiniLM-L6-v2 (2021) | transformer, 22M, Apache-2.0 | 27 / 27 | 18 / 21 | 1 / 11 |
   | granite-embedding-small-english-r2 (2025) | transformer, 47M, Apache-2.0 | 11 / 27 | 18 / 21 | 1 / 35 |
   | bge-small-en-v1.5 | transformer, 33M, MIT | 17 / 27 | 8 / 22 | 3 / 44 |
   | potion-base-8M | static, 8M | 6 / 17 | 15 / 20 | 1 / 47 |
   | potion-retrieval-32M | static, 32M | 0 / 7 | 5 / 9 | 5 / 360 |
   | static-retrieval-mrl-en-v1 | static | 0 / 0 | 1 / 6 | 12 / 773 |

   Newer and higher-scoring on public benchmarks does not mean better here. The three small transformers put the answer in the top three for about nine queries in ten. The static models do not.

Limits of the evidence: one synthetic case, paraphrases written by the same author as the fixture, English only, and ranks, not agent answers.

**Decision.**

1. *Scope.* Ranking by meaning applies only to `search WORDS --under ID`. Search over a case or over all cases stays FTS5, as plan §8.4 says. We look again when real threads grow past a few hundred records.

2. *An any-word ranking comes first and needs no model.* When a scoped search finds no record that has every word, it ranks the thread's records by BM25 over any of the words and says so in the count line, for example `0 records have every word; 25 under q-iz8 ranked by any word`. This ships first, on its own bone, and is the fallback when no model is present.

3. *A small transformer encoder, run in pure Rust.* Static embeddings were the first choice and are rejected by evidence item 3: they fail on the keyword queries agents type. The model is a small BERT-family encoder (tens of millions of parameters, Apache-2.0 or MIT). all-MiniLM-L6-v2 ranked best in the probe; granite-embedding-small-english-r2 and bge-small-en-v1.5 come next and stay candidates. The paraphrase set of item 8 picks among them. Inference runs in a pure-Rust crate (`candle` or `tract` are the ones to review), not through `ort`:
   - `ort` is a pre-release, and by default it downloads ONNX Runtime at build time, which breaks the offline, reproducible build (docs/packaging.md).
   - A pure-Rust runtime builds offline from the Cargo cache and adds no native library.
   - A thread is small: the program embeds at most a few hundred records and one query on a CPU, in about a second for this case. The shared GPU is not used.
   - On one build, the same bytes give the same ranking.

   *English only, for now.* The owner chose English (2026-12-04). all-MiniLM-L6-v2 was trained on English and does not rank other languages reliably. Multilingual encoders (for example paraphrase-multilingual-MiniLM-L12-v2, multilingual-e5-small, the Granite multilingual models) are about five times larger and are not tested here.

   *The model is swappable.* The program does not hard-wire one model. It accepts any installed encoder of the architecture it supports (a BERT-family encoder with mean pooling, and its WordPiece vocabulary), named by its SHA-256. Vectors are keyed by that digest (item 5), so installing another model re-embeds on the next scoped search, and the count line and JSON name the model that ranked (item 6). A later multilingual model, or a better English one, then needs no format change.

   The WordPiece tokenizer is implemented in the crate if a review of the `tokenizers` crate's dependency graph finds native code (bones hit a C runtime conflict from `esaxx-rs` on Windows). The dependency review in docs/dependencies.md applies to whichever runtime is chosen.

4. *No network.* The program never downloads a model. A model is a file the operator installs, verified by its SHA-256, at a path named in the workspace configuration or by an install command. A release can offer the model as a separate archive. When no model is installed, scoped search uses item 2 and prints one line that says so.

5. *Derived data only.* Vectors live in the rebuildable index, keyed by record revision and model digest. They are never in the journal. `repair index` rebuilds them. Nothing else depends on them: not identity, correctness, deduplication, gaps, freshness or reports (plan §8.4).

6. *What a reader sees.* A ranking changes order, not content. The count line names the ranking (`ranked by meaning, model all-MiniLM-L6-v2`). Results stay pointers, and verification still needs `show` or a source read. JSON adds `ranking` (`all_words`, `any_word` or `meaning`) and `model_sha256`, additive under ADR 0007.

7. *Not decided here.* We do not add a hybrid in scoped search (item 2 of the evidence). We do not add ranking by meaning to case-wide search or to `NOUN list`. We do not add similarity thresholds: a thread is small, so the reader gets the whole ranked thread up to `--limit`.

8. *Acceptance.* This ADR is accepted only if both of these hold:
   - In the query-test harness, 48 sessions (q11 to q16, Haiku and gpt-6-luna, 4 repetitions) with item 2 and then items 2 and 3 show a gain on q13 and q14 over part 9 (Haiku 20/24, gpt-6-luna 19/24), with no loss on q11, q12, q15 or q16 beyond the measured run-to-run spread (about 3 of 24).
   - A paraphrase set of at least 20 questions over at least three threads, taken where possible from real dogfood cases, shows the same thread-level ranking result.

   If item 2 alone closes the gap, item 3 stays proposed.

**Consequences.** A scoped search no longer ends at "0 of 0" for a paraphrase. The product keeps working with no model, with no network and with no GPU. The cost is a model file to install and verify, a derived vector table, and a second ranking that tests must cover with and without the model. The bones crates (`bones-search`) show the cache, freshness-by-content-hash and fallback patterns. We reuse those patterns, not its download-on-first-use or its fusion.

**Outcome (bn-1ut5, 2026-12-04).** Item 3 is rejected; items 1, 2 and 4–7 that concern the any-word ranking stand as shipped (bn-nax4, bn-2xmd).

- **The synthetic case could not decide it.** Part 11 (48 sessions, hint plus model) moved Haiku's q13 and q14 from 6 of 8 to 7 of 8, inside run-to-run spread, and Luna never ran a scoped search.
- **The first large real case decided it against the model.** Case `case-cf6` records frankensearch's relevance ledger in seven sessions; its question thread holds 533 records, seven times the largest earlier real thread. A blind set of 48 questions, written from the ledger alone, was searched in the thread as sentences and as keyword queries ([output](0036-evidence/fs-quality-out.txt), [set](0036-evidence/fs-quality-set.json), [script](0036-evidence/fs-quality-probe.py)). Any-word ranking put the answer in the top 10 for 34 of 46 queries in both forms; MiniLM for 23 and 25. Paired, MiniLM found an answer any-word missed 7 times, and missed one any-word found 27 times.
- **Why, as far as the probe shows.** The thread is dense with records on the same topic, assessments and hypotheses that restate an observation in general words. A meaning ranking puts those near-paraphrases first; a distinctive shared word (a dataset, a component) still picks out the one observation.
- **What was built is kept, not merged.** The `investigation-embed` crate and the vector cache were never merged; the bn-19hj workspace was removed on the owner's word, and its five commits are kept outside the repository as a git bundle and patches in the query-scope dogfood evidence (`bn-19hj.bundle`). Reopen only with a real thread where any-word ranking fails and a probe on it shows a model ahead.
