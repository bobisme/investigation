# Dev loop experiment bn-2da7: retaining one late file, and the handoff that demotes it

Development set `spent-038d6b1f`, reserve excluded, the 24-family subset (`--families 24`, subset seed 20261128) unless noted. Every run used `scripts/iterate.py` from this workspace, both arms and both variants. The haiku baseline ran on adapter 2. The Codex host fix (bn-1sc4, main e5faa641) landed while it ran, so every later run uses adapter 4 and includes gpt-6-luna; adapter 4's Claude path is the same as adapter 2's, so the haiku baseline stays valid for haiku. Luna has its own adapter-4 baseline on main's binary. Haiku is compared with haiku and luna with luna. These are development numbers on spent families. No claim follows from them until a fresh sealed set confirms it.

Intervals are the 95% family-bootstrap intervals that `iterate.py` reports (the gate's estimator, seed 872308). "Change vs baseline" is the change in the paired inv−notes difference on the shared cells.

## Mechanisms targeted

From [results-038d6b1f/investigation.md](../results-038d6b1f/investigation.md):
1. Retaining one late file was hard: `ingest` wants a JSON manifest, and `source add` was rarely found.
2. The unretained file was labelled "not in the case store" or "UNVERIFIED", and successors discounted it.
3. Help and schema reads were large and repeated, and drove output-token exhaustion.
4. CLI errors caused retries.

## Baselines

Main's binary at 3f2f4198 (sha256 c4c84314…), 24 families, 4 lanes.

`main-3f2f4198-f24`: haiku, adapter 2. 96 runs, 58 min, of which about 19 min was a wait for the login to renew.

| arm | accuracy | false-promo runs | missed items | statuses | inv. out p50/p90 | runs ≥80% out | CLI calls/run | CLI errors/run | help KB/run | wall s |
|---|---|---|---|---|---|---|---|---|---|---|
| inv | 81.7% | 6/48 | 44/240 | exh 8, ok 35, harness_error 2, tmo 3 | 54.1%/106.0% | 15 | 12.5 | 1.2 | 20.6 | 97 |
| notes | 90.0% | 2/48 | 24/240 | ok 45, tmo 3 | 36.8%/50.9% | 0 | 0 | 0 | 0 | 61 |

Paired inv−notes: **−8.3 pp [−14.6, −2.1]**, wall ratio 1.60. The two harness errors (`r0075`, `r0088`) are a `JSONDecodeError: Invalid \escape` in the harness, not in the CLI.

After the update arrived, 23 of the 48 haiku inv investigators tried `ingest` and 12 tried `source add`. The handoff notes of 21 of 48 match the approximate demotion pattern of the investigation script ("not ingested", "unverified" and the like). Example: `r0005` read `ingest --help` and `schema ingest`, built a manifest in five tries (an unknown field, no `case_id`, a `./` path), committed it without `extract_text`, hit `GATE_FAILED` on its first observation and ran out of output. In `r0013` the successor wrote that the update was "unverified and never ingested … not used as evidence".

`main-3f2f4198-f24-luna-a4`: gpt-6-luna, adapter 4, the same frozen binary. 96 runs, 27 min.

| arm | accuracy | false-promo runs | missed items | statuses | inv. out p50/p90 | CLI calls/run | CLI errors/run | help KB/run | wall s | shell-unavail |
|---|---|---|---|---|---|---|---|---|---|---|
| inv | 77.9% | 1/48 | 53/240 | ok 47, crash 1 | 8.4%/11.4% | 0.9 | 0 | 1.4 | 59 | 0 |
| notes | 83.3% | 4/48 | 40/240 | ok 46, crash 1, tmo 1 | 8.0%/12.8% | 0 | 0 | 0 | 58 | 0 |

Paired inv−notes: **−5.4 pp [−13.3, +2.1]**, wall ratio 1.02. No shell refusals on adapter 4. Luna still barely uses the CLI (0.9 calls per run).

## Iterations

Each iteration builds on the one before. Haiku rows compare with `main-3f2f4198-f24`, luna rows with `main-3f2f4198-f24-luna-a4`. Candidates ran with 6 lanes (3 per host), the baselines with 4, so wall times are only roughly comparable.

### Iteration 1: ingest given a source file repairs to `source add` (ea7790ad)

**Hypothesis (H2, H3).** Investigators that cannot find the one-file route dig through the ingest schema, build manifests that fail, and run out of output. If every wrong first try names `source add FILE` as its repair, they retain the file in one more call, exhaust less, and write fewer "not ingested" labels.

**Change.**
- `ingest ./FILE` (a positional file) and `ingest --input FILE` on a file that is not JSON now fail with a message that names `source add FILE`, and their `repair.argv` is that command with the invocation's other options (`--workspace`, `--case`, `--actor`, `--format`, `--dry-run`). Stdin input keeps the schema repair.
- The `ingest` help names `source add` in its first line and its after-help.
- A manifest that fails to parse or match the schema keeps its schema repair, and its message ends with the one-file route.
- The `GATE_FAILED` message for a source without decoded text names `source add FILE` and the manifest's `"extract_text": true`.

**Result.** 192 runs, 36 min.

| model | arm | accuracy | false-promo runs | exhausted | inv. out p50/p90 | runs ≥80% out | CLI errors/run | help KB/run | wall s |
|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 81.7% → 86.7% | 6 → 2 | 8 → 2 | 54.1%/106.0% → 58.8%/82.6% | 15 → 7 | 1.2 → 0.5 | 20.6 → 8.1 | 97 → 78 |
| haiku | notes | 90.0% → 92.9% | 2 → 3 | 0 → 0 | | 0 → 0 | | | 61 → 49 |
| luna | inv | 77.9% → 86.2% | 1 → 3 | 0 → 0 | | 0 → 0 | 0 → 0 | 1.4 → 1.9 | 59 → 51 |
| luna | notes | 83.3% → 83.3% | 4 → 0 | 0 → 0 | | 0 → 0 | | | 58 → 57 |

- Haiku paired inv−notes: −8.3 → **−6.2 pp [−10.8, −2.1]**. Change in the paired difference: **+2.1 pp [−5.8, +9.6]**; inv accuracy +5.0 pp [−0.4, +10.4]; notes accuracy +2.9 pp [−2.1, +8.8].
- Luna paired: −5.4 → +2.9 pp [−1.2, +7.1]. Change +8.3 pp [+0.4, +16.7]. Luna made 0.6 CLI calls per run and none after the update, so this change cannot have caused that shift. Read it as host noise: on 24 families, one arm can move 8 pp between runs with nothing changed that it uses.
- Behaviour after the update, haiku inv: no investigator ran `ingest`, and 28 of 48 used `source add`. Baseline: 26 ran `ingest`, 14 used `source add`. Handoff notes that call update.txt not ingested, not retained, unverified or the like (an approximate regex, within 120 characters of the name): 17 → 15 of 48.

**Reading.** The retention route works. Exhaustion, CLI errors, help bytes, runs near the output cap and false promotions all fell. But the handoffs demote the update about as often as before, so retention alone does not remove mechanism 1. The accuracy change is in the right direction, but it is inside the noise.

### Iteration 2: agent instructions v6, retention is not a judgement of the source (380d4ddf)

**Hypothesis (H1).** Investigators label a late file "unverified" or "not in the case", and CLI-arm successors set it aside. If the agent instructions say that retention preserves bytes and does not judge a source, that a file not yet retained is still evidence, and that a successor should read files the case has not retained, fewer handoffs demote the update and more successors adopt it.

**Change.** `docs agents` and `docs skill` move to `inv.agent-instructions.v6`. Step 2 names `source add FILE` for a later file and says retention is not a judgement of the source; a file not retained yet is weighed on its content and called "not retained", not unverified. "If taking over" adds: read the files beside the workspace that the case has not retained.

**Run.** Started 19:53 UTC. The coordinator stopped it at about 20:27 UTC (SIGTERM to the process group) so that another agent could benchmark on a quiet machine. This was not a failure. At the stop, 185 of 192 runs had records (all 96 luna runs; 89 haiku runs). Three haiku assignments were in flight (`r0085`, `r0093`, `r0096`) and left run directories without `run.json`; `release-trial.py run` moves such directories to `aborted/` on resume and records an `aborted_run_moved` deviation. Four more haiku assignments had not started. After the coordinator's "go" at about 20:54 UTC, `iterate.py resume` moved the three partial directories to `aborted/r0085-1`, `aborted/r0093-1` and `aborted/r0096-1` (3 `aborted_run_moved` deviations), re-ran those three assignments from the start and ran the four unstarted ones. The resume took 3 min 36 s.

**Result.** 192 runs.

| model | arm | accuracy | false-promo runs | exhausted | inv. out p50/p90 | runs ≥80% out | CLI errors/run | help KB/run | wall s |
|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 81.7% → 89.2% | 6 → 4 | 8 → 0 | 54.1%/106.0% → 51.5%/96.8% | 15 → 14 | 1.2 → 0.3 | 20.6 → 7.6 | 97 → 76 |
| haiku | notes | 90.0% → 90.0% | 2 → 4 | 0 → 0 | | 0 → 0 | | | 61 → 50 |
| luna | inv | 77.9% → 83.3% | 1 → 3 | 0 → 0 | | 0 → 0 | 0 → 0 | 1.4 → 2.0 | 59 → 58 |
| luna | notes | 83.3% → 83.8% | 4 → 2 | 0 → 0 | | 0 → 0 | | | 58 → 52 |

- Haiku paired inv−notes: −8.3 → **−0.8 pp [−5.4, +4.2]**. Change in the paired difference: **+7.5 pp [+0.8, +13.7]**; inv accuracy +7.5 pp [+2.9, +12.1]; notes accuracy +0.0 pp [−5.0, +5.8].
- Luna paired: −5.4 → −0.4 pp [−7.5, +5.4]. Change +5.0 pp [−6.7, +16.7].

**What the investigators read.** No haiku session in iteration 1 or 2, investigator or successor, ran `docs agents` or `docs skill`. In iteration 1, 47 of 48 haiku inv investigators read some `--help`, 14 ran `brief`, and 17 successors ran `brief`. Among the 44 recorded haiku inv runs of iteration 2, 16 handoffs demote the update (iteration 1: 15 of 48). The new instructions reach no one in this harness, so this iteration cannot move accuracy here. The root help and `brief` are the surfaces these agents read.

**Reading.** This run is in effect a second sample of iteration 1's binary behaviour: the only change is text that no session read. Its haiku paired change, +7.5 pp, has an interval that excludes zero; iteration 1's was +2.1 pp. The 5.4-point gap between two runs of the same effective behaviour is the noise of 24 families: haiku's notes arm, which uses no CLI, read 92.9% in iteration 1 and 90.0% here. Pooled, iterations 1 and 2 put the haiku change near +5 pp, with exhaustion gone (8 → 2 → 0) and CLI errors and help bytes down by more than half. The instructions change stays: it is correct guidance for hosts that load AGENTS.md. It is not credited with any of this.

### Iteration 3: `schema ingest` leads with the one-file command and a minimal manifest (9bc2ed39)

**Hypothesis (H3).** Agents that build a manifest read the 16.7 KB schema several times. A minimal manifest with `"extract_text": true` and the `source add` line at the top of the output would end that dig in one read.

**Change.** `schema ingest` (text and JSON) now starts with the one-file `source add` argv and a two-file example manifest that commits once the case ID is filled in, then the full schema. A test commits the example.

**Not measured on its own.** After iteration 1, no haiku or luna investigator ran `ingest` after the update, so this change has no path to an effect on these runs. It is measured only inside iteration 4.

### Iteration 4: a current brief names files the case has not retained (f2424262)

**Hypothesis (H1).** In iteration 1, 15 of 48 haiku handoffs still demoted the update, and the losing cells are `current_disposition` and `change_since_review`. In `r0054` the investigator never retained the update, and the successor's brief showed only `source.txt` evidence; the successor described the "change since review" as the brief's structural gap and kept the update out. A brief presents the record as if it were the whole picture. If a current brief names the files in the import roots that the case holds no copy of, and says that this is a storage fact and not a judgement of the file, successors will weigh the late file, and investigators will retain it.

**Change.** A current `brief` (no `--snapshot`) adds a `not retained` section: regular, non-empty, non-hidden files directly in each import root, at most 1 MiB each, whose SHA-256 matches no Artifact of the case; nothing inside the workspace; at most six names and a count. The note says that not retained means only that the case holds no copy, that it is not a judgement of the file, to read a file that may bear on the question and retain evidence with `source add FILE`, and that the agent's own notes need no retention. A historical brief has no section. The section's bytes come off `--max-bytes`, and the budget repair includes them.

**Result.** 192 runs, 38 min. Includes iteration 3.

| model | arm | accuracy | false-promo runs | exhausted | inv. out p50/p90 | runs ≥80% out | CLI errors/run | help KB/run | wall s |
|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 81.7% → 87.9% | 6 → 2 | 8 → 1 | 54.1%/106.0% → 39.8%/84.8% | 15 → 7 | 1.2 → 0.1 | 20.6 → 7.8 | 97 → 71 |
| haiku | notes | 90.0% → 90.0% | 2 → 2 | 0 → 0 | | 0 → 0 | | | 61 → 45 |
| luna | inv | 77.9% → 82.1% | 1 → 3 | 0 → 0 | | 0 → 0 | 0 → 0 | 1.4 → 1.4 | 59 → 66 |
| luna | notes | 83.3% → 82.9% | 4 → 3 | 0 → 0 | | 0 → 0 | | | 58 → 62 |

- Haiku paired inv−notes: −8.3 → **−2.1 pp [−5.8, +1.7]**. Change: **+6.2 pp [−2.5, +14.6]**; inv accuracy +6.2 pp [−0.8, +12.9]; notes −0.0 pp [−5.8, +6.2].
- Luna paired: −5.4 → −0.8 pp [−6.2, +4.6]. Change +4.6 pp [−5.4, +15.0].
- 2 haiku inv investigators and 11 haiku successors printed a brief that held the new section. Handoffs that demote the update: 14 of 48 (iteration 1: 15). The 11 cells whose successor saw the section had a mean inv−notes difference of −1.8 pp; the other 37 had −2.2 pp. That split is self-selected and small.
- Lowest output p50 so far (39.8%) and fewest CLI errors (0.1 per run). Two investigators ran `ingest` again; neither exhausted.

**Reading.** No effect beyond iteration 1 can be seen. The section reaches few sessions, because most successors read the notes and the files and never run `brief`, and the investigators that run `brief` mostly do so before the update arrives. The change stays because it is correct and costs nothing when every file is retained. It is not credited with an accuracy gain.

### Iteration 5 (owner-directed, bn-5giq): top-level help after `bn --help`, and `investigation tldr` (555de185)

**Direction.** The owner asked for this change (bn-5giq). It ships unless it measurably hurts.

**Change.** The root `--help` is now the one-line description, then a short section on why and when to use the program that also names `investigation tldr`, then the command list and options, then a QUICK REFERENCE by task, then exit codes. The quick reference covers init and start, `source add`, `evidence read`, `observe`, `note`, `brief`, `next`, `show`, a handoff export, `schema --list` with `record`, and `docs agents`. Its examples carry no `--format json`; `--format` stays in the options. `investigation tldr` prints the same reference, or its tasks as JSON. The help lint counts a QUICK REFERENCE block as examples. `fixtures/development/cli-goldens.json` was already stale on main at 3f2f4198 (`check-cli-goldens.py` is not part of `just check`); it is regenerated here.

**Result.** 192 runs, 34 min. Includes iterations 1–4.

| model | arm | accuracy | false-promo runs | exhausted | inv. out p50/p90 | runs ≥80% out | CLI calls/run | CLI errors/run | help KB/run | wall s |
|---|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 81.7% → 89.6% | 6 → 3 | 8 → 1 | 54.1%/106.0% → 35.5%/82.3% | 15 → 6 | 12.5 → 6.1 | 1.2 → 0.1 | 20.6 → 7.6 | 97 → 62 |
| haiku | notes | 90.0% → 91.2% | 2 → 4 | 0 → 0 | | 0 → 0 | 0 | | | 61 → 53 |
| luna | inv | 77.9% → 83.8% | 1 → 5 | 0 → 0 | | 0 → 0 | 0.9 → 1.8 | 0 → 0 | 1.4 → 2.7 | 59 → 62 |
| luna | notes | 83.3% → 85.0% | 4 → 7 | 0 → 0 | | 0 → 0 | 0 | | | 58 → 55 |

- Haiku paired inv−notes: −8.3 → **−1.7 pp [−8.3, +4.2]**. Change: **+6.7 pp [−2.1, +15.0]**; inv accuracy +7.9 pp [+0.4, +14.6]; notes +1.2 pp [−4.2, +7.5]. Wall ratio 1.15, the lowest so far.
- Luna paired: −5.4 → −1.2 pp [−6.2, +3.3]. Change +4.2 pp [−4.6, +12.9].

**Canonical use fell.** Counted from the harness's own record (journal events and operations in the handoff snapshot), 13 of 48 haiku inv investigators opened a case and 13 recorded an observation, against 31 and 29 in iteration 4 and 32 and 31 in the baseline. (A first count, which matched JSON receipts in the transcripts, gave 7; it missed text receipts, which the help now leads to because its examples carry no `--format json`.) 13 investigators ran `tldr`. The haiku investigators read the root help through `--help | head -40`, `-50` or `-60` (45 of 48 in iteration 4). With the start commands moved from the top of the help to the quick reference at its end, those first 60 lines now hold the description, the why/when section and the command list, and no start command. Most investigators then worked from plain files.

**Reading.** Accuracy did not fall, and the paired difference sits in the same band as iterations 1, 2 and 4. But it held because the inv arm stopped using the CLI and behaved like the notes arm, not because the record helped. For the product, which exists to be used, that is a measurable harm on the canonical-use diagnostic, though not on accuracy. Per the owner's direction this change ships; the harm is reported here and to the lead. Iteration 6 tests a fix that keeps the owner's layout.

### Iteration 6: the two start commands under the why/when section (9c39a86a)

**Hypothesis.** Iteration 5 lost canonical use (13 of 48 cases against 31) because a `--help | head -60` read no longer reaches a start command. If the why/when section ends with the two start commands (`init`, then `start --attach`), case use returns to the iteration-4 level, and accuracy holds. This keeps every owner requirement of bn-5giq: the why/when section stays directly under the first line, the quick reference and `tldr` are unchanged, and no example carries `--format json`.

**Change.** Three lines at the end of the why/when section: "Start a case on a file in the working directory:", then the `init` and `start` commands of the quick reference.

**Result.** 192 runs. One luna run (`r0180`) is a harness error, the same `JSONDecodeError: Invalid \escape` as `r0075` and `r0088` of the baseline.

| model | arm | accuracy | false-promo runs | exhausted | inv. out p50/p90 | runs ≥80% out | CLI calls/run | CLI errors/run | help KB/run | wall s | cases opened | observations |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 81.7% → 90.4% | 6 → 6 | 8 → 2 | 54.1%/106.0% → 41.7%/67.4% | 15 → 3 | 12.5 → 5.5 | 1.2 → 0.1 | 20.6 → 7.1 | 97 → 65 | 32 → 15 | 31 → 13 |
| haiku | notes | 90.0% → 90.0% | 2 → 5 | 0 → 0 | | 0 → 0 | 0 | | | 61 → 45 | | |
| luna | inv | 77.9% → 81.2% | 1 → 3 | 0 → 0 | | 0 → 0 | 0.9 → 2.0 | 0 → 0 | 1.4 → 2.4 | 59 → 61 | 2 → 10 | 1 → 4 |
| luna | notes | 83.3% → 87.1% | 4 → 1 | 0 → 0 | | 0 → 0 | 0 | | | 58 → 56 | | |

- Haiku paired inv−notes: −8.3 → **+0.4 pp [−5.0, +5.8]**. Change: **+8.8 pp [+0.8, +17.5]**; inv accuracy +8.8 pp [+2.9, +15.0]; notes −0.0 pp [−5.0, +5.4].
- Luna paired: −5.4 → −5.8 pp [−12.9, +1.3]. Change −0.4 pp [−9.6, +8.8]. Luna's notes arm rose 3.8 points with nothing changed that it uses.

**Reading.** The start lines did not bring haiku's case use back: 15 of 48, against 13 in iteration 5 and 31 in iteration 4. So line position was not the main cause. The haiku investigators that skip the CLI read the help, then go straight to "Writing the provisional review…" in plain files. The likelier cause is the new opening. Before bn-5giq the help began with an imperative, "Start here: two commands open a case on a file". Now it begins with a condition, "Use investigation when a question needs several observations … Skip it for one-shot lookups", and a task with one source file, as these are before the update arrives, can read as below that bar. That is a judgement the help invites, and for one file it is not wrong, but these tasks include a handoff, which the help lists as a reason to use it. Luna, which barely used the CLI before, opened more cases (2 → 10). The accuracy change is the largest so far, but iterations 1, 2, 4, 5 and 6 all lie between +2.1 and +8.8 pp on overlapping intervals.

## Haiku cells split by canonical use (descriptive)

Mean inv−notes accuracy difference of haiku cells, split by whether the inv investigator's handoff journal holds any event, that is, whether it opened a case. The split is defined by what the investigator did, so it is self-selected and supports no causal claim. Cells: used / unused.

| run | used | unused |
|---|---|---|
| baseline (main) | 32 cells, −7.5 pp | 16, −10.0 pp |
| iteration 1 | 38, −8.4 pp | 10, +2.0 pp |
| iteration 2 | 32, −1.3 pp | 16, −0.0 pp |
| iteration 4 | 31, −3.2 pp | 17, 0.0 pp |
| iteration 5 | 13, +1.5 pp | 35, −2.9 pp |
| iteration 6 | 15, 0.0 pp | 33, +0.6 pp |

The baseline's unused cells include the two harness errors, which score 0, and the investigators that ran out of output before they opened a case.

## 48-family confirmation: HEAD (aafd44c7, iterations 1–6) against main (3f2f4198)

Two runs at once, 4 lanes each, adapter 4, haiku and gpt-6-luna, `--families 48`: baseline `base-3f2f4198-f48-a4` (saved as `main-3f2f4198-f48-a4`) and candidate `cand-aafd44c7-f48`. 384 shared runs. One candidate haiku run is a harness error, and one baseline luna run crashed.

| model | arm | accuracy | false-promo runs | exhausted | inv. out p50/p90 | runs ≥80% out | CLI calls/run | CLI errors/run | help KB/run | wall s | cases opened | observations |
|---|---|---|---|---|---|---|---|---|---|---|---|---|
| haiku | inv | 87.1% → 90.2% | 3 → 9 | 8 → 0 | 59.7%/102.6% → 38.5%/63.6% | 27 → 5 | 12.6 → 4.1 | 1.2 → 0.1 | 18.1 → 6.8 | 83 → 57 | 62 → 21 | 61 → 20 |
| haiku | notes | 92.3% → 92.1% | 6 → 6 | 0 → 0 | | 0 → 0 | 0 | | | 47 → 50 | | |
| luna | inv | 85.4% → 86.0% | 0 → 6 | 0 → 0 | | 0 → 0 | 0.7 → 2.0 | 0 → 0 | 1.9 → 2.5 | 55 → 63 | 4 → 20 | 0 → 6 |
| luna | notes | 87.3% → 87.7% | 6 → 2 | 0 → 0 | | 0 → 0 | 0 | | | 54 → 55 | | |

- Haiku paired inv−notes: **−5.2 pp [−8.3, −2.3] → −1.9 pp [−5.4, +1.5]**. Change, haiku only: **+3.3 pp [−2.1, +9.0]**. This uses a family bootstrap in a scratch script; the harness reports only the pooled change, which is +1.8 pp [−1.7, +5.2] for both models. Inv accuracy +1.9 pp [−1.4, +5.1] pooled.
- Luna paired: −1.9 → −1.7 pp; change +0.2 pp [−5.8, +6.0].
- Wall ratio inv/notes 1.37 → 1.14.

**Verdict against the stop condition: not met.**
- Budget exhaustion dropped (8 → 0, runs at ≥80% of output 27 → 5).
- The haiku paired difference moved up, but its interval includes no change.
- False promotions in the inv arm rose, haiku 3 → 9 of 96 and luna 0 → 6, while notes-arm false promotions held or fell. That breaks the "false promotions do not rise" condition.

The 24-family +8.8 pp of iteration 6 did not hold at 48 families. Its 24 families gave the largest of five overlapping estimates, and the main 24-family baseline was low (inv 81.7% against 87.1% here).

**Reading.**
- What the changes deliver: no more output exhaustion, and lower CLI cost per run (errors 1.2 → 0.1, help 18 → 7 KB, calls 12.6 → 4.1, inv wall time 83 → 57 s).
- What they cost: the bn-5giq help (iterations 5–6) cut haiku case use from 62 to 21 of 96.
- With most haiku investigators now working from plain files, the inv arm behaves more like the notes arm. That shrinks the gap without the record helping. The rise in false promotions is not explained yet; check whether it falls in the runs that opened a case or in those that did not.
- Possible next step, not done here: reword the conditional opening of the root help so that a handoff task reads as a reason to open a case. Then measure at 48 families against `main-3f2f4198-f48-a4`.
