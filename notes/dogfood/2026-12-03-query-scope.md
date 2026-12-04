# Dogfood: why does Haiku find fewer records than Luna with `--under`? (bn-2tb7)

This note records the third real investigation run in `investigation` for goal bn-3n92 (finish and report). It is the first one opened on a question whose answer was not yet known when the case was opened: the hypotheses and their falsifiers were recorded before the experiment that tested them. The earlier runs are `2026-12-02-notes-drop.md` (bn-27ew) and `2026-12-03-pkg-cost.md` (bn-3udq).

## The case

| | |
| --- | --- |
| Question | Why does Haiku answer fewer of the six text questions than Luna when `--under` scoping is available (16/24 against 20/24 in part 7), and do the root-title (bn-1hna) and cited-by row (bn-1611) fixes close the gap? |
| Binary | release build of main 94a90e77 at the start; 19a8f5a1 from the conclusion on, for `--keeps-open` (bn-39v3). Both frozen beside the case |
| Workspace | `~/.local/share/investigation-dogfood/query-scope/casework` (mode 0700, outside the repository); the part 5–8 tables, failure notes, transcripts, guides and harness scripts beside it |
| Actors | `agent:investigation-dev` (the lead, investigator); an independent reviewer (`agent:reviewer`, a Sonnet session with fresh context) |
| Outcome | `case-28a` closed, answered; conclusion `concl-3ir` at revision 7, validated on review `rev-2sv` |
| Size | 5 sources, 19 observations, 4 hypotheses, 12 assessments, 1 conclusion, 3 reviews, 1 objection, 1 retrospective |

**Answer.** Haiku misses the remaining text questions when it finds records by the question's wording: in 7 of its 8 part-8 misses it answered from a search hit or a grep-filtered list, or found nothing that way, while the target is written in other words. The part-8 Haiku–Luna difference (16 against 17 of 24) is within the one observed run-to-run swing (Luna 20 to 17). Grep-friendly cited-by rows fixed the citing question (8 of 8). Whether copying the guide's example scope root costs Haiku points is untested: Haiku's first scoped command carried a `2>/dev/null` redirect that the harness refused, so the new root title never printed.

**What follows for the project.** Scope and paging (bn-1u83, bn-34a9, bn-3skh, bn-1o6o, bn-1hna, bn-1611) removed the decoy and reverse-link failures. What is left is finding a record whose text uses other words than the question; none of these reads addresses it.

## How the answer changed

| Revision | Statement in short | What changed it |
| --- | --- | --- |
| before the case | "Copying the example root is Haiku's main failure" (my report to the owner after part 7) | Recording part 7 showed Haiku right in 9 of 12 sessions on a wrong root and 7 of 12 on the right one (obs-9hv) |
| 1 | Haiku filters by the question wording; "the gap is not the scope root"; "the fixes do not close the gap" | Review rev-2qx objected (obj-ay6): the filtering claim covered 3 of 8 misses, the root was untested, and 16 against 17 is inside the case's own noise caveat |
| 3 | 7 of 8 misses come from finding by wording; the difference is within run-to-run spread; the root is untested | Review rev-1ob supported it with three smaller defects: "within the spread" did not hold for part 7's gap of 4, obs-38j overstated its source, and two assessments still argued dropped positions |
| 4–5 | Part 8 within the one observed swing, part 7 just above it; obs-38j corrected, assess-ue8 superseded, assess-3id retracted; support re-pinned | Review rev-2sv supported it with no defect |

The review route earned its place again: both the case and the first conclusion would have reported a cause the evidence did not carry.

## Friction

| ID | What happened | Disposition |
| --- | --- | --- |
| Q1 | A batch without `--actor` was attributed to `investigation-dev` from `AGENT`, not the `agent:investigation-dev` recorded at `start`, with a clear warning. | Known (pkg-cost D1, bn-2wct). |
| Q2 | Each source added three artifacts with the same digest. | Known (bn-2elb). |
| Q3 | `conclusion amend` after an observation correction kept the support pin at the old revision without saying so; the reviewer's `review submit` was then refused with `REVISION_CONFLICT`, and nothing named the re-amend that fixes it. After an amend, `validate` on an existing review also needed `request-review` again. | bn-1ut7 (taken by the finish-and-report lead). |
| Q4 | The report's review history names records by ordinal ("Observation 15", "Review 2"); reasoning from part-7 evidence reads as current beside part 8; a ruled-out rival quotes a 38-line span whole. | bn-10oy, linked to bn-2wvk and bn-1fr8. |
| Q5 | The scoped search header runs on ("restricted material excluded under q-iz8 title …"); `review submit --examined` refuses an objection ID, and the refusal does not point at `--answers`. | bn-32cp. |
| Q6 | The author could resolve the reviewer's objection; `review submit --answers` (bn-2zzv) is the reviewer's route, which neither of us found from the help. | Folded into bn-32cp. |
| Q7 | The case reads `closed / needs_review` right after close. | Known from the bn-3n92 repro. |
| + | `next` laid out the whole finishing path at each stage; the amend warning that an edit makes the supporting review stale was exact; `--keeps-open` and `--rules-out` rendered the rivals with their reasons. | — |

## Limitations

- **Small samples.** 4 repetitions per question, correlated; each Haiku conclusion rests on 8 misses in one run.
- **One investigator, who also designed the reads under test.** The lead built `--under` and wrote the hypotheses about it.
- **One reviewer, three rounds.** The same reviewer session reviewed every revision, so later rounds were not independent of the first.
- **Synthetic case.** The 3,060-record test case is padded from donor trials; it has no real long-running history.
