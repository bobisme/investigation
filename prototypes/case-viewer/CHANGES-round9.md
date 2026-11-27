# Round 9: the Summary's visual structure

The base is the round-8 output. The screenshots are `A9-*` and `E9-*` in the
session scratchpad's `viewer/shots/`. The before and after crops of the trust
section are `*-trust-before-*` (round-8 pages) and `*-trust-after-*`, at
1280 px dark and light and at 400 px light.

## How far to trust it

The section was seven blocks, each with its own shape. It is now one list
with two columns: a 150 px label column, in the existing mono small caps,
and a content column. Each facet has one row, and concerns come first.

The model builds the rows (`AppModel.trust_rows()`) from whatever facets
the case has:

| Row | When it shows | Example (evaluative) |
| --- | --- | --- |
| Conditions | the answer was accepted over conditional hard criteria | Accepted although **2 hard criteria** are met only on conditions: **Power-cut temperature**, **Open on distribution days** |
| Objections | the answer was accepted over open objections | (none in either case) |
| Assumption(s) | the answer rests on assumptions | **1**, challenged: **The pantry store room stays…** |
| Reviews | the answer has reviews | Validated, then challenged: **Blindspot challenge** found gaps · **3 earlier** |
| Tests | the case has tests | bar + **5**: 1 valid positive · 2 valid negative · 1 failed · 1 blocked |
| Comparisons | the case has comparisons | bar + **13**: 7 meet · 1 partly · 2 fail · 3 unknown · **9 uncertain →** |
| Explanations | the case has explanations | (explanatory) bar + **4**: 2 proposed · 2 ruled out |
| Set aside | something was replaced, ruled out or not chosen | **Earlier decision** and **2 other options** |

The explanatory case gets Reviews, Tests, Explanations and Set aside from
the same code. It has no Conditions, Assumption or Comparisons row, because
its records have nothing for them.

Rules for the rows:

- **Links.** Only a noun or a count is a link (in bold in the table),
  never a whole sentence.
- **Derived rows.** A derived row carries a small numbered superscript.
  Focusing it shows the note. The notes are listed once under the list,
  as footnotes headed "Worked out by this viewer, not recorded by the
  product". The section no longer has any boxed "derived" tags.
- **Pills.** The section has none. Status words are plain text.
- **Bars.** A bar is 120 px wide and sits right after its counts, so the
  text starts at the same place in every row.
  - Its segments use the status tones of the pills.
  - Each count in the text has a matching swatch, and the text always
    gives the numbers, so the bar never carries meaning by colour alone.
  - A zero count is left out of both the bar and the text.
  - At 400 px the label stacks above the content, and the bar takes its
    own line, up to 280 px wide.
- **Reviews.** The row gives the summary sentence and the latest review of
  the current answer. All other reviews collapse to one "N earlier" link to
  the Reviews screen, which includes the reviews of the replaced decision.
- **Set aside.** The row is noun phrases only, with no record names, so St
  Brigid's no longer appears twice. A kind that has its own row is left
  out: when an Explanations row is shown, rival explanations are not
  repeated here.

## The rest of the summary

- **Decision card.** The border and the offset shadow are gone, and the
  card is one surface. When the caveat comes with criterion conditions,
  "But: Material conditions remain unresolved. See the 2 conditions →"
  becomes "But 2 conditions are unresolved: Power-cut temperature, Open on
  distribution days". The short names link to the criteria, with the full
  titles as tooltips. A contradiction caveat keeps its sentence, and only
  "the contradicting reading" is a link.
- **What is still open.** Ranked items, blocked items and the stop or defer
  row are now one list in one container. A neutral divider, "Not ranked by
  the product", stands before the unranked items. The amber "Also blocked"
  label is gone. The label count is the only link in the label.
- **Headings.** The group headings ("The answer", "How far to trust it",
  "What is still open") are a 1.5 rem serif in sentence case. The mono
  small-caps labels stay as the only uppercase text, so they read as one
  level below. A thin rule replaces the heavy ink rule between groups.
- **Notes and footer.** Both are smaller and muted. The note's boxed tag is
  now a superscript, and its sentence is plain text with one small
  "Questions →" link.

## Self-critique of the other summary-level screens

I looked at the Status key, Gaps, Reviews and Next steps screens of both
cases (`*-key-*`, `*-gaps-*`, `*-reviews-*`, `*-next-*`) and fixed three
things:

1. **Next steps disagreed with the summary.** The same two items showed
   "Needs action outside the case" on Next steps but Failed or Blocked on
   the summary. Next steps now shows the same status as the summary's open
   list.
2. **The Reviews audit was a wall of underlines.** Each finding ended in a
   full decision or criterion title as a link, for example "(material; on
   Lease a reconditioned commercial reach-in cooler from Polar Lease)". The
   audit now uses short names, with the full title as a tooltip.
   `grid_label()` now also shortens decisions, which are named like
   options.
3. **Tag noise on the Reviews list.** The first row carried a badge, an
   uppercase "LATEST BLINDSPOT CHALLENGE" tag and a handle. The list is
   already newest first and the badge says what the review found, so the
   tag is gone.

## Not done

- **No "Against it" row in the explanatory case.** Its concern is the
  contradicting reading, and the answer card already states it. A trust
  row would repeat it.
- **Some rows take two lines.** At 1280 px the Conditions row (evaluative)
  and the Tests row (explanatory, 5 kinds) wrap. Shortening "invalid
  measurement" or the condition names further would lose meaning.
- **The Assumption row's "1" link.** The row keeps the brief's "1,
  challenged:" form. It reads a little oddly for a single assumption.
- **Next steps' intro still has a boxed derived tag,** and the Gaps screen
  is unchanged. Moving every section intro to superscript marks is a
  viewer-wide change, not a summary one.

## Checks

- Both pages were regenerated from the read-only dumps.
- The route smoke test rendered 305 views (variants A of both cases, and B
  of the evaluative case). Every view has a heading.
- `just check` passes.
- `DATA-GAPS.md` is unchanged: there are still 33 gaps.
