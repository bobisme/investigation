# Did shorter help reduce discovery cost without losing correction and recovery?

**Final.** Case `case-1mx`, closed 2026-12-15. Answer `concl-1mv`, validated by a self-review in the same session (`rev-pl0`). Full case: `case/index.html`.

## Summary

Use the shorter help. Replaying 23 requests cut output from 23,738 to 17,490 tokens (`obs-3rq`). On a fresh correction task, three agents used 10,558 visible CLI tokens in total, down from 16,932 for three baseline agents (`obs-1sy`). All six recovered the lost reply and saved the correction (`obs-s61`). One task and three pairs cannot establish a general accuracy or cost difference.

**What to do** Keep the worked correction in root help. Leave the default receipts unchanged. Check whether the same approach works when agents have to finish and report a case.

## Findings

### 1. Agents could use the first page to finish the task

`results.txt` lines 3–4 (`obs-1sy`):
```text
The three baseline agents made 25 calls, including 7 help calls. The three new-help agents made 18 calls, including 3 help calls.
Visible CLI traffic fell from 16,932 to 10,558 tokens (37.6%). Help accounted for 7,920 and 2,997 tokens respectively.
```

Each agent had to read root help. All three baseline agents then looked up `observation correct`. One also read the command group. The new example shows how to retain a later source and use `observation add --revises` with a reason and a line range. All three agents given that example went from recovery to the second batch without another lookup.

| Pair | Calls before | Calls after | Visible tokens before | Visible tokens after |
| --- | ---: | ---: | ---: | ---: |
| Sol | 7 | 6 | 5,227 | 3,624 |
| Terra | 7 | 6 | 5,053 | 3,608 |
| Luna | 11 | 6 | 6,652 | 3,326 |

Help accounts for 4,923 of the 6,374 tokens saved. The rest includes fewer retries and differences in the commands and prose the agents wrote. See the [per-call counts](bn-2fmj.csv).

### 2. The same requests also cost less

`results.txt` lines 1–2 (`obs-3rq`):
```text
Replaying 23 help requests reduced output from 23,738 to 17,490 tokens (26.3%). Every exit status and listed option name matched.
Root help fell from 1,581 to 995 tokens. The same six valid help paths and one invalid command were replayed.
```

The [replay counts](bn-2fmj-replay.csv) cover the help requests from [the earlier receipt trial](bn-2hva.md). The largest saving came from moving the task reference out of the first page. It remains available through `investigation docs tldr` and `investigation docs help`. The invalid request was `update --help`. Both builds refused it.

### 3. All six cases kept the correction and its basis

`results.txt` lines 5–6 (`obs-s61`):
```text
All six recovered the missing reply before writing again. Each saved two linked observations with verified citations for both rates and the correction reason.
All six reported 42 then 37 boardings per hour. One baseline agent needed three repairs. No new-help agent needed a repair.
```

The South Quay manifest recorded 126 boardings in three hours. Removing 15 scanner test swipes left 111 boardings over those hours. The result covers one ferry terminal on one morning. The original count excluded private boats. Every agent used the command ID to check the receipt before continuing. Every case had two observations and two distinct sources. Each revision named its predecessor, explained the test swipes and selected both the reason and the corrected count.

The baseline Luna run first tried to edit the original and link it to itself. Its eventual revision cited three individual audit lines. The default brief showed all the quotes but omitted both observation rows, including the corrected rate and revision link (bn-2lir). The other five briefs showed the revised claim and link.

## What else we considered

The idea that a single agent avoiding repairs explained all savings (`hyp-2iw`) was ruled out for this workload. Repeating the exact requests still cut output (`obs-3rq`), and both other pairs also used fewer calls.

The results support the narrower explanation that shorter help and fewer lookups both mattered here (`hyp-2oz`, `obs-1sy`). We changed the examples and length together. We cannot isolate their separate effects on agent choices.

## Limits

This was one synthetic correction with one fresh agent per model and build. Every baseline run preceded the new-help runs. Each group had to open help. No independent reader resumed the cases, and the task stopped before closure and reporting. We measured visible CLI traffic only. We excluded reasoning, chat, tool wrappers, elapsed time and repeated context.

The wrapper set `AGENT` without disclosing its value. All three baseline agents and two new-help agents supplied an explicit actor on start. Later writes could use a different actor by default (bn-3iws). These runs do not measure attribution in a normal shell.

## What would change this

Reconsider if other tasks lose accuracy or require enough extra lookups to erase the savings. Test a case that needs closure and reporting, and have a new reader recover the original limit and the revised rate from its brief.

## Method

Use `4dce79a5` as the baseline. Replay the prior 23 requests with the same arguments on both builds, comparing exit codes, listed long options and output. The replay CSV groups invocations by command after removing workspace and case selectors. Each row gives total output across that many invocations. These totals exclude the requests themselves.

For the separate first-use trial, freeze the rubric in bn-2fmj before launch. Pair fresh GPT-6.2 Sol (A/B), GPT-6.1 Terra (D/C) and GPT-6 Luna (E/F) contexts, baseline first in each pair. Give each an isolated directory, a 15-invocation cap and the same instructions. Require `../inv --help`, default text receipts, a case with the attached manifest, a cited observation via stdin batch, recovery of any missing reply before continuing, an explicitly linked and cited audit revision with its reason and limitations, and a default brief. Ask for both rates, reason, scope, recovery and friction. The new-help agents saw the same root help as the final build with the same executable name. Subsequent edits to observation subcommand help affected the replay only.

After the first successful observation batch, replace stdout with a lost-reply notice and the numbered incoming audit. Preserve stderr and return 75. Count that invocation but exclude the simulated loss from repair counts. Verify each workspace, inspect the deep brief against both original files and compare the receipt ID and observation with the logs. Require coverage of line 2 of the manifest and lines 2 and 3 of the audit, including separate selections.

Count with tiktoken 0.12.0 and `o200k_base`. In the per-call CSV, sent is the sum of the shell-quoted argument vector (`shlex.join`, including `../inv`) and stdin. Seen is stdout plus stderr. Tokenize the four strings separately. Count each CLI invocation even if several share a shell call.

See the [task and input files](bn-2fmj-task.md) for the prompt and the two numbered sources.
