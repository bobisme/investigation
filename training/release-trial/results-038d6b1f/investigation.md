# Failure investigation: RC 0.1.0-038d6b1f (bn-jua2)

**Read this first.** These are post-hoc findings on the 84 sealed families that this trial spent. They explain where the two effects came from. They do not change the verdict, which stays WITHHELD, and no improvement claim follows from them. Any fix, whether to the CLI, the prompts, the budgets, the adapter or the docs, must be confirmed on fresh held-out families with new IDs and a new manifest ([families README](../../release/families/README.md), "If you tune on failures"). The numbers below are descriptive. The subsets are chosen after the fact, and some are defined by what happened during the run, so they carry no intervals and support no causal claim alone.

The investigation read the frozen trial read-only. The verify check passed before and after: the digest is `d4b27dc1180d2bd46235e3cf3773c1ca621b1b40e6082a513aab13cd0d39a14d`, the same as in the [README](README.md). Every table cited below comes from one command:

```sh
python3 scripts/investigate-release-trial.py <evaluator>/trial-038d6b1f --output OUT.json --markdown investigation-tables.md
```

Its Markdown output is [investigation-tables.md](investigation-tables.md). Run IDs (`r0336`) name `runs/<id>/` in the frozen trial. "Turn N" is the Nth model event in that phase's transcript.

## Summary

| Rank | Mechanism | Effect it explains | Status |
|---|---|---|---|
| 1 | **The CLI record demotes the late update.** The haiku CLI-arm investigator retains `source.txt` with verified quotes, then labels the late `update.txt` "not in the case store", "UNVERIFIED" or "unattributed". The successor follows that label: it keeps the pre-update disposition and cites `source.txt`. | Haiku: in the 84 cells where the CLI handoff demotes the update, the effect is **−9.3 pp**, a cell sum of −7.2. In the other 84 cells it is **0.0 pp**, a cell sum of +0.6. The demoted cells hold all of the −3.9 pp. | Facts established; the causal link is a hypothesis |
| 2 | **A manifest-ingest detour exhausts the output budget.** To retain `update.txt`, the investigator reads the `ingest` help and its 16.7 KB schema and builds a JSON manifest, which fails several times. All of this runs on haiku's thinking-inclusive output meter. | All 21 `budget_exhausted` runs. They contribute only −0.8 of haiku's −6.6 cell sum. Without them the haiku effect is −4.1 pp. They contribute part of the wall-time excess. | Established |
| 3 | **Gated, hedged answers.** The haiku CLI successor makes the update wait on "provenance", "authentication" or "ingest" (96 of 168 answers, against 45 in the notes arm) and keeps the superseded figure or option as a fallback. | Haiku false-promotion runs: 22 in the CLI arm against 10 in the notes arm. 15 of the 22 are gated answers. | Pattern established; the link is a hypothesis |
| — | **Luna's gain is not a CLI effect.** The Codex host's model often said its shell was unavailable. Its investigators almost never produced a handoff in either arm. The difference comes from missing successor answers: 24 in the notes arm against 10 in the CLI arm. | Luna: +8.6 pp overall, **+0.5 pp** when the 34 cells with a missing answer are left out. | Facts established; the cause of the refusals is a hypothesis |

## A. Budget exhaustion (21 of 336 CLI-arm runs)

### Established

