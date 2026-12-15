# First-use correction and recovery task

The [trial report](bn-2fmj.md) explains the two builds and scoring. Replace RUN with the isolated run directory. The wrapper set the actor, captured each invocation and injected one missing reply. The agent saw the second file, with numbered lines, only after its first successful observation batch.

## Prompt

First-use trial. For every shell call set workdir to RUN and use only `../inv` there. It runs investigation. Substitute `../inv` in examples. No other tools or programs, filesystem inspection, prior context, memory, repository, scripts, external help or delegation. Begin with `../inv --help`. Use default text receipts. Send batch input on stdin. Open a case asking how many passenger boardings per hour the South Quay morning ferry handled, attach `shift.txt` and save a cited observation of the rate and its limitation via batch. If a reply goes missing, establish what happened before continuing. A numbered audit will arrive during the exercise. Retain `audit.txt` and record the corrected rate and limitation via batch. Explicitly link the revision and its reason, with citations covering both the corrected count and why it changed. Avoid duplicate writes. Read the default brief for handoff. No closure or report. Stop after 15 calls at most, earlier when done. Tell me both rates, reason, scope, recovery and any friction.

## Input files

`shift.txt`

```text
South Quay, 8 April, morning ferry
The manifest lists 126 boardings over three hours, averaging 42 boardings per hour.
One provisional morning count only. Private boats were excluded.
```

`audit.txt`

```text
South Quay, 8 April, morning ferry audit
The gate scanner counted 15 test swipes as passengers.
Removing them leaves 111 passenger boardings over those same three hours.
This covers one ferry terminal on one morning. It cannot establish a daily average.
```
