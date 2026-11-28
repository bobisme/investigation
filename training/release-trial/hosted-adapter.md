# Operator adapter for hosted CLIs (W14.08a)

This page is a recipe. The repository ships no host-specific adapter (see [Backends](protocol.md#backends)). The operator's adapter for the sealed run lives outside the repository, in `~/.local/share/investigation-evaluator/adapter/`. This page says how it is laid out, how to check and pin it, and what the development dry run showed. The adapter only ever sees the conversation the harness sends it, so it works the same for any task content.

## Layout

| File | Role |
|---|---|
| `adapter.py` | The adapter. It handles one request per process and keeps no state between calls. |
| `hosts/claude-2.1.332` | A copy of the Claude Code binary, read-only. |
| `hosts/codex-0.172.0/` | A copy of the Codex release tree, read-only. |
| `hosts/codex-0.172.0.json` | The size and SHA-256 of every file in that tree. |
| `hosts/pi-1.7.0/` | Adapter 3 only: a copy of the files pi 1.7.0 loads (`bin/bun`, `package.json`, `dist/bundle/`), read-only. |
| `hosts/pi-1.7.0.json` | The size, mode and SHA-256 of every file in that tree. |
| `verify_clean.py` | The credential check for a run's outputs. |
| `check_pipes.py` | A check that sandbox files of any size arrive whole through their pipes. It uses no login and calls no model. |

The binaries are copies so that an automatic update of either CLI cannot change the host during a trial. The command line names the binaries and the manifest, so the plan pins their digests together with the adapter's (see [Pinning the adapter](protocol.md#pinning-the-adapter)). The adapter checks the rest of the Codex tree against the manifest: by size and mode on every call, and by SHA-256 at `describe`.

## Models

| Plan name | Host | Model | Effort |
|---|---|---|---|
| `haiku` | `claude -p` | `claude-haiku-5-5` (pinned; the alias resolved to it on 2026-11-25) | `low` |
| `gpt-6-luna` | `codex exec` | `gpt-6-luna` | `low` |
| `inkling-2-mini` (adapter 3, exploratory only) | `pi --print` | `ingine/inkling`, served as `inkling-2-mini-abliterated` | thinking `medium` |

The adapter uses each host as a completion engine. The host gets no tools of its own:
- Claude runs with `--tools ""`, an empty strict MCP configuration and no setting sources. It writes nothing outside the sandbox's tmpfs home (`--no-session-persistence`).
- Codex runs with its shell and agent tools disabled, a read-only sandbox, and its base instructions replaced.

The host writes the agent's next message as JSON: content plus calls to the tools the harness offered. The adapter converts that JSON into the protocol reply. A reply that does not parse is retried once. A Claude reply must report the pinned model and no other.

A host call that runs past its cap is stopped and tried again, within the session's deadline. The cap is 20 s for Claude, which is retried up to 2 times, and 60 s for Codex, which is retried once. Successful Claude calls took at most 14 s in the dry runs, and Codex calls up to 46 s. A stopped call reports no usage, so its tokens are not metered. The reply counts it in `host_stalls`.

## Prompt layout

Each request carries the whole conversation, and every call starts a fresh host, so the host's prompt cache is the only way a call can reuse the previous call's input. A cache serves a request only up to the point where it stops matching an earlier request. The layout therefore puts all the fixed text first and sends the conversation after it, with nothing after the conversation.

- **Claude (adapter 2, bn-1xdb).** The system prompt holds the fixed text: the adapter's protocol, the agent's system instructions, the tool list and the reply format. The conversation follows as turns. Each run of user and tool messages is one user turn, with one JSON message per line. Each agent message is an assistant turn, written in the reply format. The latest user turn is the prompt. The adapter writes the earlier turns as a Claude Code session file, sends it through a pipe into the sandbox's tmpfs home, and passes `--resume`. The file is rebuilt from the request on every call, so the adapter still keeps no state between calls. Claude caches a request only at its end, and Claude Code adds its own environment turn after the prompt. A single growing prompt therefore never matched the cache. With adapter 1, the median cache read was 674 tokens per call. A probe that moved the fixed text first but kept the conversation as one growing prompt read only the 531-token system prompt from the cache. With the turn layout, a call reads the previous call's request from the cache, and new input is the latest turn plus about 300 tokens.
- **Codex (unchanged).** Codex sends the instructions file and one prompt with the tool list, the conversation and a closing line. Its cache matches on any token prefix, so the conversation part already matches the previous call. The Codex prompt is byte-identical to adapter 1.

Temperature, seed and a per-response output cap cannot be set on either host, so `options` has no effect. The `describe` metering statement says so, and the plan records that statement.

## Sandbox and credentials

Each host call runs in its own bubblewrap sandbox. The sandbox has:
- a read-only `/usr` and the network files of `/etc`;
- the network;
- an empty `/work`, a tmpfs `/tmp` and a tmpfs home;
- a cleared environment.

The login, and for Claude the session file, reach the sandbox only through a pipe (`bwrap --file`) into the tmpfs home. A writer thread fills each pipe while bwrap reads it, so a file's size is not limited by the pipe's capacity. The adapter joins the writers before it returns. No copy of a credential is written to disk. Only the current access token is passed, never a refresh token, so a host cannot rotate the owner's login. The adapter refuses a token that expires within 15 minutes. Everything it writes is scrubbed of the token values first.

## Checking and pinning

The command line, where `A=~/.local/share/investigation-evaluator/adapter`:

```sh
/usr/bin/python3 -I $A/adapter.py --claude $A/hosts/claude-2.1.332 \
  --codex $A/hosts/codex-0.172.0/bin/codex --codex-manifest $A/hosts/codex-0.172.0.json
```

1. Run `release-trial.py adapter-check --backend-command '…' --model haiku --model gpt-6-luna` with exactly that line. The plan expands `$A` to the absolute path.
2. Pass the same line to `plan` as `--backend-command`. Pass one `--adapter-sha256` each for `adapter.py`, the Claude binary, the Codex binary and the manifest, using the reviewed digests (see [Digests](#digests)).
3. To get timing and token counts per host call, set `ADAPTER_LOG=/outside/repo/adapter.log` for `run`. The log never holds message content.

   **Never set `ADAPTER_DEBUG_DIR` for a sealed run.** It is for development diagnosis only. In the sealed split, `plan` and `run` refuse to start while it is set in the environment the adapter inherits. With it set, Claude runs with debug logging on stderr, and the adapter keeps the scrubbed stderr of each stalled Claude call in that directory. Debug output can carry conversation content. The adapter refuses a directory inside a git work tree.
4. Run `/usr/bin/python3 -I $A/check_pipes.py`. It sends files of 1 KB, 3 MiB and 12 MiB into a sandbox and checks each one's SHA-256 there. It also checks that an unread pipe does not hang the adapter.
5. After the runs, run `/usr/bin/python3 -I $A/verify_clean.py TRIAL-DIR LOG-DIR`. It fails if any file holds a credential value of either login, or if a credential file exists under those directories or the adapter directory.

## Login lifetime

The adapter never refreshes a login. On every call it re-reads `~/.claude/.credentials.json` and `~/.codex/auth.json`, and it refuses a call whose access token expires within 15 minutes. A sealed trial runs for hours, and a Claude access token can expire during it: on 2026-11-25, one expired at 22:15 local during the bn-1xdb runs. The owner's own Claude Code session refreshed it at 22:10, 5 minutes before expiry and inside the adapter's 15-minute margin, so Claude calls were refused for about 10 minutes. The new token was good for about 8 hours. Waiting for such a refresh is therefore not enough: the operator refreshes on purpose.

**What the record shows for a refused call.** The adapter exits non-zero with `adapter refused: the Claude access token expires within 15 minutes`. The harness records a `backend_error` event with that message, and the session ends as `crashed`. The assignment still counts as attempted and appears in reconciliation, so a refusal costs a real assignment. It must be prevented, not retried.

**Operator plan.** Sealed assignments run serially. One assignment's sessions take at most 330 s (210 s for the investigator and 120 s for the successor), plus setup and grading time. The operator passes the adapter's login check to `run` as `--before-each`, requiring at least 30 minutes: 15 for the adapter's margin and 15 for the assignment.

```sh
CHECK="/usr/bin/python3 -I $A/adapter.py --claude $A/hosts/claude-2.1.332 \
  --codex $A/hosts/codex-0.172.0/bin/codex --codex-manifest $A/hosts/codex-0.172.0.json --check-login 30"
release-trial.py run TRIAL --opened OPENED --backend-command "…" --before-each "$CHECK"
```

1. Before each assignment, `run` runs the `--before-each` command, with `RELEASE_TRIAL_NEXT` set to the assignment's ID. The login check prints the minutes left for each login and exits 3 when either has less than the required time. It reads only the expiry times.
2. On a non-zero exit, `run` stops before that assignment starts and exits 3. It records no attempt for that assignment or any after it. It logs `run_stopped_before_assignment` in `deviations.jsonl`, with the exit code and the assignments not started, and says on stderr how many were not started.
3. The operator refreshes the login with the host's own client, outside the adapter: an ordinary Claude Code or Codex session in the owner's account refreshes the credential file. The operator then runs the same `run` command again. It skips assignments that already have a `run.json`, so it resumes at the assignment that was not started.

The pause falls between assignments only, never inside one. `--before-each` refuses `--parallel`.

## Adapter 3: the exploratory inkling host (bn-1web)

Adapter 3 adds one model, `inkling-2-mini`. It serves `haiku` and `gpt-6-luna` exactly as adapter 2 does. A plan that uses `inkling-2-mini` must be `--exploratory` (see [Exploratory plans](protocol.md#plan-what-is-frozen-before-any-run)), so its runs are never gate evidence.

**Host.** `inkling-2-mini` is the owner's RunPod deployment. pi reaches it as provider `ingine`, model `inkling`, through the owner's SSH tunnel at `http://127.0.0.1:8003/v1`. The server is OpenAI-compatible. Its `/models` answers without a key and lists `inkling-2-mini-abliterated`, with no revision. `describe` records what `/models` reports. Every reply must name `inkling-2-mini-abliterated` as its `responseModel`, or the adapter refuses it.

**pi as a completion host.** The adapter runs pi 1.7.0 with its pinned bun, in the same bubblewrap sandbox as the other hosts. The flags are `--print --mode json --no-session --no-tools --no-extensions --no-mcp --no-skills --no-prompt-templates --no-themes --no-context-files --no-approve --offline`. A settings file in the tmpfs home turns off pi's retries and compaction. The system prompt (`--system-prompt`) holds the adapter's protocol, the agent's system instructions, the tool list and the reply format. The prompt holds the conversation, one JSON message per line, and a closing line, as in the Codex layout. pi could resume a session file, but its sessions store their own system messages, so one prompt keeps the request exactly what the adapter writes.

**Checks on every call.** pi's JSON output records the request's system message. The adapter refuses a call unless that message holds only the adapter's prompt and pi's `<cwd>` line. It also refuses a reply from another provider or model, a reply with a block other than text and thinking, and a pi error. A probe with an `AGENTS.md`, a `CLAUDE.md` and a skill planted in `/work` and in the home showed this. Without the flags, pi put the files into the system prompt. With the flags, the system message held only the two sections, and pi opened none of the context files. pi still listed the skill directories and opened the planted `SKILL.md` files, but put nothing from them in the prompt. The adapter's tmpfs home holds no skills. A trace of one adapter call showed one program (`/opt/pi/bin/bun`), one connection (`127.0.0.1:8003`), and no file read outside the pinned tree, the system and the tmpfs home.

**Credential.** pi's key for `ingine` is in `~/.pi/agent/models.json`, as `!cat ~/.config/inkling/api-key`. The adapter reads that file itself and runs no command. It refuses any other command form. It passes only the `ingine` entry, with the key in it, through a pipe into the sandbox's tmpfs home. No other provider and no `auth.json` reach the sandbox. The key is scrubbed from all output. `verify_clean.py --pi` also looks for it, and fails if it cannot resolve it.

**Pinning.** The command line adds `--pi $A/hosts/pi-1.7.0/dist/bundle/cli.js --pi-manifest $A/hosts/pi-1.7.0.json`. Without them, the adapter serves only `haiku` and `gpt-6-luna`. The plan pins `cli.js` and the manifest. The adapter checks the pi tree against the manifest: size, mode and write permission on every call, and SHA-256 at `describe`. The tree holds the files a traced call loaded (`package.json` and the bundle), plus bun.

**Weights.** The owner states the weights, and `describe` records the statement. The adapter cannot check it, because the weights live on the pod.

| Item | Value |
|---|---|
| Hugging Face repository | `satellitedown/Inkling-2-Mini-abliterated-ingine` |
| Revision | `cea73d67cd0e424c14c8b5cd276a9a2c2a5d7cbd` |
| Engine | ingine `226aa2e` plus the cached-tokens patch |
| `model-00001-of-00001.safetensors` (SHA-256 as the pod reports it) | `65e60f51aa1284d4fb022584908c315270334d991828bb774af60584523539d1` |
| `inkling-2-mini-abliterated.safetensors` | `45686f11454c98c9e393aac4129695d0c2b86e90327e7f61421eff470bc0dcb9` |
| `mtp.safetensors` | `7c3b651317f01f73bcf4e1dceba66ef8b7e1a1eac6bc171e882e690a4b10a1d2` |
| `model.safetensors.index.json` | `c1631065b7b00787993522dddc66a68b3abee869192977fb3dcb796e63bc5838` |

**Metering.** pi reports the server's usage. `prompt_eval_count` is `usage.input` plus `usage.cacheWrite`, `prompt_eval_cached_count` is `usage.cacheRead`, and `eval_count` is `usage.output`, reasoning included. pi's `input` is the prompt tokens less the cached tokens. Since the cached-tokens patch, the engine reports its prefix cache in `cached_tokens`. Its cache holds one active conversation. Other conversations are parked, and an evicted one is evaluated again and reports no cached input. Inkling runs must therefore be serial. A prompt that is served from the cache entirely has no new input, so the conformance checks accept a `prompt_eval_count` of 0 when `prompt_eval_cached_count` is above 0. A pi call that runs past 60 s is stopped and tried once more, as for Codex. Each reply lists `served_models`, one per call.

**Login check.** The `ingine` key does not expire. With `--pi`, `--check-login` reports pi as not applicable and checks only the Claude and Codex logins.

### Development dry run with adapter 3 (2026-11-27, bn-1web)

The dry run was an exploratory plan on the development split with `inkling-2-mini` only. It ran 14 of the 31 planned assignments serially: one per task type and arm, with task 7 at stage 1. All 14 ran to a recorded end, with no harness errors: 7 completed and 7 exhausted a budget. None timed out. `grade`, `verify` and `verify_clean.py --pi` passed, and every output carried the exploratory label.

- **By arm.** In the notes arm, 5 of 6 completed. In the CLI arm, 2 of 8 completed and 6 exhausted the budget.
- **Host.** 165 host calls, with no stall, no refusal and no host error. Every call reported `inkling-2-mini-abliterated`. The median call took 2.6 s (90th percentile 4.3 s, maximum 7.6 s).
- **Format.** 23 calls (14%) did not match the reply format. The retry recovered 19 of them. 4 turns ended as text with no tool call.
- **Budgets bind on input.** Every exhausted session reached its input budget, after 8 to 17 turns. The server reports no cached input, so each turn's whole prompt counts. The median call sent 4,200 input tokens, and the largest 40,000. Output and time stayed far inside their budgets: at most 5,900 output tokens and 53 s per session. Under these budgets, inkling's CLI-arm sessions run out of input much as `haiku`'s did with adapter 1.

### Development dry run with the cached-tokens engine (2026-11-27, bn-1web)

The third dry run used adapter 3 with the weights pin (`f262baa2…`), the patched engine and the same 14 assignments, serially. All 14 ran to a recorded end, with no harness errors: 8 completed and 6 exhausted their input budget. None timed out. In the notes arm, 5 of 6 completed. In the CLI arm, 3 of 8 completed. `grade`, `verify` and `verify_clean.py --pi` passed.

- **Host.** 154 host calls, with no stall, no refusal and no host error. The median call took 2.7 s (maximum 7.0 s). 19 calls (12%) missed the reply format, and the retry recovered 13 of them.
- **Cache.** The cache served almost nothing. Every one of the 136 calls after a session's first reported no cached input. Only 3 first calls, whose prompts repeated an earlier prompt exactly, were served from the cache. A probe showed why: the engine serves a prompt only when it repeats a cached one exactly. A prompt with one changed line or one added paragraph reported no cached input, not even for the shared system prompt. The adapter's one-prompt layout changes the end of each prompt, so it never matches. Proper turns, through a pi session file, might match if the engine also serves an exact extension of the cached conversation. That is not tested.
- **Input.** The median call counted 4,800 new input tokens, and the largest 33,600. Every exhausted session reached its input budget.

## Digests

| File | SHA-256 |
|---|---|
| `adapter.py` (adapter 3 with the weights pin, bn-1web; pending review) | `f262baa22333917dde26f6b8c89f484b7aedbfd841c7b45df6655689443f086e` |
| `adapter.py` (adapter 3 as first approved, without the weights pin) | `f9ad2474cf1239638342e259911b15d007e9c5f5d4289e064651779130c14cc4` |
| `hosts/pi-1.7.0/dist/bundle/cli.js` (adapter 3) | `e79626f2dd6f94aa45d30f3fa63cd84319a6eefcd150b353cfaf274366926774` |
| `hosts/pi-1.7.0/bin/bun` (bun 1.4.0, adapter 3; inside the manifest) | `33d56b070be6a9e3da0ab013038b43d1645d0534ca811ecdba4472599117eb4b` |
| `hosts/pi-1.7.0.json` (adapter 3) | `5360bd399215a4f32b25996d9b01a7ea88bab5a28e2c232057747cc0ea11c838` |
| `adapter.py` (adapter 2, bn-1xdb; pending review) | `a1b7d69b5fba895f81aa3cb353257787ecb44dc466690ede18cf2122fa36565d` |
| `adapter.py` (adapter 1, bn-1ztx) | `738ef80d82478351ced384c93df6277da91ce8222de74166e01c43ec6dd9afab` |
| `hosts/claude-2.1.332` | `a2df1f41bb00250992926420d0063f89b127cb81abdd284dbefb80c50ff1d026` |
| `hosts/codex-0.172.0/bin/codex` | `ad83b94c093f0cdd8176a6bc8005a461bdf23a759863e157d40f562b8a9d664d` |
| `hosts/codex-0.172.0.json` | `9661eaf36b87dad95c101a8b85c05b387e942b14579aa8fb1f9dfc8eef6f273a` |
| `verify_clean.py` (adapter 3, with the pi key; not pinned by the plan) | `3fdc8c0a8792fd11d8e27498cd1da326f09054327c4d1d9b66356cc575a91b4c` |
| `verify_clean.py` (adapter 2; not pinned by the plan) | `949839db004e506ce1e15739700aff57f9eb73176063e40e06eee988929dfda7` |
| `check_pipes.py` (not pinned by the plan) | `bd5410813d9a0f6d9a5e29b0a1830aa59a74687db1f634b44f7dcd7691d72071` |

Adapter 2 changed only `adapter.py` and added `check_pipes.py`. Adapter 3 changed `adapter.py` and `verify_clean.py`, and added the pi tree and its manifest. The Codex manifest that the adapter 3 checks used was rebuilt from the same Codex release, so its own digest differs from the one above. The first two dry runs below used adapter 1.

## Development dry run (2026-11-25)

The dry run used the development split, both models and the pinned adapter. It ran 11 assignments: every task type with `haiku` (the family in both arms), plus a lookup and task 7 stage 1 with `gpt-6-luna`.

- **Completion.** Every assignment ran to a recorded end: 3 completed and 8 exhausted a budget, with no harness errors. `grade`, `verify` and `verify_clean` passed.
- **Reliability.** `adapter-check` passed all 11 checks in each of three runs against the final adapter. The dry run had no format errors and no host stalls.
- **Latency.** The median `haiku` call took 2.5 s and the median `gpt-6-luna` call 9.3 s.
- **Cost.** The `haiku` runs totaled USD 0.30 at Claude's list price, which the subscription does not charge. Codex reports no price.

**Budgets bound on input.** Each turn resends the whole conversation, and the harness then counted reported cached input as input. Most sessions therefore reached the 180,000 or 95,000 input-token budget after 6 to 20 turns. CLI-arm sessions reached it sooner, because CLI output is longer. The pilot's local engine reported only the prompt tokens it newly evaluated, and the budgets were sized on it. The owner then decided that the budget counts newly evaluated input only (see [Input budget meter](protocol.md#input-budget-meter) and the second dry run below).

**Codex input is inflated.** `codex exec` makes several model requests for one turn and adds about 5,000 tokens of fixed context to each. One turn with a 2,000-token prompt was metered at 18,000 to 60,000 input tokens. In an earlier dry run with the same Codex settings, a `gpt-6-luna` family run used 650,000 input tokens in 9 turns. As configured, Codex is a poor completion host under these budgets.

## Development dry run under the new input meter (2026-11-25, bn-2amv)

The second dry run used the same pinned adapter and the budget meter that counts newly evaluated input only. It ran 28 assignments: every task type with each model, in both arms where the task type has both. All 28 ran to a recorded end, with no harness errors: 20 completed and 8 exhausted a budget. `grade`, `verify` and `verify_clean` passed. The `haiku` runs totaled USD 0.33 at list price. The median call took 2.1 s for `haiku` and 10.7 s for `gpt-6-luna`. `gpt-6-luna` had 2 format errors and 1 stall, and the adapter's retry recovered from each of them.

Model turns per session, with `x` for a session that exhausted its input budget. Family and lookup runs have an investigator and a successor session (shown as investigator/successor). Every other task type has one session.

| Task | `haiku` notes | `haiku` CLI | `gpt-6-luna` notes | `gpt-6-luna` CLI |
|---|---|---|---|---|
| family | 10/4 | 11x/8x | 3/3 | 4/3 |
| lookup | 6/4 | 8/6 | 3/3 | 3/3 |
| task 5 | 5 | 7x | 3 | 6x |
| task 6 | 6 | 13x | 3 | 8 |
| task 7, stage 1 | 5 | 7 | 3 | 5 |
| task 8 | 8x | 7x | 4 | 2 |
| task 9 | — | 10x | — | 6 |
| task 10 | — | 10x | — | 6 |

**`gpt-6-luna` no longer runs out.** 13 of its 14 runs completed. Under the old meter, 9 of its 18 sessions would have been stopped. Codex reports most of each turn's input as cached: newly evaluated input per call had a median of 12,000 tokens (range 2,500 to 51,000), against a median of 20,000 cached. The one exhausted run, task 5 in the CLI arm, reached 108,000 of 95,000 tokens in 6 turns. `gpt-6-luna` ends its sessions early: 2 to 8 turns and at most 7 shell calls.

**`haiku` still runs out in the CLI arm.** The new meter did not change `haiku`: every session that exhausted would also have exhausted under the old meter. Claude reports a median cache hit of only 674 tokens per call (at most 1,649), so nearly all of the input is counted as new. The adapter sends the conversation as one prompt and adds its reply instructions after it. Each turn's prompt therefore does not extend the previous one, and the host rereads the whole conversation as new input. 6 of the 8 `haiku` CLI-arm runs exhausted the budget, and 1 of the 6 notes-arm runs. A prompt layout that puts the fixed text before the conversation would let the cache work. That is a change to the pinned adapter, and it needs a new review and pin.

## Development dry run with adapter 2 (2026-11-25, bn-1xdb)

The third dry run used an earlier build of adapter 2 (`29ea546f…`, with a 60 s cap and one retry for Claude), seed 20261125 and the same 28 assignments as the bn-2amv run. All 28 ran to a recorded end: 25 completed, 2 exhausted a budget and 1 timed out. `grade`, `verify` and `verify_clean` passed. `adapter-check` passed all 11 checks. A repeat of the 14 `haiku` assignments gave the same picture.

**Cache.** For `haiku` calls after a session's first, the median new input was 1,652 tokens and the median cache read 3,520 tokens. 79% of their input came from the cache. With adapter 1 in the bn-2amv run, the median new input was 8,656 tokens, the median cache read 674 tokens, and 5% of the input came from the cache. The largest session file was 104 KB (140 KB in the repeat). The `haiku` runs cost USD 0.09 at list price, against USD 0.33 in the bn-2amv run.

Model turns per session, with `x` for a session that exhausted its input budget and `t` for one that timed out. Each cell shows adapter 2, then the bn-2amv run with adapter 1. Family and lookup runs show investigator/successor.

| Task | `haiku` notes | `haiku` CLI | `gpt-6-luna` notes | `gpt-6-luna` CLI |
|---|---|---|---|---|
| family | 7/3 · 10/4 | 14/4 · 11x/8x | 3/3 · 3/3 | 1/3 · 4/3 |
| lookup | 5/4 · 6/4 | 5/3 · 8/6 | 1/3 · 3/3 | 3/3 · 3/3 |
| task 5 | 4 · 5 | 6 · 7x | 1 · 3 | 8x · 6x |
| task 6 | 6 · 6 | 4t · 13x | 4 · 3 | 11x · 8 |
| task 7, stage 1 | 4 · 5 | 7 · 7 | 3 · 3 | 5 · 5 |
| task 8 | 4 · 8x | 6 · 7x | 3 · 4 | 4 · 2 |
| task 9 | — | 10 · 10x | — | 3 · 6 |
| task 10 | — | 10 · 10x | — | 8 · 6 |

**`haiku` no longer runs out of input.** No `haiku` session exhausted its budget, against 7 of 14 runs in the bn-2amv run. The Codex path is unchanged, so the `gpt-6-luna` differences are run-to-run variation: 2 runs exhausted the budget this time, against 1 before.

**Diagnosis: the response stream goes idle.** In this run, 11 of 120 `haiku` host calls stalled for 60 s, and 8 of 112 did in a repeat. Each stall cost the session 60 s of its 210 s, and three sessions across the two runs timed out. Every stall was on a resumed call. With `ADAPTER_DEBUG_DIR` set, a further repeat captured 7 stalls, and all seven logs show the same thing:
- The request was accepted, and the first byte of the response arrived within 1 s.
- Streaming then stopped partway through the reply.
- Where the call lived long enough, Claude Code logged `[Stall] stream_idle_partial lastChunkAgeMs=15000 bytesTotal=5685–8794`. Its own idle deadline is 180 s.

The stall is therefore in the hosted response stream, not in the session file or the request. The session-file shape is not the cause, so there is nothing to fix there. The model's thinking is not shown (`display: omitted`), and long silent thinking may account for some of the idle time. Successful calls thought for up to 1,570 tokens.

**Mitigation: a 20 s cap with up to 2 retries.** The final adapter 2 stops a Claude call at 20 s and retries it up to 2 times. In the debug repeat, 7 calls stalled, and each one succeeded on its first retry. In a repeat without debug output, 3 calls stalled and each one succeeded on its first retry. No session timed out in either repeat, against 1 and 2 timed out sessions before the change. In each repeat, one session ended as `budget_exhausted`: task 6 in the CLI arm, after 21 to 23 turns, on its output budget (14,900 and 16,500 of 14,000 tokens), not its input budget.
