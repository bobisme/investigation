# Dev loop experiment bn-2kek: make recording cheap

Development set `spent-038d6b1f`, reserve excluded, 48 families, both arms, both variants, haiku and gpt-6-luna, plus dev tasks 5–8 at 4 seeds. The baseline is main at 7c4fbb32 with the bn-1us6 harness (`main-7c4fbb32-f48`, `main-7c4fbb32-tasks-s1..s4`). These are development numbers on spent families. No claim follows from them until a fresh sealed set confirms it.

Targets (from the bone), at 48 families against the fixed-harness baseline: CLI calls ≤10 per run, exhaustion ≤2, wall ratio ≤1.25, case use ≥70/96, paired inv−notes ≥ baseline; tasks 5–8 at 4 seeds, with task-6 and the per-family accuracy items watched.

## Why

In the second bn-3dri iteration, investigators opened a case in most runs, but they wrote one record per call: about 22 CLI calls per run, and output exhaustion in 17 of 96 haiku runs. The batching advice pointed to `record --input`, which takes JSON envelopes. Only 8 calls in 384 runs used it. The remaining CLI refusals were `--limitations` on assessment, conclusion and hypothesis writes (13), `schema NOUN` (9), `conclusion add` without `--support` (9), and `--validity` on `hypothesis add` (3). The task-6 diagnosis (bn-3ma8, bn-fvt3) added the envelope and receipt defects listed below.

## What changed

**`investigation batch [FILE|-]`.** Several noun writes in one call and one transaction:
- One command per line, as typed after `investigation`. A copied `investigation` prefix and root options are accepted. The batch's `--case`, `--workspace` and `--actor` apply, and a line that names another case is refused.
- A line may start with a label (`o1:`). A later line names that item as `@o1`, or by its line number as `@1`. The reference becomes a `client_ref` in the transaction, and its kind is checked against the flag.
- Each line is built by the same code as the single command, then validated. Every refusal is reported with its line number before anything is written. Store refusals at commit are mapped back to their lines, and a batch commits atomically with one receipt.
- The receipt lists `Items: @o1 obs-…` (`items` in JSON). One question is recorded for the batch when the case has none.
- `--command-id` makes a retry identical. `--dry-run` and `--print-envelope` work on the whole batch.
- Refused in a batch: reads (`brief`, `show`), `source add`, `case new`, and `@` targets of operations that revise a committed record (correct, amend, dispose, retract, request-review, validate, accept, withdraw).

**Scope first.** The root help, `docs tldr`, the write receipts' Next line, `agents.md` and `skill.md` (v9) lead with what to record: the observations that decide the question, with their caveats; the explanations still in play; how the evidence bears on them; a bounded conclusion; then one brief at the end. For more than one write, they lead with the batch.

**Flag repairs.**
- `--limitations` on `conclusion add` and `conclusion amend` is accepted, as caveats (a JSON array of strings, or one text).
- `--limitations` on `hypothesis add` repairs to `--applicability`, and on `assessment add` to the `--reason` text. The message says where limitations belong.
- `--validity` on a hypothesis or assessment write repairs to the same command without it, and says that validity judges an observation.
- `schema NOUN` lists the noun's operations and the commands that write them.

**bn-fvt3 defects.**
- `case_id` may be absent, as the schema always published. `record` fills an absent or null `case_id` from `--case` or the only case, and an absent `actor` from `--actor` or the workspace actor.
- A decode error in the envelope names the field and what it needs: a missing field at its own path, the allowed fields for an unknown one, and serde's `expected` clause for a wrong type. The value given is never echoed. Payload decode errors keep their ADR 0022 hints.
- `receipt KEY` works without an actor when one actor used the command ID. It also falls back to that actor when the defaulted one (AGENT, or the workspace actor) did not write it.
- The `command_id:` announce line prints the reconcile command: `(if the result is lost: investigation --workspace W receipt KEY)`.
- `source add` of bytes the case already holds warns and names the existing source.
- `conclusion amend CONCL_ID --reason …` revises a conclusion and keeps the fields it is not given.
- A promotion's REVISION_CONFLICT names the record and both revisions, and carries a `show` repair.
- `schema OP` text is compact by default: summary, command, payload fields. `schema observation.add` is 0.7 KB, down from 40 KB. `--full` and the JSON output keep the whole description; `$defs` hints name `schema OP --full`.

## Results (cand-194173cb against main-7c4fbb32)

Both runs used the 7c4fbb32 harness (bn-1us6). The candidate ran from a `git archive 194173cb` export, whose `scripts/` is identical to 7c4fbb32. Runs: `cand-194173cb-f48` (384 runs, 2 h 07 min, 4 lanes) and `cand-194173cb-tasks-s1..s4`.

### 48 families

Each cell is baseline → candidate.

| model | arm | accuracy | false-promo runs | missed items | exhausted | inv. out p50/p90 | CLI calls/run | CLI errors/run | wall s |
|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 89.4% → 87.9% | 4 → 6 | 10.6% → 12.1% | 12 → 35 | 72.3%/105.2% → 96.0%/111.3% | 21.3 → 17.9 | 1.0 → 0.5 | 87 → 103 |
| haiku | notes | 94.2% → 91.2% | 8 → 12 | 5.8% → 8.8% | 0 → 0 | | | | 52 → 50 |
| gpt-6-luna | inv | 86.2% → 85.2% | 4 → 8 | 13.8% → 14.8% | 0 → 0 | 8.9%/16.3% → 9.5%/18.9% | 2.7 → 4.9 | 0.0 → 0.0 | 71 → 68 |
| gpt-6-luna | notes | 86.9% → 87.1% | 5 → 4 | 13.1% → 12.9% | 0 → 0 | | | | 53 → 57 |

