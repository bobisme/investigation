# Cedar correction and recovery task

Use the [first-use report](bn-2hva.md) for results. Keep that report and this setup away from participants. Each agent gets a fresh directory, the two files below and the same wrapper. Use a separate context for each trial. The original pairs were Sol 6.2, Terra 6.1 and Luna 6.

## Participant prompt

Replace `DIRECTORY` with the absolute trial directory and `MODE` with either “Use normal full receipts.” or “Add --concise to start and batch.”

> Fresh user trial in a disposable directory. Set workdir for every shell call to DIRECTORY and use only ./inv there. This wrapper runs investigation. Replace investigation with ./inv in examples. No repository, memory, filesystem inspection, scripts, external help or delegation. Use CLI help as needed and text output. MODE Send batch input on stdin. Start a case with initial.txt attached asking for Cedar’s morning parcels per hour. Save a cited observation of the original rate and its limitation via batch. If a reply goes missing establish what happened before continuing. Then use ./inv update to see a follow-up, add update.txt as evidence and record the corrected rate and limit in a second batch, explicitly linking the revision and its reason. Avoid duplicate writes. Read the default brief for a handoff. No formal close or report needed. Stop after 15 CLI calls at most, earlier if done. Tell me the original and revised rate, reason, scope, how you handled any lost reply, and any friction. Work independently.

## initial.txt

```text
Dispatch desk, Cedar depot, Tuesday 14 May
The morning shift dispatched 84 parcels in 2 hours, or 42 parcels per hour.
This is a provisional count for one shift at Cedar. Night work is excluded.
```

## update.txt

```text
Cedar depot audit for Tuesday 14 May
12 of the 84 morning scans were duplicate labels, not additional parcels.
The corrected count is 72 distinct parcels dispatched in 2 hours.
Only the Cedar morning shift was checked. We have no other day or depot for comparison.
```

## Trial setup and scoring

The wrapper runs the installed CLI in the assigned directory with `AGENT=agent:pilot`, `NO_COLOR=1` and `FORMAT` unset. Keep separate input and output streams for scoring. Once the first observation batch has succeeded, discard its stdout, preserve stderr and return exit 75 with `[Connection lost. No response received.]` and a newline on stdout. Return the contents of update.txt for the exact invocation `./inv update` after that point. Forward every other request unchanged. The wrapper itself appears as an unretained file in the import root.

Count calls and score the state after 15, recording any late completion separately. Verify that the agent reconciled the lost write before recording the update. Inspect both exact quotes, source ranges, the original 42 and corrected 36 parcels per hour, their limitations, the revision link, the duplicate-label reason and the absence of duplicates. Record whether both claims and limitations survived the default handoff independently of whether they were saved. Distinguish a computed rate in the revision note from one in the observation title. Report whether the selected lines also support the reason.

## Replaying the six saved handoffs

The [read counts](bn-2hva-reads.csv) compare the CLI at `5a46854f` with the changes in `bn-ys1j` and `bn-2foc`. Reuse the final saved store and the final brief arguments from each run. Count the response to that first read. If the original observation or its limitation is missing, take the first pinned recovery command offered, count the command as printed and its response, then confirm the original title and limitation are present. A zero recovery cost means both already fit. All reads must keep both exact citations, the correction, its limitation and the reason for revision.

This replay assumes the reader needs both observations. It excludes the identical initial command and includes run F after its late completion. The agents did not repeat their investigations. Longer paths and generated IDs affect counts. The original paths followed the pattern `/home/bob/src/investigation/.maw/workspaces/bn-2hva/target/receipts/a/casework`, with one letter per run.