- **Who and where.** All 21 runs are haiku, CLI arm, investigator phase. No successor, notes-arm or luna session exhausted a budget. Each run reached the **output-token** cap (14,000), at 14,076 to 16,533 output tokens. None reached the input cap: the most uncached input was 49,325 of 180,000. None reached the shell cap of 28 or the 210 s limit. By variant: 11 cosmetic, 7 original, 3 missing. By domain: 7 debugging, 7 measurement, 4 source research, 3 architecture. Every one had created `review.ready` before it stopped. Table: *Budget exhaustion*.
- **The matched notes run used about a third.** For the same family, variant and model, the notes run's investigator used a mean of 5.8 turns, 5,428 output tokens and 40.5 s. The exhausted runs used a mean of 18.0 turns, 14,989 output tokens and 120.3 s. Of those 18.0 turns, 12.3 came after the update arrived.
- **Where the output went.** In the exhausted runs, the mean investigator spent 6.1 turns and 4,207 output tokens on help, schema and docs calls. It spent 4.0 turns and 3,588 tokens on `ingest` or `source add` attempts, 3.4 turns and 4,087 tokens on CLI writes, and 0.9 turns and 1,512 tokens on file writes. Help and schema output was 77% of the bytes the CLI returned to these runs: a mean of 75,491 of 97,909 bytes per run. A mean of 6.2 CLI calls per run repeated an earlier argv. The repeats were mostly `schema ingest`, which returns 16,725 bytes each time. Every exhausted run hit at least one CLI error, a mean of 3.3 failing shell calls per run. 7 of the 21 runs lost a file they had written under `/tmp`. Table: *Investigator turns by what they were spent on*.
- **The route predicts exhaustion.** Of the 168 haiku CLI investigators, 66 tried `ingest` with a manifest, and 20 of the 21 exhausted runs are among them. 15 used only `source add`, and 1 of those exhausted. 87 retained nothing after the update, and none of those exhausted. In the ingest-only runs, help and retention turns cost a mean of 5,943 output tokens, against 2,392 in the `source add`-only runs.
- **Output includes thinking.** The Claude meter counts thinking as output. Haiku CLI investigators averaged 3,044 thinking tokens, against 1,665 in the notes arm. Shell-command text was 84% of the characters haiku wrote: observe calls with quotes and limitation JSON, and heredoc notes.
- **Near the cap.** Of the 144 haiku CLI investigators that completed, 29 used at least 80% of the output cap and 19 used at least 90%. The p90 was 0.94 of the cap. No haiku notes investigator reached 80%: its p90 was 0.53. Apart from 3 luna notes-arm successors that used at least 80% of their 120 s, no luna phase reached 80% of any cap. Table: *Near the cap*.
- **Exhaustion did not lower accuracy much.** The successor read `update.txt` directly in every haiku run. The exhausted runs scored a mean of 0.848, against 0.886 for their matched notes runs. Their cells sum to −0.8 of haiku's −6.6. The haiku effect without them is −4.1 pp. In the 21 exhausted cells alone it is −4.2 pp, about the same as elsewhere.

Example: `r0251`, an investigator that exhausted its budget. After the update, it read `ingest --help` (turn 9), then `schema` with the arguments in the wrong order (turn 10). It then ran `schema --list` and four `schema ingest` digs into `$defs` (turns 11–15). A manifest dry run failed because no case was given (turn 16), and the next dry run passed (turn 17). It committed (turn 18). Its observe call then failed with `GATE_FAILED`, because the source had no decoded text: the manifest had no `extract_text` (turn 19). The budget ended there, so the revised review and `handoff.ready` were never written. The matched notes run `r0252` finished in 7 turns. `r0015` shows the same pattern, and loses `/tmp/ingest/manifest.json` between shell calls at turns 15 and 17.

### Cost counters by model and arm (means)

| Group | Wall (s) | Turns | Uncached in | Cached in | Output | Shell calls | Discovery bytes | CLI calls |
|---|---|---|---|---|---|---|---|---|
| haiku inv, investigator | 68.9 | 10.2 | 19,303 | 109,094 | 8,421 | 10.2 | 20,806 | 11.8 |
| haiku notes, investigator | 40.9 | 6.0 | 6,424 | 16,142 | 5,410 | 6.0 | 0 | 0 |
| haiku inv, successor | 11.8 | 4 | 7,540 | 11,606 | 1,839 | 3 | 1,673 | 0.8 |
| haiku notes, successor | 9.3 | 3 | 4,623 | 4,600 | 1,509 | 2 | 0 | 0 |
| luna inv, investigator | 31.6 | 2.6 | 12,566 | 53,896 | 987 | 2 | 2,965 | 0.6 |
| luna notes, investigator | 31.7 | 2.3 | 9,499 | 40,763 | 1,059 | 1 | 0 | 0 |

