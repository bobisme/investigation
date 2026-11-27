# Round 7: comparison grid, Status key words, and five fixes

The base is the round-6 output, which is the live page. The screenshots are
`A7-*` and `E7-*` in the session scratchpad's `viewer/shots/`.

## 1. A comparison grid for decisions

`AppModel.matrix()` builds one grid, and `matrix()` in `app.js` draws it.

- **Layout.** Options are rows, with the chosen option first and marked
  Chosen. Criteria are columns, with hard criteria first and marked Hard
  criterion.
- **Cells.** Each cell shows a glyph and a word (Meets, Partly, Fails,
  Unknown) and links to its comparison. A pair with no comparison says "No
  comparison".
- **Uncertain cells** carry a "?" with a tooltip, which screen readers can
  read too. On the uncertain view, they are also outlined with a dashed line,
  a shape and not only a colour.
- **Where the grid appears:**
  - The decision's screen, in place of the "Comparisons it weighed" and
    "Uncertain comparisons" lists.
  - The Options section.
  - `#comparisons`: the target of the summary's comparison tally. The plain
    list is collapsed below the grid.
  - `#uncertain-comparisons`: the target of "9 uncertain comparisons". It is
    the same grid with the 9 cells outlined. The separate list is gone.
- **At 400 px, one card per option.** Each card lists every criterion, with
  "(hard)" after the hard ones, and the outcome on the right. I picked cards
  over a horizontal scroll. A five-column grid at 400 px would show about
  one and a half criteria at a time, so a reader could not see an option's
  whole row at once. A card shows the whole row and needs no sideways
  scrolling. On wide screens the grid also sits in its own scroll container,
  so the page never scrolls sideways.

### What makes a comparison "uncertain"

The product lists the uncertain comparisons in the decision's
`challenges.accepted_over.uncertain_comparisons`. It states no reason. In the
evaluative dump, all 13 comparisons follow one rule exactly. A comparison is
uncertain when:
- its outcome is `unknown`; or
- it cites no evidence; or
- a reading it cites has `observation_validity.basis` of `recorded` and not
  `assessed`, that is, its measurement was never assessed.

The four comparisons that are not uncertain all cite assessed readings. The
tooltip says that the product lists the comparison, says which of the three
conditions applies (marked "inferred by this viewer"), and quotes the
comparison's own `uncertainty` note. The Status key has an Uncertain entry
that says the same.

## 2. A grid for explanatory cases: skipped

The explanatory dump has 5 assessments across 4 explanations:
- 3 on the spray explanation;
- 1 each on the wind and dew explanations;
- none on the post-repair explanation.

Each assessment weighs its own set of readings, 11 readings in all.
- A grid of explanations against those readings has 44 cells, and 13 of them
  would be filled.
- A grid of explanations against assessments has 20 cells, and 5 of them
  would be filled.

Either grid would be mostly empty, and one row would be blank, so I did not
build one. The assessments' `rival_expectations` (more, less or equally
expected) would fill more cells. They are a different measure from
Supports, Contradicts or Inconclusive, though, and mixing the two in one grid
would mislead. The explanation screens still list their assessments.

## 3. Status key words

"Words used here and in the product" now comes from `WORDS` in
`generate.py`, filtered to the kinds the case has.
- The explanatory case shows Test, Plan, Explanation, Conclusion, Step, Note
  and Synopsis.
- The evaluative case shows Test, Decision, Option, Criterion, Comparison,
  Assumption, Step, Note and Synopsis.

Each row of a decision word says what it means.

## 4. Self-critique: the five most important problems, and the fixes

1. **Rows repeated their group's status.** On Tests and Gaps, every row under
   "Valid positive" also carried a "Valid positive" pill. Each row ended in a
   pill that said nothing new, so the one status that mattered (a different
   one) did not stand out. A row now hides its badge when the badge is the
   same as its group's heading.
2. **Product field names leaked into "Where this is used".** Readers saw
   "Decision: refers to it (acceptance challenges.uncertain comparisons)",
   and one decision could appear three times in a row. This was the most
   jargon on any screen, and it sat at the end of every option, criterion,
   comparison and assumption screen. Seventeen fields, most of them from evaluative records, now have plain
   phrases, such as "rests on this assumption", "chose this option" and "was
   accepted although this is uncertain". Each citing record appears once,
   with its roles joined. An unknown field now reads "refers to it", without
   the field path.
3. **The rail took four rows on narrow screens.** At 400 px the section pills
   wrapped into four rows, about 150 px, above every page, so a record's
   title started a third of the way down the screen. The rail is now one row
   that scrolls sideways inside itself, and the current section is scrolled
   into view.
4. **Hard conditions and their criteria were two lists.** A decision showed
   the two conditions as bullets, then the two criteria in a separate list.
   The reader had to pair them by position. Now each criterion row carries
   its condition sentence above it, in normal text and not as a small
   uppercase label.
5. **"Details (1)" hid a single field.** A disclosure that holds one field
   costs a click and saves no space. Short fields now fold only when there
   are two or more of them. A single short field shows in place.

## Docs

`DATA-GAPS.md` gains:
- 31: the reason a comparison is uncertain is not recorded;
- 32: assessments do not fill an explanation grid.
