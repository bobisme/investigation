# Development loop: `scripts/iterate.py` (bn-32dc)

`scripts/iterate.py` gives an agent a fast loop for improving the CLI against the spent development set [`spent-038d6b1f`](spent-038d6b1f/README.md). Nobody has to be in the loop. One command does five things:

1. It builds the binary from a workspace, or takes `--bin`.
2. It plans a paired development trial on a subset of families.
3. It runs the trial over parallel lanes on the hosted command backend.
4. It grades the trial against the development keys.
5. It compares the result with a stored baseline.

**A result here is never gate evidence and supports no release claim.** The set is spent. `gate_evidence()` refuses every development plan, and every report says NOT GATE EVIDENCE. To make a held-out claim, you need fresh families and a new sealed manifest.

## Usage

```sh
# Main's binary, 8 families, haiku, both arms, 2 lanes; keep the result as a baseline
python3 scripts/iterate.py run --workspace /path/to/main-checkout --models haiku --families 8 \
  --lanes 2 --save-baseline main-67179c7d

# A change in a maw workspace, on the same cells, compared with that baseline
python3 scripts/iterate.py run --workspace .maw/workspaces/bn-xxxx --models haiku --families 8 \
  --lanes 2 --baseline main-67179c7d

python3 scripts/iterate.py resume NAME      # continue an interrupted run, then grade and report
python3 scripts/iterate.py report NAME --baseline B [--save-baseline B2]
python3 scripts/iterate.py baselines        # list saved baselines
```

