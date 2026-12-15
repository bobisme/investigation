# Would a shorter update command justify its cost?

**Final.** Case `case-29d`, closed 2026-12-15. Answer `concl-1aq`, validated by a self-review in the same session (`rev-3v0`). Full case: `case/index.html`.

## Summary

Keep `batch`. Test a shorter startup message, shorter successful receipts and a handoff that keeps corrections beside the original evidence. In eight scripted cases, a shorter command saved only 63 of the 1,190 tokens saved per replay (`obs-2ya`). We supplied the correct inputs in advance, so the result leaves open whether a new command would prevent agent mistakes.

## Findings

### 1. Shorter responses delivered most of the savings

The dry prototype translated a short instruction into the same two batches. It kept the original JSON response available to the adapter and showed the caller the new IDs, snapshot, actor and recovery key. It refused to shorten a result with warnings. In the measured workflow the adapter could resolve the explicitly named file without asking the caller to copy an ID.

`replay.txt` line 2 (`obs-2ya`):
```text
Paired median savings: 1190 tokens (34.5%). Startup 681, receipts 449.0, command syntax 63.
```

This supports the response explanation (`hyp-29n`). At the prototype's output lengths, restoring the original write commands would raise the median total from 2,262.5 to 2,325.5 tokens. This is an arithmetic substitution of the two write inputs. Component medians need not add up.

| Median per replay | Markdown | Current batch | Dry prototype |
|---|---:|---:|---:|
| Visible tokens, commands and responses | 656.5 | 3,458.5 | 2,262.5 |
| Startup response excluding numbered evidence | 0 | 759.5 | 79 |
| First write receipt | 0 | 254 | 40 |
| Correction receipt | 0 | 282 | 47 |
| Tool calls including reads | 5 | 6 | 6 |
| Local tool time, ms | 7.53 | 255.84 | 260.38 |

The comparison uses the same source lines, fixed statements, selectors and limits in all three paths (`obs-2du`, `obs-c5x`). Every prototype startup stayed below 250 overhead tokens and every successful write receipt below 100. Current batch needed one source ID copied from startup and one explicit additional import line. The dry path used the initial attachment by default and translated an explicit file selector into an import. Neither path needed a separate import call. Markdown needed no import. All paths made zero schema reads, failed writes or retries.

### 2. The first handoff often omitted the correction

The default brief retained both citations and the reason for revision. In seven of eight cases it omitted the newer observation's statement and its limitation. Only the orchard sensor case fit both. Each case repeated the same way in all six orders.

`replay.txt` lines 3–4 (`obs-sc0`):
```text
First handoff showing both the corrected statement and its limit: batch, dry, notes = 6/48, 6/48, 48/48.
Median visible tokens with only the successful handoff read: batch 2674.0, dry 1480.5, notes 656.5.
```

In both CLI paths, 42 of 48 runs required another read. The capped response included omission and recovery instructions. The longer read used a compact brief with an explicit 65,536-byte budget. The default compact brief allows just 1,024 additional bytes after mandatory material and keeps whole items in order. See [the compact read policy](../../../crates/investigation-cli/src/brief.rs). Counting just the successful read is a replay estimate using the observed output. It assumes the caller already knows to request enough room. A better default would keep a corrected observation and its limitation beside the claim it revises, and avoid repeating the evidence on recovery.

All 144 final handoffs contained the two statements, both limits, the revision reason and the two selectors. Separate checks verified the original quotes and revision links in all 96 CLI cases. Markdown preserved file and line pointers without retaining verified copies. These checks measure transfer of supplied information.

### 3. The shorter path still exceeded the proposed budgets

`replay.txt` lines 5–6 (`obs-c5x`):
```text
Paired median ratios against notes: batch 5.22x tokens and 33.87x tool time, dry 3.42x tokens and 34.27x tool time.
Median startup overhead and two receipt lengths in tokens: batch 759.5/254.0/282.0, dry 79.0/40.0/47.0.
```

The 1.25× token and 1.10× time targets versus notes remain exploratory. The two writes alone took about 69 and 113 ms on the current CLI. The dry prototype still ran those writes. Markdown appended text without the CLI's retention, verification and transaction work. The timing ratios compare short local processes and omit model latency.

## What else we considered

The idea that most of the saving requires a shorter write command (`hyp-fvr`) is ruled out for this replay by the small input difference (`obs-2ya`). Shorter syntax could still help a new agent avoid an invalid write or an unnecessary lookup.

## Limits

The eight independent cases are the first two eligible originals per domain in the spent development manifest. We excluded the reserve before loading files. Each case started with one observation. A second file changed its interpretation. The six orders balance timing and supply no additional independent cases. No hosted model, fresh reader, private key or held-out example was involved. The self-review checked the arithmetic and the transfer tests. No inference cost, agent mistakes or independent decisions were measured. Discovery, real error recovery and long cases remain untested.

## What would change this

Revisit a new command if unfamiliar agents make fewer mistakes using it than with the same short responses on existing commands, while preserving accuracy, limitations and citation quality. First test whether one read can preserve corrections at the existing compact budget (bn-1vwf). Measure shorter startup guidance and receipts separately (bn-swg2).

## Reproduction

Run from the repository root with the CLI source at `6d06302df1130241181eecd11f051d6421e30568` and the [replay script](../../../scripts/measure-update.py) from this experiment. The [144 timed rows](bn-cs4f.csv) cover all six orders of three paths following one warmup per path and case. The status line's full-case path refers to a case export.

```sh
cargo build --locked --release -p investigation-cli
uv run scripts/measure-update.py > target/update.json
uv run scripts/measure-update.py --table target/update.json > target/update.csv
```

Python 3.13.13, tiktoken 0.12.0, `o200k_base`. Release binary SHA-256 `c90a72f1626f14b52e276bb2b9d0f09f89932cfa32c753b223ba62c80dfedf7d`. Token counts sum the visible commands, input and output once per call, including recovery. They exclude agent thought, tool envelopes, JSON consumed inside the prototype and untimed verification. Startup overhead excludes only numbered source text. Both CLI paths share the same start command and handoff reads. The dry update assumes the workspace is known. Markdown uses numbered file reads, two appends and one file read. The update adapter reads the initial attachment for display and checks its digest against the start receipt. Ratios and savings are medians of matched runs. Timing starts at each scripted operation and ends when its output is available. Temporary directory setup, fixture delivery and tokenization are outside the clock. Host contention and random IDs can change timings and token counts. The dry adapter runs in the harness process and adds no new production command.