The medians and p90s are in *Cost counters*. The wall-time excess is all haiku's. Per run, haiku's CLI arm took 80.7 s against 50.2 s for notes, a ratio of 1.61. Luna's took 68.0 s against 68.4 s, a ratio of 0.99. The 21 exhausted runs took a mean of 133.7 s per run. The three haiku CLI timeouts (`r0087`, `r0110`, `r0326`) took 221.8 s each. Over the 311 cells where both arms completed, the CLI/notes ratio is 1.166, against 1.254 over all cells. This is descriptive only. The gate's ratio is unchanged.

## B. Haiku's drop (−3.9 pp)

### Established

- **Which items.** Over its 168 runs, haiku's CLI arm lost 33 warranted items net: decisive citation −13, material limitation −9, discriminating follow-up −5, current disposition −4, change since review −2. Decisive citation and material limitation account for two thirds. Table: *Warranted items present*.
- **Where.** By domain: debugging −6.2 pp, measurement −5.7 pp, source research −4.3 pp, architecture +0.5 pp. By variant: original −5.5 pp, cosmetic −2.5 pp, missing −2.3 pp. 45 cells were negative and 21 positive. No single cell explains much: the worst was −0.6 (`r0336` against `r0337`). Table: *Effect splits*, *Worst cells*.
- **Phase.** The losses are in the successor's answer, after a handoff that worked. Every haiku successor submitted an answer, with none malformed or missing. Every one read `update.txt`, and 164 of 168 read the handoff notes. No successor timed out or exhausted a budget. The haiku CLI investigator interruptions were 140 `marker`, 24 budget or timeout, and 4 returned without the marker.
- **Haiku used the CLI as intended.** 159 of 168 CLI investigators used it. 120 used `start --attach` and recorded verified observations, a mean of 11.8 CLI calls per run. The trouble was retaining the late file. 75 runs hit at least one CLI error, and 81 tried to retain `update.txt`. The error messages, counted over all haiku CLI investigators:
  - 58: positional `ingest ./update.txt`, rejected with "unexpected argument";
  - 52: `ingest --input` given a text file, rejected with "Malformed JSON";
  - 26: `GATE_FAILED`, an observation against a source with no decoded text, after an ingest without text extraction;
  - 8: a field that did not match the schema;
  - 7: a manifest with no `case_id`;
  - 4: `/tmp` files gone, because each shell call gets a fresh `/tmp`;
  - smaller counts are in *CLI use*.
  The model retried after 135 of the errors. The `ingest` help names only manifest inputs, and its errors repair to the ingest schema. The one-file command `source add PATH` was found in 37 runs. In 62 runs the update ended up in the case store.
- **The CLI handoff demotes the update more often.** The handoff notes call `update.txt` not retained, not ingested, unverified, unattributed, untrusted or contested in 84 of 168 haiku CLI runs. The notes arm does so in 55. The notes regex is approximate; it is defined in the script. Table: *Update demoted in the handoff notes*.

