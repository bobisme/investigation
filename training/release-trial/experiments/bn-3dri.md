# Dev loop experiment bn-3dri: the restructured command surface

Development set `spent-038d6b1f`, reserve excluded, 48 families (`--families 48`, subset seed 20261128), both arms, both variants, haiku and gpt-6-luna on adapter 4 (claude 2.1.332, codex 0.172.0), 4 lanes per run. Every run used `scripts/iterate.py`. These are development numbers on spent families. No claim follows from them until a fresh sealed set confirms it.

Intervals are 95% family-bootstrap intervals. The harness reports the pooled change. The per-model changes come from a scratch family bootstrap over the same shared cells (4000 resamples, seed 872308). "Change" is the change in the paired inv−notes difference.

## What changed (69a47855, 0f38edf7)

The change follows [docs/cli-restructure.md](../../../docs/cli-restructure.md).

**Command tree.**
- The root commands are under six group headings. The bn-5giq layout stays: description, a two-line model, a worked deploy-failure example, the groups, and the quick reference. The skip sentence stays out.
- Old names are removed, with no aliases: `observe`, `evidence read`, `frontier`, `blindspots`, `guide`, `check`, `retrospective`, and others.
- Their replacements are `observation add`, `source read`, `gaps list`, `gaps audit`, `method show`, `workspace check` and `review retrospective`.

**Noun commands for common record operations.** Each one writes the same one-operation transaction as `record`. Commands:
- `hypothesis add/amend/dispose`
- `assessment add/retract`
- `option add/amend/dispose/criterion/compare`
- `conclusion add/request-review/validate`
- `decision propose/accept`
- `case close/pause/reopen`
- `observation correct/retract`
- `source withdraw`

**Help text.**
- `-h` is the same as `--help`.
- No help example passes `--format json`.
- One-liners have no trailing period.
- `--format pretty`, `--no-color` and `--no-pager` are hidden.

## Baseline: main at ce8e563b

`base-ce8e563b-f48-a4`, saved as `main-ce8e563b-f48-a4`. Main's binary at ce8e563b, 384 runs, 2 h 26 min.

The claude lanes stopped once for a login renewal at 274 of 384 runs. The resume first failed because the plan pins its harness inputs, and the workspace had moved on: `scripts/a-gate-cost.py` changed in 69a47855. The baseline had been frozen with the harness at d063c214, the approved classifier commit. It was resumed from an export of d063c214, so every pinned input matched.

| model | arm | accuracy | false-promo runs | statuses | inv. out p50/p90 | runs ≥80% out | CLI calls/run | CLI errors/run | help KB/run | wall s |
|---|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 91.7% | 7/96 | exh 2, ok 92, harness_error 1, tmo 1 | 41.8%/80.0% | 10 | 7.1 | 0.1 | 6.4 | 62 |
| haiku | notes | 89.6% | 7/96 | ok 95, tmo 1 | 35.2%/51.7% | 0 | 0 | 0 | 0 | 47 |
| luna | inv | 87.3% | 1/96 | ok 95, tmo 1 | 8.1%/12.2% | 0 | 1.3 | 0.0 | 2.5 | 61 |
| luna | notes | 85.8% | 5/96 | ok 96 | 8.1%/11.8% | 0 | 0 | 0 | 0 | 54 |

