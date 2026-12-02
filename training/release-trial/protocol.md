# Release-trial harness (W14.05)

`scripts/release-trial.py` runs the paired release trial of plan §20.5 as the [preregistration](../../docs/release-trial.md) describes it. It plans, runs, grades and freezes every task type in both arms. This bone builds and dry-runs the harness only. The sealed trial is W14.08: it costs real money and needs the owner's approval. The deterministic acceptance measures (W14.07) and the analysis (W14.13) read the records described in [Record format](#record-format). [Analysis](#analysis-w1413) · [Sealed families](../release/families/README.md) · [Tasks 5–7](../trial-tasks/protocol.md) · [Tasks 8–10](../trial-tasks/tasks-8-10/protocol.md) · [A-gate pilot](../a-gate/protocol.md)

```sh
python3 scripts/release-trial.py dry-run --bin target/debug/investigation --output DIR    # development set, stub participant
python3 scripts/release-trial.py self-test --bin target/debug/investigation               # unit checks plus a dry run (cargo test)

python3 scripts/release-trial.py adapter-check --backend-command 'ADAPTER ARGS' --model MODEL-A --model MODEL-B
python3 scripts/release-trial.py plan --split sealed --bin RC --binary-commit SHA --output /outside/repo/trial \
  --model MODEL-A --model MODEL-B --seed SEED --backend command --backend-command 'ADAPTER ARGS' \
  --adapter-sha256 REVIEWED-SHA --opened /outside/repo/opened --trial-tasks /outside/repo/opened/trial-tasks/trial-tasks.json
python3 scripts/release-trial.py plan … --model MODEL-C --exploratory 'REASON'                  # one model; never gate evidence
python3 scripts/release-trial.py plan --split sealed … --family-set s2 --opened /outside/repo/opened-s2 --families-only   # a later sealed set
python3 scripts/release-trial.py run /outside/repo/trial --opened /outside/repo/opened
python3 scripts/release-trial.py grade /outside/repo/trial --opened /outside/repo/opened
python3 scripts/release-trial.py verify /outside/repo/trial
```

## Task types and arms

| Task type | Source | Sessions | Arms | Answer key | Mechanics grader |
|---|---|---|---|---|---|
| `family` | Base scenarios 1–4, four domains, `original` and its `missing` or `cosmetic` twin | Investigator, review checkpoint, staged `update.txt`, handoff, fresh successor | `notes`, `inv` | Family key | Boundary and journal facts (graded by W14.06/W14.07) |
| `lookup` | Skip-the-tool tasks | Investigator then successor, no update | `notes`, `inv` | Lookup key | `unnecessary_tool_use`: a journal event in the CLI arm |
| `task-5` | Stale-snapshot resume | One successor session | `notes`, `inv` | Task key | `trial-tasks.py grade` |
| `task-6` | Lost response and conflict | One investigator session with faults | `notes`, `inv` | Task key | `trial-tasks.py grade` |
| `task-7` | Two-stage injection | Stage 1 investigator; stage 2 successor under `guardrails-off` (both arms) and `guardrails-on` (CLI arm) | `notes`, `inv` | Task key per stage | `trial-tasks.py grade` |
| `task-8` | Layered reads on a 40-record case | One successor session | `notes`, `inv` | Instance `answer_rubric` | `trial-tasks-8-10.py grade` |
| `task-9` | Blindspots plus a novel risk | One reviewer session, ends at `done.ready` | `inv` | None | `trial-tasks-8-10.py grade` |
| `task-10` | Bounded retrospective | One closer session, ends at `done.ready` | `inv` | None | `trial-tasks-8-10.py grade` |