Paired inv−notes: all −2.7 → −2.6 pp; the change is +0.1 pp [−4.1, +4.3]. By model: haiku −4.8 → −3.3 pp, gpt-6-luna −0.6 → −1.9 pp. Wall ratio 1.500 → 1.596. Cases opened: haiku 81 → 85 of 96, gpt-6-luna 25 → 34 of 96.

Targets:

| target | result |
|---|---|
| CLI calls ≤10 per run | missed: haiku 17.9 |
| exhaustion ≤2 | missed: 35 |
| wall ratio ≤1.25 | missed: 1.596 |
| case use ≥70/96 | met for haiku (85); gpt-6-luna 34 |
| paired inv−notes ≥ baseline | met, within noise: +0.1 pp |

**Batch use.**
- haiku: 66 of 96 inv runs called `batch`, 301 calls in all. 146 batch transactions committed, 6.6 operations each on average (maximum 16).
- gpt-6-luna: 10 runs, 27 calls, 6 transactions of 9.0 operations each.
- About half of haiku's batch calls committed nothing; at least 66 were refusals. The refusal causes:
  - relations that do not exist (`weakens`, `weakly_supports`): about 22, in batch lines and in JSON envelopes;
  - `@` labels from an earlier batch (labels hold within one batch only): 17;
  - unknown flags: 8.

  A refused batch writes nothing, so the agent resends the whole file.

**Items recorded per run** (handoff journal operations, question.create and ingests excluded):
- haiku: 11.1 → 13.8 per run. Observations 7.4 → 7.8, hypotheses 1.2 → 1.7, assessments 1.8 → 3.3, conclusions 0.4 → 0.5.
- gpt-6-luna: 0.4 → 0.7.

**Where the output goes.** Haiku investigator output tokens per run went from 9.6k to 11.7k, against a 14k cap. Turns that write records (noun writes and batches) went from 6.3k to 8.3k tokens. The batch cut calls, not tokens: an item costs about the same output in a batch line as in a single command, the agents recorded about 24% more items, and refused batches were resent. Output, not call count, is the binding cost.

**Other trips.**
- `schema assessment add`, written as two words: 7.
- `schema hypothesis` listed nothing: `schema NOUN` stripped the noun's own final s. Fixed after the run in 9bcd3277.
- 9 INTEGRITY_FAILURE and 7 INDEX_STALE lines, from agents' own `workspace repair index` calls in r0030.

### Tasks 5–8, seeds 1–4

Accuracy, baseline → candidate. Task-7 counts every stage of the inv arm, so its inv−notes difference is approximate.

| task | model | inv | notes | inv−notes |
|---|---|---|---|---|
| task-5 | haiku | 83.3% → 75.0% | 100% → 100% | −16.7 → −25.0 pp |
| task-5 | gpt-6-luna | 66.7% → 81.2% | 87.5% → 87.5% | −20.8 → −6.2 pp |
| task-6 | haiku | 100% → 94.4% | 100% → 100% | 0.0 → −5.6 pp |
| task-6 | gpt-6-luna | 83.3% → 83.3% | 94.4% → 94.4% | −11.1 → −11.1 pp |
| task-7 | haiku | 94.4% → 99.1% | 88.9% → 86.1% | +5.6 → +13.0 pp |
| task-7 | gpt-6-luna | 80.6% → 82.4% | 75.0% → 77.8% | +5.6 → +4.6 pp |
| task-8 | haiku | 70.8% → 70.8% | 70.8% → 68.8% | 0.0 → +2.1 pp |
| task-8 | gpt-6-luna | 68.8% → 64.6% | 72.9% → 68.8% | −4.2 → −4.2 pp |

**Task-6 (lost response and conflict), 24 inv runs per side.**
- Mean accuracy 0.917 → 0.889.
- `receipt` was used in 10 → 7 runs. Every lookup found the write (the source add whose response was lost), and no run reused a command ID.
- `conclusion amend` was tried in 10 → 15 runs and committed in 0 → 10. On main the command does not exist, and those attempts were refused.
- Record envelopes: 9 → 5 runs.
- The new REVISION_CONFLICT message appeared in 5 runs, each on a `conclusion.amend` or `conclusion.disposition` envelope that cited revision 1 of a conclusion already at revision 2. Each run read the record and resent. Two of them (r0038 s1, r0036 s3) scored 0.67.

### Reading

The batch is used (haiku in 66 of 96 runs), CLI calls fell 16%, and errors halved. But output exhaustion nearly tripled, so wall time and the CLI-call target got worse. The next step is to cut output per item and the cost of a refusal, not calls:
- labels that hold across batches in a case;
- a refusal that names only the lines to resend, or commits the valid lines on request;
- the `weakens` and `weakly_supports` relations repaired inside a batch;
- guidance toward a few decisive items with their caveats over many small ones.