- **Paired inv−notes:** haiku +2.1 pp [−2.1, +6.0], luna +1.5 pp [−2.1, +5.0]. Wall ratio 1.21.
- **Cases opened by inv investigators:** haiku 38 of 96, luna 9 of 96.
- **Comparison with aafd44c7 (bn-2da7's 48-family candidate):** that run opened 21 cases for haiku and gave haiku −1.9 pp paired. ce8e563b drops the conditional "Skip it for one-shot lookups" sentence. Together with run-to-run noise, that is the main difference between the two binaries.

## Candidate: bn-3dri at 69a47855

`cand-69a47855-f48`, 384 runs, 1 h 52 min. 384 runs are shared with the baseline.

| model | arm | accuracy | false-promo runs | exhausted | inv. out p50/p90 | runs ≥80% out | CLI calls/run | CLI errors/run | help KB/run | wall s | cases opened |
|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 91.7% → 89.8% | 7 → 8 | 2 → 17 | 41.8%/80.0% → 71.1%/101.5% | 10 → 36 | 7.1 → 21.0 | 0.1 → 1.1 | 6.4 → 13.8 | 62 → 89 | **38 → 84** |
| haiku | notes | 89.6% → 91.7% | 7 → 2 | 0 → 0 | | 0 → 0 | 0 | | | 47 → 45 | |
| luna | inv | 87.3% → 85.0% | 1 → 2 | 0 → 0 | 8.1%/12.2% → 8.5%/12.9% | 0 → 0 | 1.3 → 2.3 | 0.0 → 0.0 | 2.5 → 1.6 | 61 → 57 | **9 → 28** |
| luna | notes | 85.8% → 85.4% | 5 → 3 | 0 → 0 | | 0 → 0 | 0 | | | 54 → 54 | |

Haiku inv statuses: exh 2, ok 92, harness_error 1, tmo 1 → exh 17, ok 76, tmo 3.

**Paired inv−notes.**
- Haiku: +2.1 → **−1.9 pp [−5.6, +1.7]**. The change is **−4.0 pp [−9.8, +1.5]**.
- Luna: +1.5 → **−0.4 pp [−4.8, +4.2]**. The change is **−1.9 pp [−7.5, +3.8]**.
- Pooled, from the harness: the change is −2.9 pp [−7.1, +1.1]. Inv accuracy −2.1 pp [−5.0, +0.9]; notes accuracy +0.8 pp [−1.6, +3.2].
- No interval excludes zero.

**Wall ratio inv/notes:** 1.21 → 1.46.

**False promotions in the inv arm, by whether the investigator opened a case:**

| model | opened a case | no case |
|---|---|---|
| haiku | 2/38 → 8/84 | 5/58 → 0/12 |
| luna | 0/9 → 1/28 | 1/87 → 1/68 |

The totals barely moved (haiku 7 → 8, luna 1 → 2). For haiku, the false promotions moved with case use: the runs that opened a case now hold all 8. The rate among runs that opened a case rose from 5% to 10%. That split is self-selected: in the candidate, almost every haiku investigator opened a case.

## What the transcripts show

The counts below are per CLI call, over the haiku inv sessions of the candidate (investigator and successor). 40 of the 96 haiku inv runs hit at least one CLI error line. 2 of the 96 luna runs hit one.

**Unknown validity blocks assessments.** There were 23 GATE_FAILED errors in 40 runs. `observation add` records validity `unknown` unless `--validity valid` is passed, as `observe` did before. A later `assessment add --relation supports|contradicts` is then refused: "its effective measurement validity is unknown … judge its validity first: measurement.assess … or … observation.correct".
- The message names record operations, not commands.
- Agents then tried `investigation measurement` (9 unrecognized-subcommand errors) and `schema observation.correct`, and retried with other relations.
- This is the largest single source of retries. It was already listed as an open issue before the run.

**Relation names that do not exist.** `--relation weakens` was tried 15 times and `neutral` once. The choices are supports, contradicts, non_diagnostic and inconclusive.

**List commands that the noun groups suggest but do not have.** `observation list` (5), `hypothesis list` (2), `assessment list` (1), `conclusion list` (1) and `list observation`. The groups have `case list` and `source list`, so agents expect a `list` under every noun.

**Flags carried over from other commands.**
- `hypothesis add --summary` (5).
- `--limitations` on `conclusion add` (3), on `assessment add` (1) and on `hypothesis add` (1). The flag exists on `observation add`.
- `assessment add --hypothesis` or `--target` (4). The subject is positional.
- `conclusion add --basis` (1).

**Bare `schema`.** `schema` with no argument was run 10 times, often piped to `head`. It needs an operation or `--list`.

**Clap's "similar subcommand" tip misleads on old names.** For `frontier` it suggests `note`. No session typed an old name, so this cost nothing here.

**Exhaustion comes from recording more, not from failing more.**
- 17 haiku investigators ran out of output tokens (cap 14,000). They made 25 to 46 CLI calls each.
- 13 of the 17 scored 1.0 accuracy.
- The haiku inv arm made 215 `assessment` calls and 193 `brief` calls over 96 runs. The investigators record every observation, hypothesis and assessment, one call each, and print a brief between steps.
- Help reads doubled (6.4 → 13.8 KB per run). Most of the extra is `--help` on noun groups and the schema reads that the gate error sends agents to.

## Reading

- **The headline goal is met.** Haiku case use went from 38 to 84 of 96, and luna's from 9 to 28. That is the highest haiku case use in any run of this series; the previous peak was 62 at 3f2f4198.
- **The cost is time and budget.** Exhaustion went 2 → 17, and runs at or above 80% of the output cap went 10 → 36. The inv wall time went 62 → 89 s, and the wall ratio 1.21 → 1.46.
- **The paired accuracy fell.** The haiku change is −4.0 pp, with an interval that includes zero. The notes arm, which uses no CLI, moved +2.1 pp at the same time.
- **False promotions are not higher in total.** They now sit in the runs that opened a case.
- **The likely next fixes are small.** Each one targets a trip seen above, so retries drop without changing the tree:
  - Make the gate repair name a command: `observation correct OBS --validity valid --reason …`. Or let `observation add` take its validity from a verified quote; that is a semantic decision for the owner.
  - List the relation choices in the `assessment add` example.
  - Make `schema` with no argument print the list.
  - Add `list` to the record nouns, or give a repair that names `brief` or `show`.
- **The exhaustion is a budget question as much as a CLI one.** An investigator that records the whole case one operation per call needs more than 14,000 output tokens. A batched `record --input` exists for that, but the help now leads with single-operation commands.

## Reproduce

```
python3 scripts/iterate.py run --bin BIN --binary-commit COMMIT --families 48 --models haiku,gpt-6-luna --lanes 4 \
  --backend-command "/usr/bin/python3 -I …/adapter-4/adapter.py --claude …/claude-2.1.332 --codex …/codex-0.172.0/bin/codex --codex-manifest …/codex-0.172.0.json" \
  --name cand-69a47855-f48 --baseline main-ce8e563b-f48-a4
```

## Iteration 2 (794ecd23): repairs and cost advice

These are the lead's decisions after the first measurement. Details are in [docs/cli-restructure.md §10](../../../docs/cli-restructure.md).

**What changed:**
- **Validity.** It still defaults to unknown. `--validity` is explicit, and the `observation add` example shows `--validity valid`. GATE_FAILED repairs to `observation correct OBS --validity valid --reason …`, with the real IDs filled in.
- **Relations.** The `assessment add` help says what each relation means. An invented relation is refused with a repair that uses the one the word meant.
- **`schema`** with no argument lists the operations.
- **New `list` commands** for six record nouns.
- **Old command names** are refused with their new command as the repair.
- **Cost advice.** Write receipts, the write help, the root help, `tldr` and agent instructions v8 all say "one brief at the end" and "record --input FILE for several writes".

**Run.** `cand-794ecd23-f48`, run from an export of 794ecd23 so that a login stop could resume against the frozen harness. 384 runs, 2 h 12 min. Baseline `main-ce8e563b-f48-a4`, 384 shared runs.

| model | arm | accuracy | false-promo runs | exhausted | inv. out p50/p90 | runs ≥80% out | CLI calls/run | CLI errors/run | help KB/run | wall s | cases opened |
|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 91.7% → 86.2% | 7 → 6 | 2 → 17 | 41.8%/80.0% → 76.3%/103.2% | 10 → 37 | 7.1 → 21.9 | 0.1 → 0.5 | 6.4 → 11.0 | 62 → 93 | 38 → 86 |
| haiku | notes | 89.6% → 92.1% | 7 → 5 | 0 → 0 | | 0 → 1 | 0 | | | 47 → 47 | |
| luna | inv | 87.3% → 84.6% | 1 → 3 | 0 → 0 | 8.1%/12.2% → 8.8%/14.7% | 0 → 0 | 1.3 → 2.7 | 0.0 → 0.0 | 2.5 → 1.6 | 61 → 58 | 9 → 30 |
| luna | notes | 85.8% → 87.7% | 5 → 4 | 0 → 0 | | 0 → 0 | 0 | | | 54 → 55 | |

Haiku inv statuses: exh 2, ok 92, harness_error 1, tmo 1 → exh 17, ok 72, harness_error 2, tmo 5. One luna inv run crashed.

**Paired inv−notes:**
- Haiku: +2.1 → **−5.8 pp [−10.8, −1.3]**. The change is **−7.9 pp [−14.4, −1.9]**.
- Luna: +1.5 → **−3.1 pp [−6.7, +0.4]**. The change is **−4.6 pp [−9.2, +0.2]**.
- Pooled, from the harness: the change is −6.2 pp [−9.1, −3.5]. Inv accuracy −4.1 pp [−6.5, −1.8]; notes accuracy +2.2 pp [−0.0, +4.5].
- For haiku, the interval excludes zero.

**Wall ratio inv/notes:** 1.21 → 1.48.

**False promotions in the inv arm:**

| model | opened a case | no case |
|---|---|---|
| haiku | 6/86 | 0/10 |
| luna | 1/30 | 2/66 |

**Errors by kind,** haiku inv investigators, iteration 1 → iteration 2:

| kind | iteration 1 | iteration 2 |
|---|---|---|
| GATE_FAILED | 23 | 1 |
| invented `--relation` | 16 | 0 |
| `measurement` subcommand | 9 | 0 |
| missing `list` subcommand | ~10 | 0 |
| bare `schema` | 10 | 0 |
| runs with a CLI error | 40 | 28 |
| retries | 45 | 31 |

The errors that remain:
- **Missing required argument.** `conclusion add` without `--support` (9) and `assessment add` without `--relation` (2).
- **`--limitations` on commands that lack it (13).** `assessment add` (7), `conclusion add` (4) and `hypothesis add` (2).
- **`--validity` on `hypothesis add` (3).**
- **`schema conclusion` and similar (9).** A noun given where an operation name is expected.

**Reading:**
- **The repairs worked.** Each error class they targeted fell to zero or near it.
- **The cost advice did not.** CLI calls stayed near 22 per run, exhaustion stayed at 17, and only 8 calls in the whole run used `record --input`.
  - With the validity gate out of the way, haiku investigators recorded more: 215 `observation add` calls against 169, and 66 `assessment add` against 37 in iteration 1.
  - Help KB per run fell (13.8 → 11.0).
- **Accuracy fell.** Missed items rose in every kind for haiku inv: change_since_review 5 → 12, discriminating_followup 5 → 11, material_limitation 2 → 8, decisive_citation 3 → 7.
  - Five timeouts and two harness errors (scored 0) account for part of it.
  - The rest is in completed runs: 41 of 72 scored 1.0, against 63 of 92 on main.
- **The likely mechanism is budget.** An investigator that records every observation and assessment one call at a time spends its output tokens on the record and has less left for the review it hands off.
- **Verdict.** This iteration does not meet the targets: calls 7–10, exhaustion near 2, wall ratio ≤ 1.25. It also lowers accuracy. It should not ship as is.
