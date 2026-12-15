# Can a compact handoff retain a multi-range correction and can a suggested write preserve the starting actor?

**Final.** Case `case-1y9`, closed 2026-12-15. Answer `concl-1e5`, validated by a self-review in the same session (`rev-2ys`). Full case: `case/index.html`.

## Summary

The revised compact brief kept the corrected claim and its limits in all six saved cases at both path lengths (`obs-1cg`). Following the suggested batch command preserved the starting actor in all 16 checks, up from 10 (`obs-19w`). One correction triggered the fallback and one fresh reader checked it.

**What to do** Use the default compact brief for handoff. When it marks a revision note as omitted, follow the complete read to get the exact explanation. Copy the suggested batch command if the next write should use the identity from `start`.

## Findings

### 1. Dropping the note can save the current claim

`results.txt` lines 1–2 (`obs-1cg`):
```text
At both path lengths the original brief showed the corrected claim, revision link and all current limits in five of six cases. The candidate showed them in all six.
The other five briefs were byte-identical. Run E kept all four citations and marked the omitted note. Both pinned reads recovered that note and the earlier limitation.
```

In run E of [the first-use trial](bn-2fmj.md), the audit corrected the rate from 42 to 37 boardings per hour. The original handoff showed the four quotes but no evidence rows. The shorter copy of that workspace showed only the earlier row. The size of the follow-up command mattered because it included the workspace path.

The default compact brief still reserves 1,024 bytes after its required content, within the overall budget. If a correction would otherwise disappear, it tries the row without the revision notes. It labels missing notes and keeps the observation IDs, status and both current limits. In this case the earlier observation and its qualification about private boats require another read. Both printed commands returned that qualification and the original note at the same snapshot.

### 2. A reader could identify the answer and the open issue

`results.txt` lines 3–4 (`obs-3b1`):
```text
One fresh reader of the revised E brief identified 37 boardings per hour, the 15 excluded test swipes, the one-morning scope, the supporting observation and the open gap.
For each build, 108 explicit compact reads fit their requested JSON budgets and 12 below-minimum reads returned BUDGET_TOO_SMALL.
```

A fresh GPT-6 Luna context saw only the revised text for E at the original path length. It named the corrected observation, distinguished the 111 passenger boardings from 126 raw scans and noted the absence of a recorded assessment or conclusion. It also acknowledged that one record was missing from the brief.

### 3. Suggested writes can preserve identity without changing defaults

`results.txt` lines 5–6 (`obs-19w`):
```text
Six of 16 baseline suggestions switched actors. All 16 candidate suggestions preserved the starting actor. Only the six mismatches received the hint.
Unflagged writes kept their original defaults. Repeated batch submissions kept their transaction IDs. Four paired JSON start replays matched byte for byte.
```

When an explicit actor differs from the next ordinary write's default, the text receipt repeats `--actor` in the suggested command and explains why. Matching actors and implicit starts need no hint. Replaying a matching start produced identical text in both normal and concise mode.

## What else we considered

The idea that preserving identity required changing the default for subsequent writes (`hyp-1os`) was ruled out for these configurations. Unflagged writes continued to resolve to the same identities (`obs-19w`).

The results support retaining the correction while explicitly marking the missing note (`hyp-329`, `obs-1cg`). The fallback only helps when the rest of the row fits.

## Limits

These checks reused six stores from one synthetic task. The two paths exercise the same data. The reader saw one revised brief without a comparison group. We tested commands executed as suggested. We did not measure how often agents follow the suggestion in practice.

## What would change this

Revisit the choice if the compact view loses a material limit, if an omitted note cannot be recovered at its original snapshot or if the suggestion changes default attribution.

## Method

Compare `657c5f1f` against the two fixes using [per-case handoff results](bn-ixw0-brief.csv) and [per-configuration actor results](bn-ixw0-start.csv). The case fixtures match [the South Quay task](bn-2fmj-task.md).

For each case, use the original 75-byte workspace path length and a 63-byte copy. Compare the default text brief with the stored revision, limitations and source citations. Score the current claim only when the statement, forward link to the earlier observation and all current limits appear. Count the earlier authored limit separately from its source quote. Text size is descriptive. The CLI enforces the explicit cap on serialized JSON, including its final newline.

Read compact JSON at one byte below the reported minimum, then at that minimum plus 0, 1, 256, 512, 1,024, 1,400 and 2,000 bytes, then at 8,192 and 16,384 bytes. Check section counts, returned size and below-minimum refusal. Follow the complete read where present and compare the snapshot and the original note.

Exercise fresh and existing workspaces with matching, different and implicit actors, with and without `AGENT`. Use both text modes. Parse the suggested command, submit a cited observation and inspect the JSON attribution. Repeat it to verify the transaction ID. Issue a separate unflagged write to verify the default. Compare repeated start receipts on the same workspace for matching and differing identities in both modes.