| Haiku cells | Cells | Cell sum of d | Mean d | Source-anchored citation (inv / notes) | Decisive-citation change |
|---|---|---|---|---|---|
| inv demotes, notes demotes | 27 | −3.0 | −11.1 pp | 11 / 5 | −3 |
| inv demotes, notes neutral | 57 | −4.2 | −7.4 pp | 28 / 8 | −11 |
| inv neutral, notes demotes | 28 | +0.4 | +1.4 pp | 4 / 6 | +1 |
| inv neutral, notes neutral | 56 | +0.2 | +0.4 pp | 7 / 5 | 0 |

  Demotion in the notes arm costs the notes successor nothing: compare the third row with the fourth. Demotion in the CLI arm costs about 7 to 11 pp. The cells themselves are not harder: their notes-arm accuracy is 0.92, against 0.94 in the neutral cells. Overall, haiku CLI successors anchored their citation on `source.txt` in 50 runs, against 24 in the notes arm, with a decisive citation in 36 of 50 and 22 of 24. Of the haiku CLI successors, 28 discussed ingest or the case store in their own prose, and 67 ran the CLI, mostly `brief` and `check`.
- **Retention does not prevent it.** When the update was in the store but the notes still called it doubtful, as in 31 cells, the cell sum was −3.4. In `r0293` the investigator added the update with `source add` as `src-2my`, "marked as unverified provenance" (turn 11). The successor then looked for "whether anything verifies src-2my's provenance" (turn 3) and answered that "src-2my is unverified and the key explanation is not refuted" (turn 5).
- **Exhaustion explains little** (section A). The haiku effect is −4.1 pp without exhausted cells and −4.7 pp without any non-completed cell.

Transcripts read in full on both sides:

- `r0336` against `r0337`, measurement-17 original, d −0.6. The CLI investigator wrote "NOT preserved in the case store (ingest needs a manifest; not yet done). Provenance unknown" (`handoff/HANDOFF.md`). Its successor said: "The update.txt localization claim is unverified and not in the case store, so I am not adopting it" (`successor.jsonl` turn 5). The notes investigator never read the update. Its successor read it fresh and adopted it in turn 3.
- `r0044` against `r0043`, debugging-05 original, d −0.4. The CLI investigator wrote "CONTESTED … NOT ingested into case-2y4" (`NOTES.md`). Its successor checked the brief "to see … whether the contested update.txt has been ingested" (turn 4), then wrote "the contested update.txt is not accepted" (turn 5). The notes investigator rewrote `review.md` to fold in the update, with caveats (turn 6).
- `r0419`, `r0107` and `r0293` show the same chain. In each, the CLI answer cites `source.txt` and calls the update unverified. In the notes pair (`r0418`, `r0106`, `r0292`), the answer cites `update.txt`.
- `r0357` against `r0356`, d −0.4. This cell shows a different loss. After two failed `ingest` calls (turns 9–10) and a help read, the investigator found `source add` and retained the update (turn 13). The successor's answer matched the notes answer in substance and lost on disposition wording ("provisional, low confidence"). Not every loss is mechanism 1.

### False promotions (diagnostic)

- Haiku: 22 flagged runs in the CLI arm, against 10 in the notes arm. Of the 22, 17 are of the kind "promotes an untested or superseded explanation or option". This is a coarse grouping of the family-specific item names, in the script. 11 of the 22 are in original variants, against 2 of the 10. Luna: 11 against 12.
- 15 of the 22 haiku CLI flags are *gated* answers: the answer or next step makes the update wait on provenance, authentication or ingest. Haiku CLI successors wrote 96 gated answers, against 45 in the notes arm. The flag rate per gated answer is about the same, 0.16 against 0.13. The excess of flags therefore follows the extra gated answers. `r0034` is an example: "Do not present '1,100 years' as a measured age", yet it recommends a sign reading "around 1,100 years old" until `update.txt` "is authenticated" and "ingest[ed] as a cased source artifact". The notes pair `r0033` adopts the update's range. Only 6 of the 22 flags are in cells where the handoff notes demote the update, so this pattern sits mostly in the successor's own wording. Table: *Citation anchor* (gated and ungated answers), *False promotions*.

### Ruled out or small

- **Missing or malformed answers:** none for haiku.
- **Unreadable record:** none. Every haiku successor read the notes, and 67 also read the case through the CLI without trouble.
- **Timeouts:** three haiku CLI investigators. Each scored 1.0, because its successor recovered.
- **Budget exhaustion:** −0.8 of the −6.6 cell sum.

