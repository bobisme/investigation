# Dogfood: why did the notes arm drop between two dev trials? (bn-27ew)

This note records one real investigation run in `investigation` on 2026-12-01/02, as the baseline dogfood of goal bn-3n92 (finish and report) before the finishing and report work changes anything. It logs every point where the tool got in the way, for the investigator and for an independent reviewer.

## The case

| | |
| --- | --- |
| Question | Why did notes-arm accuracy fall 3.8 pp between dev trials main-7c7253b9-4e-f48 and cand-922d75d3-4e-f48 when nothing in the notes arm changed? |
| Binary | release build of main d077297f |
| Workspace | `~/.local/share/investigation-dogfood/notes-drop/casework` (mode 0700, outside the repository); evidence files and the scripts that made them beside it |
| Actors | `agent:investigation-dev` (the lead, investigator); `agent:reviewer` (a fresh agent given only the workspace path, the CLI's help and the dev-trial files) |
| Outcome | closed, answered; conclusion `concl-ln4` validated by review `rev-25d` |
| Size | 25 observations (2 retracted), 5 hypotheses (4 rejected or restated), 8 assessments (3 retracted), 1 conclusion at revision 7, 3 reviews, 1 objection, 1 retrospective; 32 snapshots |

**Answer.** The drop is not a change in the notes arm: the two plans match in every field the notes arm uses or is graded by, and notes runs make no CLI calls. Both models dropped in the same trial (paired by family and variant, z −3.2 over 192 pairs), for a reason not identified; the size of the drop is within the spread between 14 earlier trials. Per-run noise alone is unlikely; a shared trial-level factor and drift over the evening both remain possible.

**What follows for the project.** A notes score from one trial can shift by about 4 pp with nothing changed. Experiment comparisons should pool notes runs across trials or run both arms in the same trial; experiment 6's paired gain of +3.2 pp should not be read as a CLI improvement.

**How the answer changed.** The lead first concluded "run-to-run variation" from a comparison of trial means and a same-hours comparison. The independent reviewer objected (`obj-2q1`, material): the same-hours comparison mixed families, a paired run-level test gives z −3.18, and two observations claimed more than their quoted line. Two more review rounds tightened the statement, support and caveats. Without the review the case would have closed with a wrong answer, and the lead had already told the owner that wrong answer. The tool's review and objection records made the correction traceable.

## Effort

The lead's part took about 15 minutes of wall clock from `start` to `case close`; the reviewer's three passes took about 8.5 minutes. The lead made about 20 writes, of which 5 were refused and 1 needed a hand-written JSON transaction (question.resolve; `question resolve` was merged later the same night, ac3ca4e3). The reviewer needed 1 hand-written JSON transaction (objection.resolve). The friction log below is in the order things happened; clock times in the working log were approximate and are left out.

## Friction, investigator

1. **A refused batch said "Nothing was written" when it had written four sources.** Only two observation lines were bad, but the receipt said "Nothing was written. Fix the lines named here and resend only them." Its `source add` lines had already committed as their own transactions. Resending as told was refused again: "evidence/plan-diff.txt has the same bytes as src-3ad ... nothing was added". Recovering needed `source list` and rewriting the labels as IDs. **New: bn-b1ei.**
2. **An observation cannot cite two separate line ranges.** `--lines 1 --lines 7` is refused ("cannot be used multiple times"). A before/after comparison from lines 1 and 7 of a summary had to become two observations, or quote seven lines. Comparisons are the core of an investigation. **New: bn-uoo5.**
3. **`s2: source add A B C D` refused** because one label names one source. The repair is clear; minor.
4. **After the conclusion, nothing pointed at the finish.** Every receipt ended "Another batch when more evidence arrives". Covered by bn-2p6n (next finishing rules) and bn-2oq3 (teach the finish).
5. **The conclusion could not name the rivals it rules out.** The report says "Alternatives addressed: none listed" with four rejected hypotheses in the case. Covered by bn-1amh.
6. **A rejected hypothesis could not be reopened** when the assessment that rejected it was retracted: `hypothesis dispose --lifecycle active` → "Choose an attributed transition from a live hypothesis." The message does not say rejection is final or what to do. The workaround, a restated hypothesis, leaves a wrongly rejected record in the case. **New: bn-2bwy.**
7. **Answering an objection locks out validation.** The reviewer's supporting review used `--answers obj-2q1`, but the objection stayed open. Closing it needed a hand-written objection.resolve transaction (there is no `objection resolve`). Resolving it marked the answering review `needs_review` (trigger `membership_changed`, rule `open_objections`), so `conclusion validate --review` refused: "Obtain a current review against this claim and its scoped membership." Every review round therefore costs two reviews. **New: bn-2zzv.**
8. **`next` after the objection** led with a stale read set on the reviewer's earlier objecting review, which the later review superseded in substance; there is no way to mark a review superseded. Its second item was a stall warning ("4 transactions ... followed by no recorded consequence") about the reviewer's evidence. Its third suggested `assessment.supersede`, which has no noun command. **New: bn-1m4q; the supersede command is on bn-2zzv.**
9. **`retrospective record` takes no label** in a batch, so it could not run with `case close --retrospective-ref @r1`. Covered by bn-1ane.
10. **The case read `closed / needs_review` right after a clean close.** Covered by bn-2lrc (same as the pool-case repro).
11. **Positive.** Labels from earlier batches (`@h2`, `@c1`, `@o5`) worked in later batches, so disposing rivals and requesting review took one batch with no ID lookups. A partly refused batch wrote the good lines and named the bad one. The retrospective draft's process digest listed exactly the steps that went wrong (retracted observations and assessments, rejected hypotheses, stale reviews), which made the retrospective quick and honest.

## Friction, reviewer (fresh agent, CLI help only)

12. **Titles and statements are cut mid-word** in `brief`, `explain`, `show` and the exported report ("...the size of the drop is w"), and the summary joins statement and scope with no separator. In the report the conclusion's *statement* is cut, not only its title. **New: bn-h778.**
13. **`review submit` warns "does not declare context work_kind, prior_involvement, read_other_reviews"** on every review and offers no flag to declare them. Already on bn-1ane.
14. **`batch --dry-run` cannot hold a `source add` line**, and a dry-run receipt shows the case state before the batch and different record IDs from the commit, so labels planned from a dry run mislead. **New: bn-28yx.**
15. **Receipt counts are wrong after retractions**: "25 observations (25 valid)" counted two retracted observations as valid; the assessment count left out retracted ones. **bn-28yx.**
16. **`review submit --examined` refuses hypotheses**, although reading the rivals is a core part of a review, and the help does not say which kinds it takes. **New: bn-1m4q.**
17. **`show CONCL` lists "Reviews: 3"** without saying which are current; `show --depth full` omitted 8 evidence items with no command to list them. **bn-1m4q.**
18. **`explain` nested two sources under a third source's artifact** and omitted 2 nodes "for budget". **New: bn-2n7y.**
19. **`source add` outside the import roots** suggested re-running `init --import-root`, a workspace-config change a reviewer should not make. Minor; on bn-28yx.
20. **`show` prints `selector.type whole`** for a quote taken with `--lines`. Covered by bn-1sob.
21. **Validity defaults to valid whenever the quote matches**, also when the statement claims more than the quoted line (obs-17l, obs-33r). This is the trade-off ADR 0027 accepted; the reviewer caught both overclaims, but nothing in the tool would have. Recorded here; no bone until the traceability measure (bn-6yda) shows how often it happens in agent runs.

## The report as a thing to hand the owner

`export --kind case-report` wrote 457 lines (380 non-blank). The conclusion is on line 376. Its statement is cut mid-word; its twelve evidence items are titles and IDs with `selector whole on art-...`, and the quotes they rest on are 320 lines earlier; "Alternatives addressed: none listed" and "What would invalidate it: not recorded" although four rivals were rejected with evidence and the caveats say what remains open; parentheses are escaped as `\(`. The reviewer caveats and the objection history are there, which is good. The owner could not read this report to see the evidence for the answer; this note's "Answer" paragraph is what the report should have said. That is the goal of the report bones under bn-2ebe; this case should be one of their samples once bn-1amh lets it name its rivals.

## What this says about the tool

The record-keeping held up under a real correction: the overclaim, the objection, the retractions and the final answer are all traceable, and the reviewer could work from help alone. The cost was in finishing and reviewing, not recording: 5 of the investigator's 20 writes were refused, every review round needed two reviews because of the objection trap, two steps needed raw JSON, and the report does not show the evidence. That matches the reality check of 2026-12-01 and the order of goal bn-3n92.
