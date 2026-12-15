# Can an agent recover a correction in one read and spend less on receipts?

**Final.** Case `case-1rs`, closed 2026-12-15. Answer `concl-1w1`, validated by a self-review in the same session (`rev-2jm`). Full case: `case/index.html`.

## Summary

The new default brief showed the corrected statement and its limit alongside the original on all eight scripted cases. The old default did so on one. Keeping both in view eliminated 42 extra reads across 48 paired runs (`obs-2lr`). Adding `--concise` to routine writes brought median paired token savings to 49.7% against the old default (`obs-cdy`). Scripted inputs do not measure agent accuracy.

**What to do** Keep the compact handoff improvement. Offer `start --concise` and `batch --concise -` to agents that already know the workflow. Keep the full receipts as the default until unfamiliar agents have tried recovery.

## Findings

### 1. The handoff often had the quote but missed the correction

The old brief kept both source references and the reason for the change in every run. In seven cases it left out the new statement and its limitation on every repeat. An agent needed a second, larger read to see what the writer concluded from the quoted evidence.

`results.txt` lines 1–2 (`obs-2lr`):
```text
Complete on the first read out of 48 runs per path (baseline, new default, concise): 6, 48, 48.
Mean calls per replay: 5.88, 5, 5. Maximum calls: 6, 5, 5.
```

When the entire answer fits, the compact brief uses the space it previously reserved for an unnecessary recovery command. When evidence still overflows, it gives priority to usable corrections and offers a command for one missing observation when space permits. The command reads the same snapshot, even after the case changes. A long limitation can still force an omission. Read the omission notice before relying on a capped brief.

### 2. Most remaining savings came from shorter write responses

`results.txt` lines 3–4 (`obs-cdy`):
```text
Mean visible tokens per replay: 3349.2, 2656.2, 1729.6. Maximum tokens: 3548, 2721, 1785.
Median paired token change from baseline: -22.9%, -49.7% for new default and concise respectively.
```

Against the new default alone, concise text saved another 34.9% in the median paired run. The only change to the write commands was adding the flag. Every observed startup stayed below the proposed 250-token overhead and each successful batch receipt stayed below 100 tokens (`obs-3nx`).

`results.txt` lines 5–6 (`obs-3nx`):
```text
Concise mean / maximum tokens for startup overhead, first receipt and correction receipt: 188.8 / 196, 78.4 / 82, 87.6 / 93.
Mean tokens across all handoff calls: 1412.5, 719.8, 722.9. Maximum: 1573, 758, 759.
```

| Mean tokens per replay | Baseline | New default | Concise |
|---|---:|---:|---:|
| Startup excluding numbered evidence | 758.8 | 758.7 | 188.8 |
| First receipt | 255.5 | 253.7 | 78.4 |
| Correction receipt | 279.3 | 281.0 | 87.6 |
| Handoff including any second read | 1,412.5 | 719.8 | 722.9 |

The concise receipt retains the actor, record IDs and the snapshot for a handoff. A generated command ID lets the caller recover a lost reply. Separate checks exercised that lookup, duplicate replay, warnings and a partially rejected batch. Warnings and partial writes keep detailed output. The flag leaves JSON intact.

## What else we considered

We ruled out the idea that shorter receipts are required to recover a complete correction on the first read (`hyp-2vz`). The new default used full receipts and finished in five calls on every run (`obs-2lr`).

The result confirms the explanation that the brief change alone suffices on these inputs (`hyp-1uc`).

## Limits

Six permutations reuse the same eight cases. Each has one original finding and a correction with small, inline evidence. The script supplies the wording, source lines, limitations and revision reason. It cannot show whether an unfamiliar agent chooses the correct lines, recognizes a qualification or knows when to ask for more context. Larger cases can still need extra reads. No hosted agents or reserve cases were used.

## What would change this

A missing correction, misleading recovery hint, or extra lookups by unfamiliar agents would change the recommendation. Give new agents a correction and a lost reply before considering any change to the receipt default.

## Reproduction

Use the [run-level data](bn-2upk.csv) and [replay script](../../../scripts/measure-update.py). Build the CLI at `35e60fc9` with the first command below and save the executable as `target/baseline` in the experiment checkout. The product revision was `c3c99e8762be`. Run the following from the checkout containing this report.

```sh
cargo build --locked --release -p investigation-cli
uv run scripts/measure-update.py --compare target/baseline > target/comparison.json
uv run scripts/measure-update.py --table target/comparison.json > target/comparison.csv
```

Each path had one warm-up per case, then all six possible orders. Each timed run started a case, wrote the first observation, read the update, wrote the correction and requested a brief. A missing field triggered a compact read with a 65,536-byte budget. A separate untimed read checked the exact quotes, selectors, statements, limitations and revision in the store. The final rendered handoff also had to contain both quotes and both directions of the revision link.

Visible tokens include commands, input and both output streams. Counts use Python 3.13.13 and tiktoken 0.12.0 with `o200k_base`. Temporary paths and generated IDs can shift counts slightly. Timings in the CSV depend on local load. Compare paths within each case and repeat, then take the median of the percentage changes. The CSV calls the new default `batch`.
