# Round 8: grid labels, lighter uncertain cells, Options badges, five fixes

The base is the round-7 output. The screenshots are `A8-*` and `E8-*` in the
session scratchpad's `viewer/shots/`. The grid set is `E8-grid-*` (1280 and
400 px, light and dark) and `E8-uncertain-*`. The Options list is below the
grid in `E8-grid-*` and `E8-list-explanations-1280-light.png`.

## 1. Short grid headers

`grid_label()` in `generate.py` derives a 2–3 word label from each title. It
works in the same way as `place_name()` and `short_name()`: it uses fixed
rules on the title and no lookup table.

- **Criterion.** The rule takes the first comma segment and splits it at the
  first preposition. The label is the context and the measure's head word,
  for example "Power-cut temperature" and "Busy-session temperature". After
  "per", the rule keeps the measure's last two words ("Handling time"). A
  one-word measure keeps its last phrase ("Open on distribution days"). A
  title of 3 words or fewer is kept as is ("Monthly cost").
- **Option.** The label is the verb and the last two words of its object,
  without articles or number words: "Keep upright fridges", "Lease reach-in
  cooler", "Share cold room".
- **Fallback.** If no rule applies, the label is the first three words.

Each header link has the full title as its `title` tooltip and as its
`aria-label`. A cell's tooltip gives the full criterion. The caption ends
"Header labels are shortened" with a derived tag. The decision screen no
longer shows a second derived tag on the grid heading. At 1280 px every
header fits on 2 lines or fewer, and a 2-line clamp guards longer titles.

## 2. Lighter uncertain cells

The 2 px dashed outline is gone. An uncertain cell now has a light warn-colour
tint: 7% everywhere, and 13% on the uncertain view. The "?" has a dotted
underline instead of a dashed box. On the uncertain view, the result word
also has a dotted underline. Without colour, the "?" and the underline still
mark the cell. The intro now says "The 9 shaded cells marked “?”" in place of
"outlined cells".

## 3. Options list: Chosen / Not chosen

An option's badge is now Chosen or Not chosen, as on the decision screen, and
the Options heading has the same derived tag. If the product's state for an
option rules it out (ineligible, rejected, ruled out, withdrawn, retracted,
superseded), the viewer shows that state instead. An option that no current
decision names keeps its own state. The option's screen keeps the product's
value in a new "Recorded status" line, so the recorded "Eligible" is still
visible.

## 4. Self-critique: five fixes

I looked at the summary, one detail screen, every section list and one record
of each kind for both cases. Most screens were at 1280 px in light theme. The
summary, the detail screen, the grid and the uncertain view were also at
400 px and in dark theme.

1. **Gap headings quoted cut-off titles.** "Settle “Peak air temperature
   through…” for “Lease a reconditioned commercial…”" appeared in the gap
   list and as open item 3 of the summary. `short_name()` now uses the grid
   label for criteria and options, so the heading reads "Settle power-cut
   temperature for the reach-in cooler". The gap's "Short name" note now
   says what the label comes from.
2. **The "accepted although" line ran full criterion names together.** Both
   criterion names contain commas, so "Peak air temperature through a 4-hour
   power cut, door closed, Open to pantry volunteers…" read as four items.
   The line now uses the short labels, with the full titles as tooltips and
   a derived tag.
3. **Two derived tags on the decision's grid.** The block heading and the
   caption both showed one. Now only the caption shows one.
4. **"Coverage cells it fills" was a dump of field names.** For example:
   "channel: camera, night: watering sw wind — attempted inconclusive". It now
   reads "Where it sits in the coverage plan: camera channel, watering sw
   wind night: attempted, inconclusive." The same change applies on every
   test screen.
5. **"2 question(s)".** The summary note now uses the right plural.

## What I skipped, and why

- **Set aside repeats St Brigid's.** It appears as the replaced decision and
  as an option that was not chosen. Both lines are true, and they show
  different things: the earlier decision chose it, and the current one did
  not. Merging them would hide one of the two.
- **"sw" in coverage cell names.** It is the product's own key value. Expanding
  abbreviations would need a word list, which the rules avoid.
- **"Stalled: N blockers unchanged for 6+ steps".** "Steps" is still product
  jargon. Changing it needs a decision on what a step is called across the
  whole viewer, which is more than a wording fix.
- **"Recheck the review “Read each audit finding against…”".** A review has
  no short name and no place field, so the title quote stays. The cause is
  close to gap 33.
- **The row-header shade at 400 px in light theme is close to the uncertain
  tint.** Only the uncertain cells have the "?" and the underline, so the
  shade alone does not carry the meaning. I did not add a new colour token.

## Checks

- Both pages were regenerated from the read-only dumps.
- A route smoke test rendered 196 views (every route of both cases). Each has
  a heading.
- `just check` passes.

## Docs

`DATA-GAPS.md` gains 33: criteria and options have no short label.