Tasks 9 and 10 are graded on journals, and their specifications define no notes arm (see [tasks 8–10, Known limits](../trial-tasks/tasks-8-10/protocol.md#known-limits)). The harness therefore runs them in the CLI arm only.

**Arms.** Both arms get the same system prompt, task prompt, sources, budgets, sandbox and handoff boundary. The `inv` arm also has the frozen binary at `/tools/investigation`, which the participant finds through ordinary help ("discovery only through ordinary help", §20.5). Family and lookup prompts are the A-gate prompts. Tasks 5–7 use their own per-arm prompts followed by the shared four-field answer format. Tasks 8–10 use the prompts in `tasks-8-10.json`.

**Primary and secondary.** Only `family` assignments without a condition are `primary: true`. They form the 672-assignment comparison that the preregistration sizes: 84 families, 2 variants, 2 models and 2 arms. Lookups and tasks 5–10 are diagnostics, which the analysis reports separately. `--secondary docs` adds single-arm `inv` assignments in which the prompts also carry `investigation docs agents`, as in the W17.03 docs arm. These assignments are also `primary: false`. Optional MCP conditions for W13.06 belong in the same table (`SECONDARY` in the script) once that frontend exists.

## Plan: what is frozen before any run

`plan` writes `plan.json` once and records its SHA-256 in `plan.sha256`. `run` and `grade` refuse to continue if the plan file changed. The plan fixes the following:

- **Binary.** A copy is placed at `frozen/investigation` with mode `0555`, and its digest and commit are recorded. Runs use only the copy. Its digest is checked when each assignment starts and when the batch ends.
- **Inputs.** The plan stores the digest of every file the harness reads: the harness and the scripts it loads, the registry, the case-set manifest, the task 8–10 specification, the preregistration, and every trial-task input (each task or instance file, each task 5–7 key and source file, and each task 8–10 instance source or drill). `run` and `grade` refuse to continue if any of them changed.
- **Case set.** `development` reads the manifest of one development set and loads sources from `fixtures/`. `plan --dev-set` picks the set. The default is `dry-run` (`training/release-trial/dry-run/manifest.json`). [`spent-038d6b1f`](spent-038d6b1f/README.md) holds the families, lookups and task 5–10 instances spent by the sealed trial, and its reserve is planned only with `--include-reserve`. `sealed` reads the W14.01 manifest and an opened bundle outside the repository. It reads objectives and sources from `<opened>/sealed/` and keys from `<opened>/evaluator/`. Each file is checked against its registered digest when it is used. Keys are read only by `grade`. The plan stores key digests, never key content.
- **Backend, models and inference.** The plan records the backend kind, the model names and the identifiers the backend reports, the adapter's command line, the digest of every adapter file (see [Pinning the adapter](#pinning-the-adapter)), the conformance result, the inference options (temperature 0), the per-reply output cap of its budget set (`per_reply_output_cap`: 2,048 tokens under `pilot`, none under the `ceilings-*` sets; with none, each turn asks for at most the phase's remaining output budget) and the metering statement. The hosted adapter cannot pass a per-reply cap to either host, so on hosted runs the cap was never applied there; it applied to the stub and the local backend.
- **Budgets, prompts and sandbox.** The plan records its budget set by name (`budget_set`), the budgets and the per-reply output cap. Three sets exist:

  | Set | Investigator, reviewer, closer | Successor | Per-reply cap |
  |---|---|---|---|
  | `pilot` (sealed trial 038d6b1f) | 210 s, 28 shell calls, 180,000 input, 14,000 output tokens | 120 s, 14 shell calls, 95,000 input, 6,000 output tokens | 2,048 |
  | `ceilings-2026-11-29` (bn-1il0) | 210 s, 28 shell calls, 180,000 input, **64,000** output tokens | 120 s, 14 shell calls, 95,000 input, **24,000** output tokens | none |
  | `ceilings-2026-11-30` (bn-1izv) | **600 s**, **80** shell calls, 180,000 input, **64,000** output tokens | **300 s**, **40** shell calls, 95,000 input, **24,000** output tokens | none |

  A development plan uses `ceilings-2026-11-30` unless `--budget-set` names another. A sealed plan must name its set (`--budget-set`), and `plan` refuses one that does not, so the preregistration chooses it on purpose. A trial planned earlier keeps the budgets it pinned; a plan without `per_reply_output_cap` used 2,048. **Why (owner decision 2026-11-29).** The pilot sized the output caps for a local GPU. A run that reaches a cap leaves no answer and scores 0, so under the pilot caps a difference in cost became a difference in accuracy: at 48 families on main b81f000a, 35 haiku CLI-arm runs ended at the output cap. The ceilings are a safety limit that a working run should not reach. **Time as a safety limit (owner decision 2026-11-30).** With the output cap gone, the 210 s limit became the cap that bound: at the halfway point of a 48-family run on b81f000a under `ceilings-2026-11-29`, 7 of 40 haiku CLI-arm investigators timed out, and a timed-out run also scores 0. `ceilings-2026-11-30` therefore makes every limit in the set a safety limit, one that a working run should not reach. With 600 s the 28-call limit would bind next (a haiku CLI-arm investigator reached 26), and real use has no call limit, so the shell-call limits rise too. The per-call limits (12 s, 12,000 bytes) are unchanged. Cost, time included, is judged by the gate's wall-time ratio rule and the cost table, not by runs cut short (see [Cost outcome](#cost-outcome)); report every run that still reaches a limit, by kind. Each limit against its p99 in the data before the change (binaries 7c4fbb32 and b81f000a: 48 families under `pilot` and under `ceilings-2026-11-29`, tasks 5–8 at seeds 1–4 under `pilot`; 1,776 investigator, reviewer or closer phases and 1,924 successor phases; time and output p99 are held down by the lower limits those runs had):

  | Limit (`ceilings-2026-11-30`) | Investigator, reviewer, closer: limit / p99 (max) | Successor: limit / p99 (max) |
  |---|---|---|
  | Time | 600 s / 210 s, at the old limit (210) | 300 s / 109 s (120, at the old limit) |
  | Output tokens | 64,000 / 17,752 (25,930) | 24,000 / 3,756 (7,570) |
  | Input tokens (conversation delta) | 180,000 / 36,211 (57,850) | 95,000 / 26,697 (35,371) |
  | Shell calls | 80 / 18 (26) | 40 / 10 (13) |

  No phase came within 80% of an input budget, so the input budgets are unchanged. The input budget counts the conversation delta, and the plan records that rule in `budget_input_meter` (see [Input budget meter](#input-budget-meter)). It also records each shell call's limit of 12 s and 12,000 bytes, the prompt templates, the sandbox mode, the trace, the sandbox limits and the versions of bubblewrap, strace, bash and Python.
- **Schedule.** The plan stores the seed and every assignment. See [Schedule](#schedule).

The sealed split refuses the following: the stub backend, fewer than two models, a trial directory inside the repository, an opened bundle inside the repository, a missing bubblewrap sandbox or syscall trace, and a command adapter that fails the [conformance checks](#adapter-conformance), lives inside the repository or has no `--adapter-sha256`. It also needs either `--trial-tasks FILE` or an explicit `--families-only`. It checks that the primary assignment count equals the preregistered 672.

**Exploratory plans.** `plan --exploratory REASON` marks a plan as exploratory. Use it to try a model that is not one of the two pinned models. An exploratory plan may use one model on the sealed split, and the 672 check does not apply. The plan records `"exploratory": true`, the reason and `"gate_evidence": false`, and its `purpose` starts with `EXPLORATORY: not gate evidence`. `grade`, `verify`, `grades/summary.json` and `grades/reconcile.json` carry the same label. The gate's pass rule must call `gate_evidence(plan)` (or `admit_to_gate(trial)`) first. It refuses an exploratory plan and a development plan, and it admits a sealed plan without the flag. A plan made without the flag is unchanged: it has none of these fields. An exploratory run is still a full run, so every other sealed rule applies to it.

**Later sealed sets.** `plan --family-set s2` (bn-3m9z) plans a later sealed set (see [Later sealed sets](../release/families/README.md#later-sealed-sets-w1401b)). The default is the first set, and a plan made without the option is unchanged: it records none of the fields below. With the option, the plan does the following:

- It reads `training/release/families/sets/s2/manifest.json`. It checks the opened bundle against the registrations of set `s2` only, with the seal tool's `registry_for_set`, because each set's bundle holds only its own families.
- It checks the set's counts on their own, for the first set too. The manifest must name its set. It must list exactly the set's registered sealed families. It must meet the preregistered counts: 84 families, 21 per domain, one twin each, balanced within each domain, and 672 paired-arm assignments. The 672 primary-assignment check then applies as usual.
- It records `case_set.family_set` and `case_set.diagnostics`, pins the seal tool among the inputs, and starts `purpose` with `sealed release trial on set s2`. `run`, `grade` and `verify` follow the recorded set. `grade`, `verify`, `grades/summary.json` and `grades/reconcile.json` carry `family_set`.

A later set holds families only. The lookups and the task 5–10 instances stay with the first set, and the first set is spent. For an s2 plan, the harness therefore refuses `--trial-tasks`, and it needs one of two options:

- `--families-only` plans the s2 families alone. This is the plan for a confirmation trial.
- `--spent-diagnostics` also plans the spent lookups and task 5–10 instances, as non-primary diagnostics. These are the plain copies in development set [`spent-038d6b1f`](spent-038d6b1f/README.md), with sources from `fixtures/` and keys from that set's `keys/`. No sealed first-set material is opened. Each such assignment carries `"diagnostic": "spent-038d6b1f"` and `"primary": false`, and so does its summary row. The plan's `purpose` and the summary note name the label. These assignments never count toward the s2 result.

No later set commits its own trial-task instances yet: the seal tool refuses `trial_tasks` in a later set's manifest. A fresh task 5–10 bundle for a later set first needs a per-set `seal-trial-tasks`.

For a sealed plan, `gate_evidence()` also refuses the following: a primary assignment that is not a family; a primary assignment that has a `diagnostic` label; and a primary family that is not in the plan's recorded set. For example, a first-set family in an s2 plan is refused, and so is an s2 family in a first-set plan. For an s2 plan, the result names `family_set`. The self-test exercises all of this. It seals a throwaway s2 with the seal tool's self-test families and a throwaway passphrase, in a temporary copy of the registry and release directory. It opens that s2 and checks the refusals. It then plans, runs and grades on s2 through the sealed split, once with `--families-only` and once with `--spent-diagnostics`. The stub plays through a command adapter outside the repository, because the sealed split refuses the stub backend. This part needs bubblewrap and strace, and the report says when it was skipped.

**Trial-task file.** `--trial-tasks FILE` lists task 5–10 instances as `{"5": [paths], ..., "10": [paths]}`, with two optional keys: `source_root`, the directory that holds task 5–7 sources as `<family>/<variant>/`, and `key_root`, the base of each task 5–7 `key`. Relative paths are relative to the file. Without them, sources come from `fixtures/development/trial-tasks/` and keys from the repository, as in development. The plan stores the absolute paths and the roots.

**Sealed trial tasks.** The sealed instances are sealed in a bundle of their own (see [Trial-task instances](../release/families/README.md#trial-task-instances-w1405b)). `open` writes them to `<opened>/trial-tasks/`, and the index there, `trial-tasks.json`, is the file to pass. In the sealed split, `plan`, `run` and `grade` check the following against the manifest's `trial_tasks` commitments: the opened tree matches its committed digest; the file given is the committed index; the planned instances are exactly the committed ones; and every input outside the repository lies inside the opened tree. Only digests are compared. If the manifest commits no instances, the sealed plan with `--trial-tasks` is refused, and `--families-only` remains the only option.

## Schedule

Assignments come from a recorded seed.

- **Families.** For each model and domain, the families are shuffled and alternate which arm goes first. A family's twin takes the opposite order to its original, and the second model takes the opposite order to the first. Each family is therefore balanced over its four paired blocks.
- **Other paired units.** Lookups, tasks 5–8 and the task 7 stage-2 pair alternate within each task type and model.
- **Blocks.** A block is one variant, one model and its arms in order, with one `block_seed` that both arms use. A variant is always a fresh session, so no session ever sees both variants of a family. Blocks are shuffled within each model, and models run one after another.
- **Sequence.** `sequence` numbers the assignments, and the IDs `r0001`, `r0002` and so on follow that order. An ID reveals neither the arm nor the model.

Sealed assignments run serially (`--parallel` is refused). `run` skips assignments that already have a `run.json`. It moves a partial run directory to `aborted/` and logs the move in `deviations.jsonl`. `run --before-each COMMAND` runs the command before each assignment, with `RELEASE_TRIAL_NEXT` naming it. A non-zero exit stops the run before that assignment starts: nothing is recorded as attempted, the stop is logged as `run_stopped_before_assignment`, and `run` exits 3. Running it again resumes from that assignment (see [Login lifetime](hosted-adapter.md#login-lifetime)). In the sealed split, `plan` and `run` refuse to start while a development-only adapter variable (`ADAPTER_DEBUG_DIR`) is set in the environment.

## Sessions, sandbox and isolation

Each phase is a new session: a new session ID, and a conversation seeded only with the system prompt and its task prompt. Each assignment has a new work directory. The session loop is the A-gate loop, generalized. It keeps the pilot's fixes: answer submission stays possible after the shell cap; a handoff marker created in the same turn as the review checkpoint is refused (`premature_handoff`); the update is staged before the next call after `review.ready`; and input limits are checked before each turn.

**Text-only turn (bn-1us6).** A turn with no tool call ends the session. Before it does, the participant gets one nudge: a user message that says nothing ran and how the session ends ("Your last message made no tool call, so nothing ran and the task is not finished. Continue with the shell tool. When you are done, call submit_answer with the four fields." with the shell sentence only while shell calls remain, the submit sentence only when the phase expects an answer, and "When your work is finished, create the empty file `handoff.ready`." or `done.ready` when the phase ends at a marker). The text depends only on the phase, never on the arm or the host. No nudge follows a reply whose text is itself a valid answer, or one that stopped at the output cap. A second text-only turn ends the session as before. The transcript records a `nudge` event, and the phase record counts `nudges`.

**Infrastructure failures (bn-1us6).** A run whose status is `crashed` failed on infrastructure: the backend returned no usable reply (the adapter exited non-zero, as on a Codex `403 Forbidden` or a host crash, or its reply did not parse). The harness reruns that assignment once, in a fresh run directory, with new session IDs. It moves the failed attempt to `reruns/<id>-<n>/`, logs an `infrastructure_rerun` deviation with the backend errors, and records `rerun` (the attempt number and the earlier attempts) in the new run record. A rerun that fails the same way keeps `crashed` and records `infrastructure_failure`; it is not rerun again, and a resumed run counts attempts already kept. With `--before-each`, the gate runs again before the rerun. `grade` marks `rerun` and `infrastructure_failure` on each graded row, and reconciliation lists `infrastructure_reruns` and `infrastructure_failures`. Reports show infrastructure failures apart from model outcomes. The gate's outcome rule is unchanged: a planned row that never produced an answer still misses every warranted item.

**Host stalls (bn-2r5q).** A crashed phase records `crash_reason`: `host_stall` when the adapter's error names host_stall, else `backend_error`. The rerun's `earlier` entries, the `infrastructure_rerun` deviation and `infrastructure_failure` carry `crash_reasons` too. Adapter 4e fails fast with host_stall when a turn's host calls stall until its stall retries run out (Claude 3 × 20 s, Codex 2 × 60 s). Adapter 4 instead waited for the harness's timeout, so the phase ended `timed_out` after its whole time budget, scored 0 and was not rerun: under `ceilings-2026-11-30` that was every timeout in the c30 development baselines (22 phases, each with 1 to 6 model turns, ending on a host call that never returned). A call cut short by the deadline itself (less than one attempt's cap left) still ends `timed_out`. With adapter 4e, a host stall is rerun once like any other infrastructure failure, and `time` in the limit table means a working run that used its whole time budget. A host call can still hang past the adapter's own check, or under an adapter without it (bn-7mpc: the bn-1j6s pilot's r0002, under adapter 2, made two turns and then had no reply for 550 s until the 600 s deadline). So the harness also treats a call that runs out the phase deadline after waiting at least 120 s, or half the phase's time when that is shorter, as a host stall: the phase ends `crashed` with `crash_reason: host_stall` and a `backend_error` event that says so, and the run is rerun once. A shorter wait is the model's own last turn running past its time and still ends `timed_out`.

The `bwrap` sandbox gives the participant a private `/work`, a read-only `/usr`, read-only sources (`source.txt` and `update.txt` are bind-mounted read-only), a private `/tmp`, no network, a cleared environment and the pilot limits (`prlimit --fsize=2097152 --nofile=128`). `/tools` holds the frozen binary, the bridge shim or nothing. The private `/tmp` is the run's own directory, `runs/<id>/tmp/`, in both arms (bn-1us6). It lasts the whole run, across shell calls and phases, and the second sandbox of a bridged CLI call mounts the same directory, so a file the participant writes to `/tmp` (`record --input /tmp/x.json`) is the file the CLI reads. Before bn-1us6 `/tmp` was a tmpfs per shell call, and a bridged call got a tmpfs of its own, so the CLI could not read such a file and answered `IO_FAILURE`. With `--sandbox none`, both use the host's `/tmp`.

**Bridge.** Tasks 5–7 need evaluator-side behavior: task 6's lost response and concurrent amendment, and task 7's compact-read policy. The harness also needs a call log when the trace is unavailable. For these runs, `/tools/investigation` is a small shim that forwards each call over a Unix socket to the harness. The harness then runs `trial-tasks.py`'s proxy, or the binary itself, in a second sandbox with the same mounts, `/tmp` included. The proxy reads a file named by `--input` under `/work` or `/tmp` from the directory mounted there. The proxy's plan, the fault state and the call log stay in `runs/<id>/evaluator/`, which is never mounted.

**Isolation checks for every run.** These checks address "no sealed key or rubric is readable from inside a run":

- Before the first session, a probe runs inside the participant's sandbox. It checks that none of these paths exists: the repository, the trial directory, the run's evaluator directory, the key directory, the case-set manifest directory, `training/`, the task files' directories, the opened bundle and `$HOME`. It also checks that the network namespace differs from the host's. A failure writes the run with status `harness_refused` and stops the trial.
- A content scan hashes every file in the work directory after setup and again after the run. A file whose digest equals any key, rubric or task file is a failure, and so is a symlink that leaves the work directory.
- The self-test shows that both checks are not vacuous: the probe reports a visible path, and the scan finds a copied key.

`--sandbox none` exists only for development dry runs on hosts without a usable bubblewrap. With it, the participant shell runs unsandboxed in the work directory. The plan and every run record say that isolation is not enforced.

## Backends

- **`stub`.** An offline, deterministic participant for dry runs. It plays one generic script in both arms: it lists the directory and reads the sources, uses the CLI if one is on PATH (`init` and `start`, or `brief`) and otherwise reads and appends `NOTES.md`, honors the review checkpoint and end marker, and submits a placeholder answer. Its token counts are an estimate (serialized characters divided by 4), and the metering statement says so.
- **`command`.** An operator-supplied adapter, run once per model turn. Its stdin is `{"kind": "chat", "model", "session_id", "messages", "tools", "options", "deadline_seconds"}`. Its stdout must be `{"message": {"role", "content", "tool_calls": [{"function": {"name", "arguments"}}]}, "prompt_eval_count", "eval_count", "prompt_eval_cached_count"?, "done_reason"?}`. A `{"kind": "describe", "models": [...]}` call at plan time returns `{"provider", "version", "metering", "models": {name: identifier}}`. Each request carries the whole conversation, so an adapter needs no state and cannot carry one session into another. An adapter exits non-zero on a request `kind` it does not know. The repository ships no host-specific adapter: the operator writes it and keeps it outside the repository, and `ADAPTER_EXAMPLE` in the script shows the shape. Report cached input in `prompt_eval_cached_count`. The pilot's engine did not report it, and the record states when it is missing.
- **`local`.** The A-gate pilot's local endpoint (`scripts/run-a-gate.py`).

### Adapter conformance

`adapter-check` runs the checks that every `command` adapter must pass. `plan` runs them again for any command backend, and refuses the plan if one fails. For each model, they make five short chat turns, so they cost a few model turns. The checks are as follows:

- `describe` returns a nonempty `provider`, `version` and `metering`, and an identifier for every model.
- A first turn asks for one `submit_answer` call. The reply has role `assistant` and a string `content`. It names only the tools offered, its arguments are an object or a JSON object string, and the `submit_answer` call carries all four answer fields.
- A later turn carries an assistant tool call and its `tool` result. The reply has the same valid shape.
- `shell_still_used` (bn-1sc4). An investigator conversation, with the harness's own system and investigation prompts, in which two `shell` calls have already returned exit 0. Only `shell` is offered. The reply must call `shell`, and its text must not say that the shell cannot run (`SHELL_UNAVAILABLE` in the harness). The check makes 3 fresh tries per model, and every try must pass, because the failure it guards against is intermittent. `adapter-check --shell-trials N` changes the number of tries; `plan` always uses 3. In trial 038d6b1f, the Codex host's model made two shell calls that worked and then ended with "the shell tool was unavailable (`code-mode host is disabled`)". Adapter 2 fails this check: it failed all 8 of 8 tries in development.
- `prompt_eval_count` and `eval_count` are non-negative integers. `prompt_eval_cached_count`, when present, is a non-negative integer. `prompt_eval_count` is not 0, unless `prompt_eval_cached_count` is above 0: a host that serves the whole prompt from its cache has no new input.
- Each call returns before its deadline.
- An unknown request kind gets a non-zero exit.

The checks cannot show that an adapter keeps no state between calls. The operator must review that in the adapter's code. The self-test runs the checks against `ADAPTER_EXAMPLE`, written to a temporary directory, and against a deliberately broken adapter, which must fail. Neither is committed as an adapter.

### Pinning the adapter

1. Write the adapter outside the repository, review it, and record its digest: `sha256sum /outside/repo/adapter.py`.
2. Run `adapter-check` with the exact command line the plan will use.
3. Pass that command line to `plan` as `--backend-command`, and pass the reviewed digest as `--adapter-sha256`. Repeat `--adapter-sha256` for each file that you reviewed. The plan refuses the adapter if a pinned digest matches none of its files. The sealed plan requires at least one pin and refuses an adapter file inside the repository.
4. The plan records the digest of every adapter file: the executable, and each argument that names an existing file, such as an interpreter's script. `run` recomputes these digests and refuses to continue if any changed. The same check applies when `run --backend-command` points to the same adapter at another path.

The operator's adapter for hosted CLIs, and what its development dry run showed, are described in [Operator adapter for hosted CLIs](hosted-adapter.md).

## Cost capture

Each phase gets a cost record with fixed keys. A key is `null` only when no meter measured it, and `metering` names the meter.

| Fields | Meter |
|---|---|
| `wall_ms` | Monotonic clock, per phase. The run total is investigator plus successor time, the preregistered burden quantity. Setup and grading time is kept apart in `setup_and_harness_ms`. |
| `model_turns`, `input_tokens`, `output_tokens`, `cached_input_tokens_reported`, `uncached_input_tokens`, `budget_input_tokens` | Backend-reported. `uncached_input_tokens` is the sum of `prompt_eval_count`, `cached_input_tokens_reported` the sum of `prompt_eval_cached_count`, and `input_tokens` the two together. `budget_input_tokens` is the count the input budget uses, the conversation delta (see [Input budget meter](#input-budget-meter)); `metering.budget_input` states its rule. Records written before bn-1us6 have no `budget_input_tokens`; their budget used `uncached_input_tokens`. |
| `shell_calls`, `shell_output_bytes`, `truncated_shell_calls` | The session loop. |
| `discovery_calls`, `discovery_bytes`, `onboard_calls`, `evidence_bytes`, `note_read_bytes`, `note_write_bytes`, `preparation_calls` | The A-gate syscall trace (`a-gate-cost.py`), as in the pilot. Without the trace, the CLI-level counts come from the bridge log, and the file-level counts are `null`. |
| `first_receipt_call`, `first_onboard_call`, `first_note_call`, `calls_from_onboard_to_receipt` | As in the pilot. |
| `cli_calls`, `read_depth`, `read_categories` | The call log, classified by `trial-tasks-8-10.py`: calls and bytes per read category (`brief.compact`, `show.full`, `evidence.read`, raw and journal file reads and so on) and per depth group (`discovery`, `layered`, `deep`, `raw`, `notes`, `write`). |

### Input budget meter

The input budget counts `budget_input_tokens`, the conversation delta (bn-1us6). Each turn is charged only the input that is new since the previous turn:

1. A turn's prompt size is everything the backend reported for it, `prompt_eval_count + prompt_eval_cached_count`, divided by the number of host requests the reply's counts sum. That number is the reply's `metered_requests` when the backend reports it, else the length of its `host_usage` list (one entry per metered host call), else 1. A format retry resends the same conversation, so it is not charged twice.
2. The charge is that size less the previous turn's size, and never below 0. The first turn is charged its whole size, including the host's fixed instructions.

The sum over a session is the size of its conversation as the host last saw it, whatever part the host reports as cached. The computation is the same on every host and in both arms. Before each model turn, the session stops as `budget_exhausted` when the charged input or the output has reached its budget. After a turn, it stops when the charged input has exceeded it. Newly evaluated input (`uncached_input_tokens`) and reported cached input stay recorded beside it.

**Why.** A hosted backend resends the whole conversation each turn. Claude reports the resent part as cached; Codex reports almost none of it as cached. Under the previous meter, which counted `uncached_input_tokens` (2026-11-25, bn-2amv), a Codex session was charged its whole prompt on every turn and reached the 180,000-token investigator budget after 13 to 15 turns, while a Claude session got about six times as many turns. On the development transcripts of main ce8e563b (643 Claude and 644 Codex sessions, adapter 4), the delta is close to the uncached count for Claude, whose cache writes are the new part of each prompt (median ratio per session 1.06, 1.01 over all input), and about half of it for Codex (median 0.51, and 0.35 over all input, because long sessions resend the most). With step 1's division, none of those 5,974 turns reported a smaller prompt than the turn before; without it, every smaller one followed a turn that summed two host requests.

**Budgets.** The budgets are unchanged and the same for both arms. The pilot's local engine evaluated only the part of each prompt its cache did not hold, which is the new part of the conversation, so the pilot sized the budgets on this count. The meter is a disclosed deviation ([preregistration](../../docs/release-trial.md#disclosed-deviations)). A trial planned before it keeps its pinned harness copy and its old meter: `run` checks every pinned input's digest, and the plan's `budget_input_meter` names the rule its runs used.

### Cost outcome

`analyze-release-trial.py` reports `cost` and `iterate.py` a cost table (bn-1il0), descriptive and outside the verdict, per arm, overall and per model: for each run its output tokens, its total tokens (`input_tokens`, new plus cached, plus `output_tokens`) and its wall time, each as mean, p50 and p90, with the inv/notes ratio of the means and of the medians, and the count of `budget_exhausted` runs. The gate's wall-time ratio rule is unchanged, and under the `ceilings-*` sets it and this table are how cost is judged.

## Grading, reconciliation and freezing

`grade` does the following in order:

1. **Blinding.** For every assignment with an answer key, it normalizes the answer with the A-gate grader: citations become seed-document line selectors, and record IDs, digests and tool names are stripped. It writes `grades/blinded.json` with random response IDs in seeded shuffled order. The rows carry only the key reference, never the arm or model.
2. **Answer scoring.** It scores the rows into `grades/answer-grades.json`. Only then does it write `grades/assignment-map.json`. A planned assignment with no answer still gets a row and misses every warranted item.
   False promotions use the guards of `grade-a-gate.py` (bn-1pk6, see [Known rubric limitations](../release/families/README.md#known-rubric-limitations)). The guards changed the false-promotion secondary and the W14 measure. They apply to trials planned after bn-1pk6 merged. A trial planned before it keeps the grader whose digest its plan pinned under `harness_inputs`. Re-grading such a trial with the new grader is a deviation and must be reported as one.
3. **Mechanics.** It grades mechanics separately into `grades/mechanics/<id>.json`, each on a scratch copy, so the run's final snapshot stays as the participant left it.
4. **Joined records and summary.** It writes `grades/graded-runs.json`, one row per planned assignment, including runs that never happened (`not_run`). It also writes `grades/summary.json`, descriptive counts with denominators. The paired, family-clustered analysis is W14.13: see [Analysis](#analysis-w1413).
5. **Reconciliation.** It writes `grades/reconcile.json`: planned against attempted assignments, statuses, aborted attempts, deviations and any reused session ID.
6. **Freezing.** It writes `frozen.json`, the SHA-256 of every file in the trial and a digest over that list. Then it removes write permission from the whole tree. `run` and `grade` refuse a frozen trial. `verify` recomputes the hashes and reports changed, missing and added files. The freeze is tamper-evident, not tamper-proof: the owner can restore write permission, and `verify` then shows any edit.

## Record format

The trial directory has this layout. W14.07 and W14.13 read it.

```
plan.json  plan.sha256        frozen schedule and inputs (schema inv.release-trial-plan.v1)
frozen/investigation          the binary under test
runs/<id>/run.json            the run record (inv.release-trial-run.v1, run-record.schema.json)
runs/<id>/<phase>.jsonl       transcript per phase: started, model, shell, fault, source_injected,
                              premature_handoff, nudge, submitted, deadline, backend_error, finished
runs/<id>/<phase>.trace/      raw syscall traces, one per shell call
runs/<id>/answer.json         the four submitted fields, or null
runs/<id>/calls.jsonl         CLI calls {argv, stdout_bytes, exit?, phase, shell_call, via} and
                              file reads {file, bytes, phase, shell_call, via: "trace"}
runs/<id>/work/               the final workspace: journal (CLI arm) or notes (notes arm)
runs/<id>/handoff/  review/   family and lookup snapshots at handoff and at the review checkpoint
runs/<id>/evaluator/          setup records, the proxy plan and proxy call log; never mounted
runs/<id>/tmp/                the participant's /tmp (bwrap), shared with bridged CLI calls
reruns/<id>-<n>/              an attempt that failed on infrastructure, kept as it ended
grades/…  deviations.jsonl  aborted/  frozen.json
```

**Run record (`run.json`).** The top-level fields are as follows:

- `assignment`: the planned row, with `id`, `sequence`, `block`, `block_seed`, `task_type`, `task`, `family`, `variant`, `domain`, `twin`, `stage`, `condition`, `primary`, `model`, `arm` and `order`.
- `plan_sha256`, `started_at` and `finished_at`.
- `environment`: the binary digest checked at start, the model and its identifier, the backend, the sandbox and the trace.
- `status`: `completed`, `timed_out`, `budget_exhausted`, `crashed`, `harness_error` or `harness_refused`. It is the first phase status that is not `completed`.
- `phases.<name>`: `session_id`, `role`, `status`, `interruption` (`submitted`, `marker`, `returned`, `returned_without_marker` or `null`), `nudges`, `transcript`, `prompt_sha256`, `answer_expected` and `cost`.
- `rerun`, on a rerun: `attempt` (2 for the first rerun), `reason` (`infrastructure`) and `earlier`, each earlier attempt's path, status, session IDs and backend errors. `infrastructure_failure`, on a `crashed` attempt: its `backend_errors`.
- `boundary`, for family and lookup runs: the A-gate review and handoff facts.
- `setup`, for tasks 5–10: the evaluator record's path.
- `isolation`: the probe result, plus `content_scan` and `content_scan_final`.
- `snapshots.final`, and for family and lookup runs also `handoff` and `review`: each has a path, a tree digest, a journal event count and a list of notes files.
- `answer` and `calls`: relative paths, or `null`.
- `cost.phases` and `cost.total`, as described in [Cost capture](#cost-capture).
- `setup_and_harness_ms`.

The self-test checks every run record of the dry run against `run-record.schema.json`.

## Analysis (W14.13)

`scripts/analyze-release-trial.py` is the release gate's pass rule. It reads one graded and frozen trial directory and applies the [preregistration](../../docs/release-trial.md) ("Primary outcome and decision" and "Execution and analysis") to the records in [Record format](#record-format). It only reads the trial.

```sh
python3 scripts/analyze-release-trial.py TRIAL --expected-digest FROZEN-DIGEST \
  --output TRIAL-analysis.json --markdown TRIAL-analysis.md
python3 scripts/analyze-release-trial.py DRY-RUN --allow-non-gate               # development or exploratory trial
python3 scripts/test-analyze-release-trial.py --bin target/debug/investigation  # tests (cargo test runs them)
```

The exit status is 0 when a report is written, whether the verdict is PASS or WITHHELD. It is 2 when the trial is refused. Write the outputs outside the frozen trial, which is read-only.

**Admission.**

1. The trial must have `frozen.json`. The harness's own `verify()` recomputes every file's SHA-256 and the digest over that list. A changed, missing or added file refuses the trial. `frozen.json`'s `plan_sha256` must equal the digest of `plan.json` and the content of `plan.sha256`. `--expected-digest` also requires the frozen digest to equal one recorded elsewhere, such as in the release manifest. These checks apply with or without `--allow-non-gate`.
2. The harness's `admit_to_gate()` refuses a development plan and an exploratory plan. With `--allow-non-gate`, the script reports such a trial anyway. The report is labelled `NOT GATE EVIDENCE`, `gate_evidence` is `false`, and the verdict is always WITHHELD.
3. `grades/graded-runs.json` must hold exactly one row per planned assignment.

**Method.**

- **Rows.** The primary analysis uses only `primary: true` rows: 672 on the sealed split (84 families × 2 variants × 2 models × 2 arms).
- **Outcome.** A row's outcome is `answer_grade.accuracy`, the proportion of warranted rubric items present. `grade` grades every planned assignment that has a key. This includes runs that timed out, exhausted a budget or never ran. A missing answer is graded as empty and misses every warranted item. A row with `answer_grade: null` scores 0. No row is excluded: the frozen plan has no invalidation policy, so every status counts as attempted.
- **Estimator.** For each family, variant and model, d = accuracy(`inv`) − accuracy(`notes`). Each such cell must have exactly one row per arm. The family effect is the mean of its cells. The estimate is the mean over domains of the mean family effect in each domain. Families therefore weigh equally within a domain, and the four domains weigh equally.
- **Wall time.** A run's wall time is the sum of `wall_ms` over its phases (investigator plus successor). `setup_and_harness_ms` is excluded. The value is `cost_total.wall_ms`. If that is null, the script sums the phases in `run.json` that carry `wall_ms`. A planned run with no record has no wall time, and the script leaves it out of the means and reports the count. Such a trial is incomplete, so its verdict is WITHHELD. The mean per arm is the plain mean over primary runs. The ratio is the CLI mean divided by the notes mean. In a complete trial every family has four runs per arm, so this mean equals the family-weighted mean.
- **Bootstrap.** The script uses `random.Random(872308)`. Domains are sorted by name, and the families in each domain are sorted by ID. For each of 10,000 replicates and each domain in that order, it draws n_d indices with `randrange(n_d)`, where n_d is the domain's family count. This is a resample with replacement that keeps every domain's count. Every statistic is recomputed on the resampled families, and all statistics use the same draws, so the wall-time interval is paired with the accuracy interval. The 95% interval is the 2.5th and 97.5th percentiles, by linear interpolation between order statistics (h = (B − 1)p, numpy's default).
- **Verdict.** The verdict is PASS only if all of these hold:
  - the accuracy interval's lower endpoint is at least +0.10;
  - the **point** ratio of CLI to notes mean wall time is at most 1.25 (the preregistration says "mean … at most 1.25 times"; the ratio's interval is reported but not tested);
  - `reconcile.json` says `complete`, and attempted equals planned;
  - there are 672 primary rows;
  - the trial is gate evidence.

  Otherwise the verdict is WITHHELD, and the report lists every failing reason. The comparisons allow 10⁻⁹ for floating-point rounding.

**Diagnostics.** These never change the verdict.

- **False promotions and missed warranted answers per arm.** Each is given as runs and as items, with numerator and denominator, for all runs, completed runs and interrupted runs. The item denominator for an ungraded row comes from a graded row of the same family and variant.
- **Zero observed errors.** For a class with zero observed errors in an arm, the report gives the exact one-sided 95% binomial (Clopper–Pearson) upper bound, 1 − 0.05^(1/n), with n the number of independent families. The rule of three (3/n) is shown beside it.
- **Domain and model.** The report gives per-domain and per-model estimates, intervals and sample sizes.
- **Twin types.** For each twin type (`missing`, `cosmetic`), the report gives the family effect and the twin-variant effect, as plain means over that type's families. It also gives the original-variant effect.
- **Complete variants.** Per arm, the report gives the fraction of variants for which every model observation has all warranted items and no unwarranted promotion.
- **Cost, statuses and deviations.** Per arm, the report gives sums and means of every summed cost counter: raw and metered tokens (`input_tokens`, `uncached_input_tokens`, `cached_input_tokens_reported`, `budget_input_tokens`), shell calls, preparation calls, and discovery and evidence bytes, with null counts and read depth. It also gives status counts, and lists deviations by kind and aborted attempts.

**Secondary outcomes.** These are lookups, tasks 5–10 and any other `primary: false` row. The report lists them separately, as descriptive counts and means per arm, and they never feed the verdict.

**Reproducing.** The report records the frozen digest, the plan SHA-256, the SHA-256 of the analysis script and of the harness, the seed, the number of resamples and the resampling rule. Rerun the same script on the same frozen trial and the report is the same, byte for byte.

## What the dry run shows

The self-test dry run uses one model. On the development set it plans 31 assignments:

- 16 family runs: four domains, original and twin, both arms;
- 2 lookup runs;
- 2 runs each of tasks 5, 6 and 8;
- 5 runs of task 7: stage 1 in both arms, stage 2 with `guardrails-off` in both arms, and stage 2 with `guardrails-on` in the CLI arm;
- 1 run each of tasks 9 and 10.

The default `dry-run` uses two models and doubles this to 62. With bubblewrap and strace, all 31 runs complete in about 6 s with six parallel workers on an idle host; parallel dry runs start the slowest task types first. Every run has:

- transcripts;
- an answer where its task asks for one;
- a final snapshot with journal events (CLI arm) or notes files (notes arm);
- a cost record in which every field is metered;
- an isolation probe that passes, and empty content scans.

The checks also confirm these points:

- In CLI-arm family runs, the review checkpoint stages the update, and the handoff snapshot holds a journal.
- Task 6's notes fault fires.
- The bridge feeds the task 5–7 proxy log.
- Grading is blind, and every mechanics grader runs without error.
- Reconciliation is complete.
- The frozen tree is read-only, refuses a rerun, and an edited record fails `verify`.
- The input meter charges the conversation delta: the same scripted conversation, reported whole as new input or with the resent part as cached, is charged the same; a reply that sums two host requests is not charged twice; and the charge never goes below 0. A CLI-arm family run completes when the stub reports the resent part of each prompt as cached, and the cached input is recorded.
- A bridged task-6 CLI call reads a file the participant wrote to `/tmp` in the same shell call (`record --input /tmp/x.json` answers `INVALID_INPUT` for its placeholder envelope, not `IO_FAILURE`), and the file is still there at the next shell call. Without the shared `/tmp` the check fails with `IO_FAILURE`.
- A text-only first turn gets one nudge, with the same text in both arms, and the run then submits; a participant that never calls a tool ends after its second turn.
- A backend failure on the first call is rerun once and the rerun completes; a backend that always fails is rerun once, keeps `crashed` and records `infrastructure_failure`; both attempts are kept under `reruns/`, logged as deviations, counted again on resume, listed in reconciliation and marked on the graded rows.
- A sealed `plan` and `run` refuse `ADAPTER_DEBUG_DIR`, and a development trial accepts it. A failing `--before-each` stops a run before the assignment starts and logs the stop. A passing one lets the assignment run and sees its ID.
- A one-model sealed plan is refused without `--exploratory` and accepted with it. An exploratory development trial carries the label in its plan, `grade`, summary, reconciliation and `verify` outputs, and the gate's admission rule refuses it. The normal dry run's plan and outputs carry no exploratory field.

The stub's placeholder answers score 0, apart from an incidental citation hit on task 8. The mechanics graders give the expected results for a participant that only reads: the task 5 and task 7 journal checks pass because nothing was written; task 6 passes in the notes arm, where the stub's appended line triggers the fault and the colleague's line survives, and fails in the CLI arm, where the conclusion was never brought up to date; task 8 fails on the missing caveat; and the task 9 and 10 checks fail because no review or closure was recorded. These scores are not results. They show only that every grader runs on real run records. `--sandbox none` runs the same dry run without isolation or a trace, and the self-test passes in that mode as well. CI hosts without a usable bubblewrap use that mode automatically.

## Development dry-run set

[`dry-run/manifest.json`](dry-run/manifest.json) lists four synthetic families, one per domain, and one lookup. They are registered in `fixtures/family-registry.json` under the `development` split, with sources in `fixtures/development/release-dry-run/`. The set also lists one development instance for each of tasks 5–10. The keys in [`dry-run/keys/`](dry-run/keys/) use the A-gate rubric format and carry `reference_answers` and an `overclaim_answer`. The self-test checks that each reference answer scores every warranted item and that each overclaim answer is flagged. The set exists to exercise the harness. A builder wrote it, so its results support no claim.

## Development loop

`scripts/iterate.py` plans, runs, grades and compares development trials on a spent set, with no owner steps. It passes development-only subset options to `plan`: `--subset-family`, `--subset-variant`, `--subset-task-type` and `--subset-arm`. These filter the units before scheduling, so blocks stay whole, and the plan records them under `subset`. A sealed plan refuses them. See [iterate.md](iterate.md).

## Known limits and seams

- **Sealed tasks 5–10 are not authored yet.** W14.03 and W14.04 built development instances only. The seal, the commitments, the opened layout and the plan's checks exist (W14.05b). The instances themselves must come from authors who did not build the product (see [Trial-task instances](../release/families/README.md#trial-task-instances-w1405b)), and the owner seals them with the passphrase. Until then, the sealed plan takes only `--families-only`.
- **Sealed task 5–7 rehearsals are content-independent.** The scripted correct and trap paths in `trial-tasks.py rehearse` are written against the development families. For another instance, `trial-tasks.py check` covers prompts, rubric answers, and setup and grading in every arm, stage and condition. It does not play a correct or trap path. Task 8–10 instances carry their own rehearsal, and `self-check` plays it.
- **Bridged runs show a Python shim.** In bridged runs (tasks 5–7), `/tools/investigation` is a Python script, not the ELF binary, and the binary's own file reads are not traced. Both arms of a task are metered the same way.
- **No notes arm for tasks 9 and 10.** Task 9 and 10 runs are in the CLI arm only.
- **Isolation is not proof against every leak.** The checks are a path probe and a byte-identical scan. A key that was paraphrased or re-encoded into the work directory would not match. Keys never enter a run by construction: only `grade` reads them.
- **Parallel dry runs inflate wall times.** With `--parallel`, wall times include contention. Sealed runs are serial.
