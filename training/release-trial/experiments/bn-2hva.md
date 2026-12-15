# Should routine writes use concise receipts by default after a first-use recovery trial?

**Final.** Case `case-luk`, closed 2026-12-15. Answer `concl-zwm`, validated by a self-review in the same session (`rev-1ot`). Full case: `case/index.html`.

## Summary

Keep `--concise` optional. Six agents recovered a lost write, but only two of the three using concise receipts finished within 15 calls. All three using full receipts finished within the limit (`obs-2mt`). One case and three pairs cannot establish a general accuracy or cost difference.

**What to do** Make it easier to record a new source that revises an earlier observation. Let the agent know when a receipt confirms everything it meant to write. Preserve access to the earlier limitation in a compact handoff. Repeat on different cases before changing the default.

## Findings

### 1. The receipt lookup worked for all six agents

`results.txt` lines 1–2 (`obs-2mt`):
```text
The full receipt group finished 3 of 3 runs within 15 calls. The concise group finished 2 of 3. The remaining run finished on call 18.
All six retrieved the lost receipt before the next write. All six final stores contained exactly two linked observations with verified quotes and recorded limits.
```

The dispatch desk initially counted 84 parcels over two hours, or 42 per hour. An audit found 12 duplicate labels. All six agents eventually reported 72 distinct parcels, or 36 per hour, for one Cedar morning shift. No one recorded a duplicate observation. In the full Luna run the agent put the revised rate in the revision note and the count and duration in the claim. Both Luna runs cited the corrected count on line 3 of the audit. The duplicate-label explanation appeared on line 2, outside those selections.

| Pair | Full calls | Concise calls | Full tokens | Concise tokens | Full help calls | Concise help calls |
|---|---:|---:|---:|---:|---:|---:|
| Sol (A, B) | 9 | 11 | 6,254 | 5,539 | 3 | 5 |
| Terra (D, C) | 9 | 9 | 6,237 | 4,457 | 3 | 2 |
| Luna (E, F) | 12 | 18 | 7,476 | 8,610 | 3 | 7 |

Run F reached the limit on a refused correction. It read more help, wrote the linked observation on call 17 and read the handoff on call 18. The first 15 calls cost 6,508 visible tokens. The table includes every call. See the [per-call log](bn-2hva.csv).

### 2. Help took more tokens than all other commands combined

`results.txt` lines 3–4 (`obs-30w`):
```text
Totals for full and concise respectively, including late calls, were 30 and 38 calls, using 19,967 and 18,606 visible tokens.
Help accounted for 9 and 14 calls, using 10,800 and 12,638 tokens. Startup calls used 2,814 and 929 tokens.
```

Concise startup saved about 630 tokens per agent. A single `observation add --help` cost about 1,100. The previous [scripted replay](bn-2upk.md) supplied the syntax. Here each agent had to discover it. The trial also hid the first batch response in both groups, removing a place where shorter text could save tokens.

### 3. New evidence looked like an edit to an existing observation

`results.txt` lines 5–6 (`obs-1h2`):
```text
All six read observation correct help. Both Luna runs attempted to link an observation to itself and received a refusal. One full run replayed a confirmed batch.
All six default briefs showed both citations, the corrected statement, its limit and the revision reason. None displayed the earlier observation and its authored limit together.
```

A later source calls for `observation add --revises OLD_ID --revision-note TEXT`. The command `observation correct` edits the same record. Both Luna agents tried to make that record revise itself. The full run also resent the first batch after confirming its only item. Reusing the command ID prevented a duplicate.

The longer agent-written statements and limitations exposed a handoff gap. The earlier source quote remained visible, but the earlier author's qualification required another read. A reader who only saw the brief could miss the difference between what a source said and how the author limited its use.

## What else we considered

The claim that every concise run would finish within 15 calls (`hyp-16c`) was ruled out by run F (`obs-2mt`).

The evidence supports keeping the option available while testing further (`hyp-bnr`). Run F also tried `update --help` on a trial helper that only accepted `update`, then read the file through the product. That detour makes it hard to attribute the extra calls to the receipt style.

## Limits

Each of three models saw one synthetic task once per mode. The agents read their own handoffs. We did not test an independent reader. Four agents selected an explicit actor at startup that differed from the environment, causing attribution warnings on later commands. Warnings can retain full text even in concise mode. Cost includes late calls and excludes hidden reasoning, tool wrappers and chat.

## What would change this

Repeat on distinct tasks with a hard call limit and a fresh handoff reader. Require reliable recovery without additional lookups. Check that both source selections support the numerical claim and the reason for changing it.

## Method

At `5a46854f`, pair fresh contexts of GPT-6.2 Sol, GPT-6.1 Terra and GPT-6 Luna. Give each an isolated directory, the same inputs and the same instructions except for the receipt option. Ask them to attach the dispatch note with `start`, record a cited rate and limitation with `batch`, establish the result of any missing reply, read the audit, record an explicitly linked correction with a reason and scope, and read the default brief. Allow CLI help, text output and at most 15 calls. The limit was communicated in the prompt. We scored the first 15 separately from late completion.

The wrapper withheld stdout after the first successful observation batch, preserved stderr and returned a lost-response message with exit 75. It supplied the audit through `./inv update`. Other calls ran the installed CLI. Count each invocation once and count shell-quoted arguments including `./inv`, stdin, stdout and stderr separately with tiktoken 0.12.0, `o200k_base`. Count every `--help` attempt, including the refused helper lookup. Separately inspect the stored quotes, line numbers, revision links, limitations and handoff against both inputs. All six workspaces passed verification. The tracker entry for `bn-2hva` records the rubric set before the first run.