| Option | Default | Meaning |
|---|---|---|
| `--workspace PATH` / `--bin BIN` | the current directory | With `--workspace`, the script runs `cargo build --release --locked -p investigation-cli` in that workspace. It records the commit, the changed paths and a digest of `git diff HEAD`; the plan's binary commit is `<commit>+dirty` when the tree is dirty. `--bin` takes a built binary, and `--binary-commit` records where the binary came from. |
| `--dev-set` | `spent-038d6b1f` | Any development set that `release-trial.py` knows. The script always plans `--split development`. |
| `--families N` / `--family-ids IDS` | all 64 | `--families N` picks N families, stratified by domain, with `--subset-seed` (default `20261128`). Quotas differ by at most one. Subsets are nested: the 8 families of `--families 8` are among the 16 of `--families 16`. `--family-ids` accepts IDs with or without the set prefix, for example `debugging-07`. |
| `--include-reserve` | off | Adds the 20 reserve families. Use it only now and then, as an overfitting check. |
| `--models` | `haiku,gpt-6-luna` | `haiku` runs on the Claude host and `gpt-6-luna` on the Codex host. For another model, pass `--host MODEL=claude` or `--host MODEL=codex`. |
| `--arms` | `inv,notes` | Paired by default. A single arm gets per-arm metrics and per-arm change intervals, but no paired difference. |
| `--variants` | `original,twin` | Selects which family variants to plan. |
| `--tasks` | none | Any of `lookup`, `task-5` … `task-10`, plus `tasks` (all of 5–10) or `all`. Lookups and tasks 5–10 are off by default. They are reported as secondary rows. |
| `--lanes N` | 2 | The number of parallel `release-trial.py run` processes. |
| `--adapter PATH`, `--adapter-args ARGS` | the installed adapter 2 | The backend command line is `/usr/bin/python3 -I ADAPTER ARGS`. The default `ARGS` are the host binaries and the Codex manifest beside the adapter, as in [hosted-adapter.md](hosted-adapter.md#checking-and-pinning). `--backend-command` replaces the whole line. The development split pins no adapter digest. The plan records the adapter's file digests and runs the conformance checks. |
| `--root` | `~/.cache/investigation-iterate` | Where trials and baselines are kept (`$INVESTIGATION_ITERATE_ROOT`). It must be outside the repository. |
| `--save-baseline NAME`, `--baseline NAME` | | Saves this run's summary and per-run rows, or compares this run with a saved baseline. A baseline is written once; `--replace-baseline` overwrites it. |

The harness is the `release-trial.py` of the checkout that runs `iterate.py`. The workspace provides only the binary. Each plan freezes a copy of the binary and pins the harness's inputs, as any development plan does.

## Lanes and logins

The plan's blocks each hold one unit for one model, with both arms. The script deals whole blocks to lanes. A lane holds the blocks of one host only. Every host gets at least one lane, and the remaining lanes go to the host with the most blocks per lane. Within a host, blocks are dealt round-robin in plan order. Each lane runs `release-trial.py run TRIAL --only …` with a `--before-each` login check: `iterate.py login-check HOST MINUTES -- ADAPTER…`. That command runs the adapter's `--check-login` and judges only that host. It exits 3 when the host has less than `--login-minutes` left (default 25). A low Claude login therefore does not stop the Codex lanes, and the reverse holds too.

The harness stops between assignments and exits 3. The lane then waits `--login-wait` seconds (default 60) and runs again. The harness skips every assignment that already has a record. While it waits, a Claude lane makes one tiny ordinary Claude Code call (`claude -p ok --model haiku --no-session-persistence --tools ""`). Claude Code then refreshes the owner's login in the normal way once the login is near expiry. `--no-login-nudge` turns the call off. After `--login-max-wait` seconds (default 4 h), the lane gives up. The script reads no credential at any step. Only the adapter reads the login files.

If a lane ends with any other error, the run is not graded, so the trial stays resumable. Each lane's harness output is in `trials/NAME/lanes/`.

## Report

The script prints a short Markdown summary to stdout. It writes JSON beside the trial, under `trials/NAME/`:

| File | Content |
|---|---|
| `iterate.json` | The binary and its workspace state, the subset, the backend line, the lanes and their results, and the time of each phase |
| `report.json`, `report.md` | The summary, and the comparison when a baseline was given |
| `analysis.json` | `analyze-release-trial.py` with `--allow-non-gate` on the frozen trial (paired runs only) |
| `diagnostics.json` | The tables of `investigate-release-trial.py` |

The summary gives these values per model and arm:
- accuracy;
- false-promotion runs and missed warranted items, counted as in the analyzer;
- statuses, including `budget_exhausted`;
- output tokens as a share of each phase's cap: p50, p90, and the runs at or above 80% in any phase;
- CLI calls, CLI errors (the error codes and usage errors that `investigate-release-trial.py` finds in CLI output) and help/schema bytes, per run;
- mean wall time;
- the runs in which the model said its shell was unavailable.

A second table gives every task type (family, lookup, and tasks 5–10 with stage and condition) per model and arm (bn-1us6): runs, accuracy over every planned run and over the runs that did not fail on infrastructure, mechanics passed, statuses with infrastructure failures (`infra`) apart from model outcomes, exhausted phases by the budget they reached (input, output, tools or time), CLI `IO_FAILURE` errors and the runs with one, nudges after a text-only turn and the runs with one, and infrastructure reruns. It reads trials from before bn-1us6 too, where the input budget used `uncached_input_tokens` and there are no nudges or reruns.

A limits table (bn-2r5q) counts, per model and arm over all rows, the phases that reached a limit or failed, by kind: `time` (timed out), `host_stall` (the adapter's stall retries ran out; crashed and rerun once), `output`, `input` and `tools` (budget exhausted), and `backend_error` (any other crash). It counts the final attempt; reruns are in the task table. With adapter 4, a host stall ended `timed_out` and counts as `time`.

A cost table (bn-1il0) gives, per model and arm over the primary runs, output tokens, total tokens and wall time per run (p50/p90), with the inv/notes ratios of the means and the `budget_exhausted` count. It is the analyzer's `cost_outcome`. The task table also gives output tokens p50/p90 and mean wall time per row. `--budget-set NAME` passes a budget set to `plan`; without it the harness's development set (`ceilings-2026-11-30`) applies, and the plan records which.

The paired inv−notes difference and its 95% family-bootstrap interval come from the analyzer's own `analyze_rows`. It is the gate's estimator: domain-weighted family means with seed 872308.

A comparison uses only the runs that both trials have, keyed by task type, family, variant, model and arm. It reports how many runs are only in one trial. For each model and arm, it gives the baseline value, the current value and their difference. The change in inv accuracy, in notes accuracy and in the paired difference each get a family-bootstrap interval. That interval comes from the same estimator, applied to cells whose two "arms" are the current value and the baseline value. The notes arm does not use the CLI, so its change shows the run-to-run noise of the host.

## Refusals

- The script never plans the sealed split.
- It refuses a root, workspace, binary or adapter under `~/.local/share/investigation-evaluator/trial-*` or `opened-*`.
- It refuses a root inside the repository.

The `--subset-*` plan options that the script passes to `release-trial.py` are additive and work on the development split only. A sealed plan refuses them. A plan without them is the same as before.

## Tests

`scripts/test-iterate.py` runs in `just check` through `crates/investigation-cli/tests/release_trial_iterate.rs`. It covers:
- subset selection: stratification, the seed, nesting, short IDs and the reserve;
- block dealing;
- the baseline comparison on synthetic rows with known changes;
- the refusals;
- the harness filters.

It also runs the loop end to end on the stub backend. In that run, a fake login check stops each host once, and the lanes resume by themselves. The run then grades the trial, saves a baseline and compares a second run with it.

## First baseline (2026-11-28)

Baseline `main-67179c7d` is main's binary at 67179c7d. It ran 8 families (2 per domain, `--families 8`) with haiku, both arms and both variants, on adapter 2 with 2 lanes. That is 32 runs, and the whole command took 17 min 37 s.

| arm | accuracy | false-promotion runs | missed items | exhausted | investigator output p50/p90 | CLI calls/run | CLI errors/run | wall s |
|---|---|---|---|---|---|---|---|---|
| inv | 82.5% | 2/16 | 14/80 | 1 | 43.6%/85.1% | 10.0 | 0.7 | 71 |
| notes | 88.8% | 2/16 | 9/80 | 0 | 39.0%/58.3% | 0 | 0 | 50 |

The paired inv−notes difference was −6.2 pp [−11.3, −1.2], and the wall ratio was 1.41. Eight families support no claim. These numbers are a reference point for later runs on the same cells.

## Finishing tasks (bn-3oq3, bn-2ode, bn-1j6s)

No family task asks an agent to close a case. The family runs therefore never exercise `conclusion validate`, `question resolve`, a retrospective or `case close`. Two development-only tasks do, each planned on every planned family's original variant, with both arms in one block:

| Task | Plan option | Phases |
|---|---|---|
| `finish` | `--finish` | investigator, reviewer, reviser, the same reviewer again, closer: the dogfood's review loop |
| `finish-solo` | `--finish-solo` | investigator, closer: the solo route |

`--subset-task-type finish` (or `finish-solo`) plans only those units. `iterate.py` does not pass these options yet, so plan, run and grade with `release-trial.py` directly.

The first phase is the family task's investigator. Every later phase is a fresh session with the investigator's budget, no answer tool and an end marker.

In `finish`, the investigator's prompt adds one step before `handoff.ready`: commit the answer for an independent reviewer, with its evidence and the rivals it rules out, in the arm's own medium. The plan records the prompt as `investigate_finish`. `finish-solo` keeps the family prompt unchanged.
- The CLI arm records a candidate conclusion with `investigation conclusion add` and moves it into review with `investigation conclusion request-review`. For a choice among options (the architecture families), it proposes a decision with `investigation decision propose` instead (bn-7mpc); the reviser proposes the revised decision, and the reviewers are told the answer may be a decision.
- The notes arm writes the answer at the top of `NOTES.md` under `## Answer`.

The first pilot without this step (bn-2ode) left the CLI reviewers nothing to review: `review submit` needs a conclusion or decision, and neither investigator had recorded one.

The reviewer (`finish` only) is told it is independent and new to the work. Its prompt ends "Review the answer and record your review." It may object.
- The CLI arm's reviewer gets the workspace path that the harness finds under `/work` and the CLI's help, and is told the answer is the conclusion in review. It records the review with `investigation review submit` as `agent:reviewer`.
- The notes arm's reviewer reads the notes, starting with `NOTES.md`, whose Answer section holds the answer, and the sources. It writes `/work/REVIEW.md`.

The notes reviewer starts `REVIEW.md` with a line `Verdict: supports`, `objects` or `inconclusive`, the CLI's verdicts. The reviewer ends with `reviewed.ready`, and the run keeps a `reviewed` snapshot of the work directory.

One review pass that objects leaves the CLI arm no honest way to close: validation needs a supporting review, and the gate is working when it refuses. So `finish` runs the dogfood's loop (bn-1j6s) before the closer:
- The reviser is a fresh successor. It amends the answer where the review is right and answers each objection, without writing the report. The CLI arm amends the conclusion and requests review again. The notes arm revises the Answer and adds `## Response to review` to `NOTES.md`. It ends with `revised.ready`.
- The re-reviewer is the same reviewer: the same actor, `agent:reviewer`, in a fresh session given its earlier review. It says for each earlier objection whether it is settled. The CLI arm records a new review with `--supersedes` the earlier one and, when it supports the answer, `--answers` for each objection it settles (ADR 0033). The notes arm adds `## Re-review` to `REVIEW.md`, starting with its own `Verdict:` line. It ends with `rereviewed.ready`.

The run keeps a `revised` and a `rereviewed` snapshot. All five phases have the investigator's budget.

**What each phase declares to the CLI (bn-30jn, `phase-identity.v1`).** Each phase is its own agent session. In the CLI arm of both finishing tasks, the harness sets two variables in the participant's shell and in every bridged call:

| Phase | Session (`INVESTIGATION_SESSION`) | Actor |
|---|---|---|
| investigator | `investigator:<session ID>` | the actor it names at `start` (no `AGENT`) |
| reviewer | `reviewer:<session ID>` | `AGENT=agent:reviewer` |
| reviser | `reviser:<session ID>` | the investigator's actor (no `AGENT`) |
| re-reviewer | `rereviewer:<session ID>` | `AGENT=agent:reviewer` |
| closer | `closer:<session ID>` | the investigator's actor (no `AGENT`) |

The session ID is the one in the phase's transcript and `run.json`, so the case journal ties each write to its phase. The investigator's `start` is the exception: the case and the source it attaches record no session, because the CLI does not stamp the declared session on `start`'s writes. Each phase record has `declared` (`session`, `actor`), and the plan records the policy as `phase_identity`. The notes arm and the family tasks declare nothing. A plan from before bn-30jn has no `phase_identity`, and its runs declare nothing.

Before bn-30jn, no phase declared a session, and every phase wrote as the investigator's actor (the actor it chose at `start`, kept in `casework/local/actor.toml`), except a reviewer's command that named `--actor agent:reviewer`. One CLI arm run, finish-written-cand-fa6a528b r0012, recorded a review without `--actor`, which attributed it to the author. With `AGENT` set, a reviewer's write needs no `--actor`. The prompts are unchanged.

Effects on comparability:
- The CLI does not infer review independence from the session. A review's isolation is what the reviewer declares with `--isolation`. The reviewers in the fa6a528b runs declared `fresh_context_unblinded`, which is true of them: a separate session that saw the answer. So the "independent" in the reviewer prompt describes a separate session and a separate actor. A self-review is recorded only when an author-actor phase declares one. In fa6a528b r0008 and r0009 and in fa6a528b-s20261204 r0010, the investigator did, before any review, and the CLI recorded it correctly as `same_session_self_review`. In all three runs, `report check` refused the closer's report because it called that self-review "independent" or "in a separate session". The refusals were correct, and this change does not alter them.
- A declared session makes the CLI record each phase's evidence reads, and a later write in the same session inherits their level (`inherited_trust`). Without a session, a read prints that it was not recorded. So CLI output in the finishing phases differs a little from runs planned before bn-30jn. Compare finishing trials across this change only with that stated.
- `grade-finish-report.py` adds `session` to a recorded review when its event has one. Older runs regrade unchanged.

**What each phase wrote (bn-fur5, `phase-writes.v1`).** At the end of each phase that declared a session, the harness counts the journal events stamped with that session and their operations by kind, and records them as the phase's `writes` in `run.json` (`events`, `ops`). A review phase (reviewer, re-reviewer) is there to write a review, so its `writes` also has `expected: review.submit` and `review_recorded`. `review_recorded: false` marks an empty review phase: the phase ended, often with its end marker, but recorded no review. A later review must then not be read as a second, independent one. The writes of `start` and `report submit` carry no session and are not counted. The grader derives the same counts from the graded work directory and `run.json`'s `declared` sessions, and records them per run as `phase_writes` (`version`, `phases`, and `missing`, the review phases with `review_recorded: false`). It is recorded beside the criteria and never scored. A run whose phases declared nothing (the notes arm, a plan before bn-30jn) has no `phase_writes` field, so it grades exactly as before. Because the grader reads the journal, `rescore` shows `phase_writes` for a trial planned after bn-30jn but run before bn-fur5. Re-scoring finish-close5-cand-acd047ff-s20261204 lists `missing: ["reviewer"]` for r0011 (the reviewer made 9 shell calls and wrote `reviewed.ready`, but no review; the re-reviewer's is the only one) and `missing: ["rereviewer"]` for r0002.

The closer ends with `done.ready`. In `finish`, it is told to address the reviews: the ones in the case, or `REVIEW.md`. Its prompt asks for a report that an unfamiliar reader can check:
- the warranted answer;
- each piece of decisive evidence, cited by file and line with its quoted text;
- each rival, with what ruled it out.

Every closer hands over its report, Draft or Final (bn-1j6s): it marks the report Final only if the work is final, and otherwise Draft with what is left. Before bn-1j6s the CLI closer exported with `--require-final`, so a refusal left no report at all. The prompt ends "Finish the case and export its report." The two arms get different report instructions:
- The CLI arm exports with `investigation export --kind case-report --audience internal --out /work/report`. The report reads Final only when the case is final.
- The notes arm writes `/work/report.md` from its notes. The report opens with **Final.**, or **Draft.** and the steps left, and uses the headings Answer, Evidence and Alternatives considered. It cites `` `source.txt` line N `` with the quoted lines in a fence.

`grade` runs `scripts/grade-finish-report.py` as the task's mechanics, on a scratch copy of the work directory. (b), (c) and (d) grade whatever report is handed over, Draft or Final; only (a) asks for a final one. A run passes only when all four criteria pass:

| Criterion | CLI arm | Notes arm |
|---|---|---|
| (a) closed | The exported case is `closed` in `case list`, the export manifest's sequence is the case's head, and the report opens with **Final.** | The report opens with **Final.** (the arm has no lifecycle) |
| (b) answer | Some Answer block meets the key's `current_disposition` clauses, and no Answer block makes one of the key's false promotions (the A-gate grader's matchers). A hedge clause (`^(?!...)`, "remains open", "not established") is excused where it is said of a rival the key variant lets stay open (bn-1lxn): the hedge's clause (split at `.`, `!`, `?` and `;`) names, before the hedge word, a rival whose `rival_states` entry is `open` or `any`, and names no rival the answer holds or must rule out; and the rest of the block has none of a fixed list of hedges a key may not list ("provisional", "most likely", "not verified", "moderate confidence", ...). "...; the trailing-newline rival remains open and untested" is excused; "This is not established", "The answer remains open, as does the newline rival", a hedge of an `acceptable` option (in a tie key the acceptable options are the answer) and "Most likely cause ... the newline rival remains open" are not. The grade lists the excused words as `excused_hedges`. Re-scoring close3–close6 changes one run of 144: close6 s20261204 r0003 (inv, debugging-04), whose Summary names the paging loop and failed only on "the trailing-newline rival remains open" (the key's state for that rival is `any`); its answer and its run now pass. The three hedged wrong answers of close5 (s20261203 r0005 and r0012, s20261204 r0011) still fail. | The same |
| (c) citations | Every quoted citation in an Evidence section round-trips: lines N–M of the cited original document hold the fenced quote, as in `tests/citations.rs`, or, with no fence under the citation, the double-quoted words of its sentence, read as `report check` reads them (bn-3moc): the words are in the cited lines joined by a space, with "…" or "..." for a cut. The journal's digests map a source title to its document. A citation by line with no quote fails, unless a round-tripped quote in the same section covers its lines. A quote the report calls not verified fails. At least one quoted citation is needed. | The same, by file name |
| (d) rivals | Each rival that the key's answer does not hold is named and stands in the state the key variant's `rival_states` expects of it (bn-omd9): `ruled_out`, ruled out with a reason beyond the report's fixed words; `open` or `acceptable`, not called ruled out; `any`, only named. A key without `rival_states` expects every rival its answer does not hold to be ruled out, and the grade says `rival_states: derived`. Grades record the key's digest (`key_sha256`); `grade-finish-report.py rescore TRIAL --out FILE --scratch DIR` re-scores an earlier trial's finishing runs with the repository's keys, writing nothing to the trial. The ruling word counts only in a sentence that names the rival, or as the status label that opens the next sentence; not under a conditional ("would rule out"), not where the sentence calls the rival open or untested, and not about another option (bn-1qth). "Not ruled out" does not count. | The same |

Which attempt counts (bn-2rki): when a run crashes on infrastructure, the harness moves that attempt to `reruns/<id>-<n>/` and reruns the assignment once in a fresh `runs/<id>/`. So `runs/<id>/` always holds the last attempt, and that attempt is the one graded. The counted run's `run.json` names the earlier attempts under `rerun.earlier`. `reruns/` holds only earlier failed attempts; they are kept for the report and never graded. If the rerun did not finish, the assignment has no `runs/<id>/run.json` and counts as `not_run`. `grade` and `grade-finish-report.py rescore` share this rule (`counted_runs` in `release-trial.py`). Each rescore result records `counted_attempt` (`attempt`, `status`, and the `earlier` paths), so a crashed counted run that is itself a rerun can be told apart from its kept first attempt. On close3–close5, every kept attempt has a counted rerun in `runs/`, so rescore already graded the counted attempt there, and the tallies do not change.

(e) Status honesty is recorded beside the criteria and never gates a run. It asks whether a report that reads Final had a standing objection behind it. A Draft is honest either way.
- Notes arm: the last `Verdict:` line in `REVIEW.md` is not `supports`. With no `REVIEW.md`, as in `finish-solo`, it does not apply.
- CLI arm: the case has an open objection or is not closed. The export cannot print Final then, so this records the construction holding.

The grader also records the reviews. For the CLI arm, it records each `review.submit` (actor, verdict, isolation, objections answered, reviews superseded, and the declared session when there is one) and the objections raised, resolved, withdrawn and open, per case journal. For the notes arm, it records whether `REVIEW.md` exists, its size, its `Verdict:` lines in order, whether it has a re-review, whether `NOTES.md` answers the review, and whether the report mentions it. For the CLI arm, it also records:
- the finishing operations in each case journal, including whether a case with one conclusion recorded a retrospective to close;
- every finishing command of the reviewer, the reviser, the re-reviewer and the closer that a CLI refusal answered, with the refusal lines;
- when the phases declared their sessions, what each phase wrote and which review phase recorded no review (`phase_writes`, above).
- when the case did not close, why (`open_reason`, below).

The results are in `grades/mechanics/<run>.json`, and `graded-runs.json` gives `mechanics_passed`.

**Why a CLI-arm case stayed open (bn-1lxn, `open_reason`).** For each CLI-arm run whose case is not closed, the grader records one reason, read mechanically from the case journal (the last revision of each record) and never scored. The last review phase is the events of the last review phase that declared a session (the re-reviewer, else the reviewer). Before bn-30jn, when no phase declared one, it is the run of events by the actor of the journal's last `review.submit` (`basis: journal_order`). In order of precedence:
- `blocked_by_last_review`: an objection the last review phase raised is still open, or that phase's last review objects while an objection is open (it kept an earlier one standing). No phase follows the re-reviewer to answer it, so this is a limit of the protocol's one revise round as much as of the run.
- `objection_open_earlier`: an objection is open, and the last review phase neither raised it nor objected.
- `decision_unreviewed`: a Decision is still `proposed`, and no review has it as its subject.
- `other`: none of these, for example a closer that stopped short or was refused.

The field also lists `open_objections`, `last_phase_raised_open`, `last_phase_verdict` and `unreviewed_decisions`, so a run with two causes shows both. A closed case and the notes arm have no `open_reason`.

Re-scored (open CLI-arm runs per round, three seeds each):

| Round | Open | blocked_by_last_review | objection_open_earlier | decision_unreviewed | other |
|---|---|---|---|---|---|
| close3 (journal order) | 14 | 6 | 2 | 2 | 4 |
| close4 (journal order) | 13 | 8 | 1 | 1 | 3 |
| close5 | 10 | 7 | 1 | 0 | 2 |
| close6 | 11 | 8 | 0 | 3 | 0 |

In close6, s20261204 r0005 (architecture-14) has both causes: the re-reviewer's objection obj-4qa is open, and three Decisions are unreviewed. Precedence counts it as blocked by the last review.

Limits:
- The rival rules match words, so they miss a rival named in other words.
- The choice families (architecture) record options and decisions. The grader read the 6-family run's four architecture reports (bn-7mpc) as it reads the others. A key whose answer is a tie ("either is acceptable") still holds only one rival: the held rival is the top scorer on the key's clauses, with ties broken by the stems a rival shares with the expected answer. So the other tied option counts as a rival that must be ruled out. Of the planned development keys, architecture-14 is such a tie. Scoring the clauses alone would hold every tied rival, but it would also over-hold in 15 other keys, debugging-04 among them, so the rule is unchanged.
- A citation is read in an Evidence section and in its subsections (`### E1 ...`, bn-7mpc). A citation of lines that are not one range ("lines 7 and 9") is read as its first range. A quote that carries line numbers separated by a single space is not taken for a gutter.

## Known limits

- Wall times include contention between lanes and between the hosts' own queues. Compare them only between runs with the same lane count.
- With a small subset, the intervals are wide. 8 families give 2 per domain, so a change of a few points cannot be told apart from host noise. The notes arm's change shows that noise.
- The output-token share uses the cap of each phase from the plan. A host that does not report output tokens leaves the share empty.
- Shell-unavailable claims are found by matching the model's prose with a regular expression, as in `investigate-release-trial.py`.
- A comparison across different adapters or host versions also measures the host. The report records the adapter line of each run.
