# Why Haiku finds fewer records than Luna with `--under`

**Final.** Case `case-28a`, closed 2026-12-03. Answer `concl-3ir`, validated by a review in a separate session (`rev-2sv`) after one objection and two corrections. Full case: `case/index.html`.

## Summary

Haiku misses a record when the record uses other words than the question. Haiku looks for records with the question's own words: it searches with them, or it filters a list with them. In 7 of its 8 wrong answers, this led it to a wrong record or to none.

We tested two fixes. They did not close the gap, and the gap that is left may be noise:

- The gap is now 1 question in 24 (Haiku 16, Luna 17). With nothing changed, Luna itself moved from 20 to 17 between two runs. That is the only repeat we have.
- The cited-by fix worked. The question about citing records went from 5 of 8 to 8 of 8 right.
- Whether the root-title fix helps was not tested.

**What to do:** the next gain is in finding a record that uses other words than the question. None of the scope or paging changes do that.

## Findings

### 1. Haiku looks for records with the question's words, and misses records written in other words

Of the 8 wrong Haiku answers, 3 took a decoy that a search with the question's words found, 2 took another search hit, 2 filtered the right list with the question's words and lost the target, and 1 gave no answer (`obs-qu9`). One session shows the pattern:

`evidence/failures-part8.txt` line 5 (`obs-qu9`):
```text
haiku q14 rep0: "NONE FOUND". Scoped `--under q-1od | grep identical|overnight|...` first (wrong thread), reached q-iz8 at command 4 and grepped it twice with the question's words (identical|overnight|different|scores|previous|same window); obs-12s says "same hours ... still differ".
```

Every wrong Haiku session that reached the right list filtered it this way (`obs-1v6`).

### 2. The gap that is left is within the noise between runs

Before the fixes, Haiku was right in 16 of 24 sessions and Luna in 20 (`obs-2i5`). After them, Haiku was right in 16 and Luna in 17 (`obs-2se`). Nothing changed on Luna's path between the two runs, so its swing of 3 is noise. The gap of 1 is inside that swing; the earlier gap of 4 is just above it. This rests on one observed swing: Haiku had no repeat run, so its own spread is not known. The two models also miss different questions (Haiku first, Luna second):

`evidence/tables-part8.txt` lines 13–15 (`obs-lxl`):
```text
| q13 | 0/4 | 4/4 |
| q14 | 1/4 | 2/4 |
| q15 | 3/4 | 0/4 |
```

### 3. The cited-by fix worked; the root-title fix was not tested

Each row under "cited by" now starts with those words, so a `grep` for them keeps the citing records. All 6 commands that did this kept them, and all 6 sessions were right (`obs-2ok`). The citing question went from 5 of 8 to 8 of 8 right (`assess-c88`). This confirms that `grep` had dropped the rows (`hyp-1jr`).

The root title shows an agent which question it scoped. Three wrong Haiku q13 sessions never scoped the right question, and two of them first sent a scoped command with a redirect that the test harness refuses (`obs-38j`). The test did not show whether the title helps.

## What else we considered

- **The 6-reply limit stops Haiku before it finishes a three-step chain (`hyp-1eb`).** Ruled out by this answer. One of the four wrong Haiku sessions on that question stopped with a reply left (`obs-3aw`). In the second run, Haiku had the whole chain in view, and the Luna sessions that missed it stopped with replies left (`obs-1ad`).
- **Copying the guide's example root sends Haiku into the wrong thread (`hyp-2pw`).** Left open. The fix for it was not tested (finding 3). Earlier, Haiku was right in 9 of 12 sessions on another root and in 7 of 12 on the right one (`obs-9hv`), so the root alone does not explain the misses.

## How the answer changed

- **First version.** It said that the scope root was not the cause and that the fixes did not close the gap. A review objected (`obj-ay6`). The filtering claim covered 3 of the 8 misses, the root was not tested, and a gap of 1 is inside the case's own noise.
- **Second version.** It counted 7 of 8 misses and called the root untested. A second review supported it but found three smaller faults (`rev-1ob`). "Within the noise" did not hold for the earlier gap of 4, `obs-38j` said more than its source, and two assessments still argued positions the answer had dropped.
- **This version.** The faults are corrected. A third review supported it and found no fault (`rev-2sv`). The same reviewer did all three reviews.

## Limits

- Each question ran 4 times, and the runs are not independent. Luna moved from 20 to 17 of 24 with nothing changed, so differences of about 3 are noise.
- The grader counts any extra record ID in an answer as wrong. No answer was graded again by hand.
- Two of Luna's q14 misses came from the harness's 4,096-byte output limit, which cut the list before the target (`obs-3g0`).
- `hyp-2x1` names only filtering inside the right list. The finding is wider: search hits outside it count too.
- The investigator also built `--under`.

## What would change this

- A run in which Haiku reads the scoped list without a word filter and still misses the targets.
- Sessions that `grep` for "cited by" and still lose the citing records, now that every row starts with those words.

---
Terms: *Haiku* and *Luna* are the two agent models under test (Claude Haiku, gpt-6-luna). *q13* to *q16* are four of the six test questions; each ran 4 times per model. *Run* is one pass of all questions: the first run is "part 7" and the second, after the fixes, "part 8" in the case. *`--under ROOT`* lists only the records in one question's thread. *Root title* is the line that names that question.