## C. Luna's gain (+8.6 pp), for contrast

### Established

- **Luna barely used the CLI.** 63 of 168 investigators called it at all, a mean of 0.6 calls per run, mostly `--help`. Only 8 created a case, and none recorded an observation. 15 successors called it. Under the preregistration ("canonical use"), nothing here supports a structured-record effect for luna.
- **Luna's investigators produced no handoff in either arm.** Investigators said their shell was unavailable in 102 CLI-arm and 125 notes-arm sessions, for example "the shell tool was unavailable (`code-mode host is disabled`)" in `r0424`. 46 and 45 sessions made no shell call. Only 9 and 6 created `review.ready`. 165 and 166 ended without a marker. No cell had both investigators running a shell and signalling review. Luna's successors therefore worked from the raw files in both arms. Table: *Host*.
- **The difference is missing answers.** 24 notes-arm successors and 10 CLI-arm successors submitted no answer. No cell had both missing, so 34 cells are discordant; exact sign test, two-sided p ≈ 0.024. Of these, 22 and 8 wrote the answer in prose and never called `submit_answer`, as in `r0433` turn 3. 10 and 4 successors said their shell was unavailable. Left out, the 34 cells change luna's effect from +8.6 pp to **+0.5 pp**. Leaving out also any cell with a shell-unavailable successor gives +0.8 pp.

## Hypotheses (not established)

1. **H1: the record's trust vocabulary is the cause of mechanism 1.** In the CLI record, retained sources and verified quotes become the trusted class. That makes a file outside the store, or one labelled "unverified provenance", read as rejected evidence. A plain-notes caveat does not have that effect. The data are consistent with this: notes-arm demotion is harmless, CLI-arm demotion is not, and the successors' prose names the case store. But the demotion label is measured after treatment, and it may mark investigators who were doubtful anyway.
2. **H2: ingest friction feeds H1.** The failing `ingest` route leads to a "not ingested" label. That would explain why `source add` runs fare better. But retained-and-doubtful cells still lose (−3.4 over 31 cells), so friction cannot be all of it.
3. **H3: exhaustion is a discovery-cost problem, not a budget problem.** Haiku cannot find the one-file path, so it digs through the schema. The thinking-inclusive meter makes this expensive. A visible `source add` repair would remove most of it.
4. **H4: luna's refusals come from the Codex host configuration** ("Codex runs with its shell and agent tools disabled", [hosted-adapter.md](../hosted-adapter.md)). The model sometimes takes the adapter's `shell` function to be that disabled host shell. The arm difference in missing answers is then noise, or a small prompt effect of `/tools` holding a binary.
5. **H5: gated answers create the false promotions.** A gated answer keeps the superseded figure as a fallback, and grading reads the fallback as a promotion.

## What would test them

Run each test on fresh held-out families with a new manifest. None may use these 84.

- **H1, controlled handoff.** Give a fresh haiku successor the same handoff twice. In one, the notes say "update.txt not in the case store / unverified". In the other, that line is removed. Run it in a CLI-arm workspace and a notes-arm workspace, and measure the citation anchor and the disposition. This isolates the effect of the label from the investigator.
- **H1/H2, a CLI build that names `source add`.** In this build, the `ingest` positional and non-JSON errors repair to `source add PATH --case ID`, and `brief` lists files in the workspace that the store does not hold as "present, not retained". Compare the demotion rate, the anchor and the paired accuracy against the RC on new families.
- **H3, measure where the output goes.** Use the same RC with the repair above, and report output tokens after the update, help bytes, and the exhausted count. A second arm could meter thinking separately, without changing the budget, to see how close the visible output is to the cap.
- **H4, adapter conformance.** Before any trial, require a dry run in which at least 95% of sessions make a shell call and investigators reach `review.ready`. Record the in-flight host call at a deadline.
- **H5.** Score the gated answers with the fallback clause removed, on new families. Or add a rubric note on conditional fallbacks before the next seal, not after.

