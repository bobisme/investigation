# Why the token-cost package seemed to save only 3.4%

**Final.** Case `case-2tz`, closed 2026-12-03. Answer `concl-3a4`, validated by a review in a separate session (`rev-146`). Full case: `case/index.html`.

## Summary

We cannot tell how much the package saved. The test was too small to measure it.

The package was expected to cut the tokens agents read by 6 to 13%. The test ran each of six tasks once before the package and once after. Between those two runs, the same task often changed by 29 to 92%, and nothing we control explains it. A 3.4% drop in the total is well inside that noise.

Two things the test does show:

1. **Agents still read whole records when a short one would do.** This limits what the package can save, whatever its true size.
2. **Agents made more model calls after the change.** This may cancel part of the saving, or it may be noise too.

**What to do:** repeat the test with several runs per task before judging the package. We also fixed one place where the tool itself told agents to read whole records (bn-30cw).

## Findings

### 1. The test cannot measure an effect of 6 to 13%

Each of the six tasks ran once in each trial. Their input changed by between −38% and +92%:

`evidence/run-spread.txt` lines 4–9 (`obs-ies`):
```text
| spent-038d6b1f-architecture-02 | 0.82 -> 1.12 | +36% |
| spent-038d6b1f-architecture-14 | 1.28 -> 0.82 | -36% |
| spent-038d6b1f-debugging-04 | 0.46 -> 0.88 | +92% |
| spent-038d6b1f-debugging-07 | 0.94 -> 0.59 | -38% |
| spent-038d6b1f-measurement-13 | 0.67 -> 0.98 | +47% |
| spent-038d6b1f-measurement-19 | 1.40 -> 1.00 | -29% |
```

With this much spread, the 95% interval for the mean change per task is −39% to +70% (`obs-3f4`). That interval holds a 13% saving, no saving, and a large increase. The 3.4% total is not evidence for or against the package.

### 2. Agents mostly read whole records by choice

The package made the short view of a record shorter, but that only helps when agents use the short view. In the trial after the change, agents read whole records 87 times and short ones 20 times (`obs-1bw`). For most of the whole-record reads, nothing in the tool's output had pointed them there:

`evidence/depth-provenance.txt` lines 16–19 (`obs-17k`):
```text
show --depth full calls by where the argv came from:
    63  agent's own choice (no earlier line held it)
    18  brief 'Cut:' line
     3  show summary 'Whole record' line
```

The 18 reads that followed a "Cut:" line were the tool's own doing. That line now points at the short view when the short view holds the whole text (bn-30cw).

### 3. Agents made more model calls, which may cancel part of any saving

Each model call read 8.6% fewer tokens, but there were 5.7% more calls (`obs-1uh`). Most of the extra calls were investigators recording more (`obs-c9q`, `obs-1v2`). These counts are as noisy as the totals in finding 1, so we cannot say whether the package caused them. This explanation stays open (`hyp-3f4`).

## What else we considered

- **The test ran the old binary, so the cuts never reached it (`hyp-7p6`).** Ruled out. The two trials recorded different binaries (`obs-3m2`), and the later trial printed a line that only the new binary prints, 22 times (`obs-3c2`).

## Limits

- The package changed the binary, the agent instructions and the reviewer prompt at the same time. Nothing here separates their effects.
- The interval in finding 1 treats the six tasks as alike. They differ in kind and size.
- "Fewer tokens per call" and "more calls" are linked, because each call sends the conversation so far again.

## What would change this

- A repeat with several runs per task, if the per-task changes agree within about 10%: then the trial pair can measure the package.
- A trial in which most reads use the short view: then the package's saving would reach most reads.

---
Terms: *task* is one eval family (a fixed investigation the agent must finish). *Input* is the tokens the model reads. *Whole record* is `show --depth full`; *short view* is the default `show`.
