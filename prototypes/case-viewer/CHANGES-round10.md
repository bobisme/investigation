# Round 10: four Summary follow-ups

The base is the round-9 output. The screenshots are `A10-*` and `E10-*` in
the session scratchpad's `viewer/shots/`:

- the summary at 1280 px light and dark, and at 400 px light;
- the trust list alone (`*-trust-*`);
- the Gaps screen, plus the decision or conclusions screen, to check the
  badge styles.

## 1. One place for the conditions

When a Conditions row exists, the decision card now says only "But 2
conditions are unresolved →".
- The link scrolls to the Conditions row and focuses it.
- The summary's URL stays `#summary`, because the hash names a screen, not
  a place on it.
- The row still carries the criterion names.
- If a case has conditions but no Conditions row, the card keeps the names
  (the model sets `but.toRow` only when the row exists).

I also checked the explanatory card's "But" (the 17 October reading). No trust row
repeats it. The new Reviews wording (item 4) concerns the same question, but
it links to it as "its question" and does not restate it.

## 2. Bars in their own column

I chose option (a). The trust list is now three columns:

| Column | Width | Holds |
| --- | --- | --- |
| Label | 128 px (was 150 px) | the row label |
| Text | the rest | the row text |
| Bar | 200 px | the bar, aligned to the first line |

- A row without a bar lets its text run into the bar column. Conditions,
  Assumption, Reviews and Set aside lose no width.
- The narrower label column still fits "Comparisons".
- At 1280 px, the evaluative Tests and Comparisons rows fit on one line.
  The explanatory Tests row has five kinds, so it wraps once, as before.
- Short links (counts, "9 uncertain →", "3 earlier") no longer break across
  lines.
- At 400 px the bar takes its own line under the text, up to 280 px wide.
- The coloured squares and counts stay in the text.

## 3. Sentence-case badges

The card's status badges ("Accepted on conditions", "Validated", "Current")
now use the same badge style as the rest of the page, at .86 rem to suit the
card heading. They no longer use uppercase monospace.

The base `.badge` rule now resets `text-transform`. Badges inside an
uppercase heading had inherited the old look. This fixes:
- the Gaps screen's group headings ("▶ READY TO DO" is now "▶ Ready to
  do");
- the synopsis block heading on record screens.

No other screen used the old style.

## 4. Is the challenge still open?

The dump records no status for a challenge (new gap 34). The only link
onward is a `novel_gaps` question reference. The Reviews row adds:

| What the latest challenge raised | Wording |
| --- | --- |
| an open question | "…found gaps, its question is still open", with "question" linked |
| an answered question | "…found gaps, since answered: its question" |
| no question | "…found gaps, not yet answered by a later review" (true because the row shows the latest review) |

In both cases the latest challenge raised one question, and both questions
are open:

- **Explanatory:** "What wet the gauge on 17 October…". An explanation was
  proposed for it, but the question is still recorded as open.
- **Evaluative:** "Does the reach-in hold 5 C through a 4-hour cut at 27 C
  ambient?"

No frontier gap points to either question, so the row links the question,
not a gap. The Reviews footnote says how this status is derived.

## Not done

- **Earlier challenges get no open or answered status.** The earlier
  explanatory challenge found "Wind direction comes from one reading at
  02:00" and raised no question. The row covers only the latest challenge,
  and the earlier ones sit behind "2 earlier".
- **"Since answered" by a later review.** A review does not record which
  earlier challenge it answers, so the viewer cannot say "since answered by
  X". It says "since answered" only from a question's disposition.

## Checks

- Both pages were regenerated, and variant B was checked too.
- The route smoke test rendered 305 views, and every view has a heading.
- `just check` passes.
- `DATA-GAPS.md` gains gap 34, so the count is now 34.