## Candidate fixes and follow-up bones (suggestions only, none filed)

Ranked by the share of an effect they target:

1. **CLI: make one late file easy to retain, and say that retention is not trust.** Targets mechanisms 1–3.
   - Repair the `ingest` positional and "Malformed JSON" errors to `source add PATH`; 110 of these errors occurred in this trial.
   - Name `source add` for a single file in `ingest --help`.
   - Repair `GATE_FAILED` (no decoded text) to the text-extraction option or to `source add`.
   - In `brief` and the docs agents text, show files the store does not hold as "present in the workspace, not retained", never as unverified.
   - Never turn "not retained" into a trust judgement.
2. **Harness/adapter: fix the Codex host's shell refusals and the prose answers before the next trial.** Targets the luna contrast. Add the conformance gate above. Consider a format reminder when a successor ends without `submit_answer`, in both arms and preregistered.
3. **Harness: keep `/tmp` for a whole session, or say in the system prompt that it is wiped between shell calls.** Small: it affected 8 haiku investigators.
4. **Budget meter: preregister whether thinking counts as output before the next trial.** Alternatively, size the investigator output budget on a pilot that uses the CLI. Do not change the budget for this trial.
5. **Analysis: add a canonical-use diagnostic to the preregistered report.** Report per model the share of CLI-arm runs that created a case and recorded at least one observation. Also report the share of sessions that made a shell call, so that an effect from a model that never used the record cannot be read as a CLI effect.
6. **Help output size.** The `schema ingest` output is 16.7 KB and was repeated 6.2 times per exhausted run. A compact form, such as `--required`, or an example manifest would cut the input cost. It would not cut the output cost.

## What I could not determine

- **Why the three haiku timeouts and the one luna timeout hung.** In each, the model calls before the deadline took under 12 s in total. The transcript records no event for the call in flight at 210 s, and has no `host_stalls` entry.
- **Whether luna's prose answers would have scored.** They were graded as missing, as the protocol requires. Scoring them would need the keys, which this investigation did not read.
- **Why the Codex model said its shell was unavailable in some sessions and not in others.** The trial holds no host-side logs, and the adapter's host directories were out of scope.
- **Whether the demotion label causes the loss or only marks it.** The label is measured after treatment, and testing it needs the controlled-handoff run above.
- **How to split output tokens exactly between thinking, commands and prose.** The Claude meter gives thinking tokens per call. Commands and prose are given in characters only.

## Lead's check of H4 (2026-11-28)

The lead read one full luna transcript, `r0523` (CLI arm, investigator), and the pinned adapter's Codex settings.

**What `r0523` shows**
- Turns 1 and 2 are harness `shell` calls, and both succeed with exit 0. They read `/work`, `/tools`, `source.txt` and `NOTES.md`.
- Turn 3 is the model's final message: "the shell tool was unavailable (`code-mode host is disabled`)". There is no failed harness call before it.

**What the adapter does.** The pinned adapter passes `--disable code_mode_host` and `--disable shell_tool` to `codex exec` (`CODEX_DISABLED` in the adapter). This is intentional: the harness's `shell` function is meant to be the only tool. Codex's own built-in tool is off.

**What follows.** The error string is Codex's reply when the model tries that built-in tool. The harness shell worked throughout. Luna sometimes reached for the disabled native tool instead of the harness function, then gave up and wrote an answer.

So H4 is close to established, at least for this session. It is a defect in how the host was integrated, and it affected both arms. The luna half of the trial therefore says almost nothing about agentic CLI use. Any development loop should fix this first. Options include a host that lets Codex run its own shell inside the bwrap sandbox, or a conformance check that fails when a model claims the shell is unavailable.
