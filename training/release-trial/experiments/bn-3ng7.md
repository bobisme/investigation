# Can Haiku still be writing useful evidence at 20 seconds?

**Final.** Case `case-w6g`, closed 2026-12-17. Answer `concl-62u`, validated by a self-review in the same session (`rev-3g0`). Local archive: `bn-3ng7-timeout`.

## Summary

**Yes.** On 16 synthetic repairs, 9 replies included every requested source line and observation ID and fit the command limit by 20 seconds. By 30 seconds, 12 did. Waiting longer added none that fit (`obs-1zy`). All three extra replies were larger than any valid reply observed through the last pause in the [paired repair trial](bn-2888.md) (`obs-1yd`, `obs-3gl`).

**Recommendation:** Test 30 seconds against 20 on ordinary repairs before changing the default. Keep the same timer on both sides of any [citation guidance](bn-1brl.md) comparison.

## Findings

### 1. Two replies were visibly growing at the cutoff and still fit

The timer covers the whole Claude process. In B24, the client received text 5 milliseconds before the cutoff and another 1,946 bytes after it. The reply finished at 22.69 seconds with 24 exact source lines and 24 IDs in a single 10,141-character command (`obs-2z2`, `obs-1qr`). D24 did the same job in 26.95 seconds. These two streams confirm `hyp-207`: the timer can interrupt active writing (`assess-1l6`).

The recorded B24 row gives the label, output mode, seconds, format, output tokens, command characters, exact lines, IDs and whether it fit:

`summary.txt` line 30 (`obs-1qr`):
```text
B24 stream 22.6858 ok 6082 10141 24 24 True
```

The third gain, C24, used ordinary JSON. It finished in 25.74 seconds. We know when the process returned, but cannot see when it produced text. From 20 to 30 seconds, commands that fit went from 5 to 6 of 8 with ordinary JSON and from 4 to 6 of 8 with streaming. The two groups had different inputs (`obs-2e2`).

### 2. A valid reply can still be too large to run

The harness rejects shell commands over 12,000 characters before execution (`obs-37v`). The original test counted a single command with every exact line and ID. The extra size check below shows why counting those commands alone would overstate the benefit.

| Process cutoff | Valid replies with all lines and IDs, of 16 | Also within 12,000 characters | Extra waiting across 16 attempts vs 20 s |
|---:|---:|---:|---:|
| 20 s | 9 | 9 | 0.00 s |
| 25 s | 10 | 10 | 32.69 s |
| 30 s | 14 | 12 | 47.82 s |
| 35 s | 16 | 12 | 53.38 s |
| 40 s | 16 | 12 | 53.38 s |

All eight 4- and 12-site repairs fit by 20 seconds. The 24-site repairs went from one of four to four of four by 30 seconds. All four 36-site replies arrived late and exceeded the limit, with commands of 14,366–15,807 characters (`obs-2jd`, `obs-1qr`). Thirty seconds was the shortest **tested** cutoff that kept every command that fit (`assess-1cx`).

### 3. Silence remains a possible cost of a longer timer

`hyp-wms` remains open. Seven [earlier debug traces](../hosted-adapter.md) went quiet after the response began (`obs-2vc`, `assess-1gq`). Here, all four streams that crossed 20 seconds delivered text within 11 milliseconds before the cutoff and more afterward. None of the eight streams had a 15-second gap. Waiting at least 20 seconds, stopping after 15 seconds without visible text and capping at 40 would have saved no time compared with 40 seconds (`obs-2z2`, `obs-2e2`, `assess-21z`).

The old trial recorded 25 stops on 20 turns that later returned, plus six stops across two terminal failures. A retry generates a new reply. Neither failure has progress timestamps, so we cannot tell whether those calls went quiet or kept writing (`obs-1am`, `obs-137`, `assess-27e`). The table measures extra waiting for the same generation, before any retries.

## Method and limits

I used the pinned adapter 4e Haiku host at low effort and supplied five scripted tool exchanges. Each fresh sixth turn asked for a complete replacement report in one shell command. Four inputs per load, balanced across output modes, ran serially in seeded order. Each got one attempt with a 40-second observation window. I applied the shorter cutoffs to those same timings (`obs-3lb`). The installed adapter still allows two retries at 20 seconds. Each probe stayed within the successor ceilings of 300 seconds, 40 calls, 95,000 new input and 24,000 output tokens (`obs-ci3`).

All 16 returned on the first attempt. No format misses, crashes or stops. Total: 319.06 process seconds, 63,242 new input, 11,400 cached input and 87,448 output tokens. The host reported $0.0565 at list price (`obs-3gl`).

The three gains all exceeded the previous observed output and command maxima: 6,082–7,736 output tokens and 10,141–11,088 characters versus 4,670 tokens and 7,333 characters among 258 valid historical returns. Those maxima exclude killed attempts (`obs-1qr`, `obs-1yd`, `assess-3rr`). This stress test cannot estimate how often ordinary repairs would benefit.

No command was run or graded. Presence of the lines and IDs does not establish correct pairing, interpretation or report acceptance. Only timing and counts were retained from replies. The command text cannot be regraded. A second calculation from the same metadata reproduced every cutoff row (`obs-3ap`).

## What would change this

Compare 20 and 30 seconds on fresh, matched development sessions using one CLI build, ordinary JSON, the same retry rules and the same session ceilings. Count terminal stops, recoveries, budget exhaustion, wall time and tokens alongside current submissions that preserve the evidence. Keep 20 seconds if ordinary repairs gain no such submissions or extra waiting displaces useful work.

Then hold the chosen timer fixed across builds. Blind readers to the build and score the decisive comparison, denominator, caveat and unsupported additions against the input before revealing acceptance or effort. Preserve automatic scores separately.

## Reproduction

The local archive under `~/.cache/investigation-iterate/trials/bn-3ng7-timeout/target/calibration/` holds the design, input generator, attempt metadata, calculations and case. From the `98dae1ad` checkout with the frozen `bn-2888` archive available, run `summarize.py` and `audit.py` from that directory by absolute path with `/usr/bin/python3 -IB`. Neither makes hosted calls.

- Plan SHA-256: `5ac22a3c7a4baa9b9bb1e4eb919c1f0bab118a37bef0852015213128909816cf`
- Attempts SHA-256: `fa03da6c89b2cbb7feb972d7fa184e0b9c2cf1bd4653dcd7fdb2e1ed009c7312`
