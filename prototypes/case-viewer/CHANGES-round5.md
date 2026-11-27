# Round 5: seven refinements for both cases

The base is my round-4 output. I could not compare it with the live published
page, so any edits the owner made to that page since round 4 are not in this
round.

The same generator builds both pages: `variant-a.html` (explanatory) and
`evaluative-a.html`. The screenshots are `A5-*` and `E5-*`.

1. **Short headings for open items.** Each gap now has a short imperative
   heading, built by `gap_heading()` from its rule and subjects. The heading
   is the gap's title in the summary's open list, in the Gaps section and at
   the top of the gap's own screen. The long sentence is still on the gap's
   screen, under "What it means". Headings are written for all nine rules in
   the two cases:
   - `run.outcome_incomplete_or_unknown`:
     - failed: "Settle the failed test …"
     - blocked: "… , or defer it"
   - `hypothesis.no_assessment`
   - `inquiry.confirmatory_plan_unfrozen`
   - `observation.invalid_or_missing_source_match`
   - `case.blockers_unchanged`
   - `decision.accepted_with_unresolved_hard_cell`
   - `decision.hard_criterion_cell_unknown`
   - `decision.option_criterion_cell_missing`
   - `review.stale_read_set`

   Any other rule falls back to the long sentence. Each record name in a
   heading is its title, cut at the first qualifier (for, from, before, on,
   during, or a comma) after three words, and to nine words at most.
2. **Stalled blockers.** The gap is one line: "Stalled: N blockers unchanged
   for M+ steps". N is the number of blockers in the gap's
   `stall.journal_items`. M is the smallest `transactions_since` among them.
   Its tag is Stalled. Under the heading, each blocker is a link. A blocker
   that is already listed above links to that item ("item 2 above") instead
   of repeating its text. The gap's screen shows the product's status and
   lists the blockers.
3. **No double "But:".** The caveat sentence stays in the card. Below it is
   one short link:
   - For a conclusion, "See the contradicting reading →" opens the
     contradicting observation.
   - For a decision, "See the 2 conditions →" opens the decision, whose
     screen lists the hard conditions.
4. **Quieter badges.**
   - Badges are now sentence case in the body face, at a smaller size and
     lighter weight, with a fainter border.
   - Only the answer's status in the card keeps the stronger uppercase
     mono style.
   - Every badge keeps its glyph and its word.
   - Each open item shows one status. A blocked or failed test shows its own
     Failed or Blocked; the gap's status is on the gap's screen.
   - The "also blocked" items show the record's own status.
5. **Chosen and Not chosen.**
   - On the decision's screen, the chosen option is listed under "Chosen"
     with a Chosen badge, and the other compared options under "Not chosen".
     Both are marked derived, because they come from the decision's choice
     reference.
   - The summary's "Set aside" says "Earlier decision (replaced): …" for the
     superseded decision, and "Options not chosen (2): …" with a derived
     marker.
   - Each option's own screen still shows the product's status, Eligible.
6. **No step numbers for people.**
   - The review list shows the recorded time when it tells the reviews
     apart. In both cases every review was recorded in the same minute, so
     the list shows order (1st, 2nd, latest) and one line, "All recorded
     26 Nov 2026, 18:34 UTC".
   - The footer says "As recorded on <the latest recorded_at>".
   - Each record's "ID and commands" disclosure now says at which step it was
     accepted and its full recorded time.
   - The About screen keeps the snapshot step with the head hash, because it
     lists technical details.
7. **The unlinked-question note** is at the bottom of the summary, under
   "Notes on this record". It shows only when there is something to note.

`DATA-GAPS.md` gains gaps 25 (no short gap title), 26 (no chosen or
not-chosen state on options) and 27 (the step number is the only usable
order).

Not changed: retrospective titles still name a step ("Retrospective written
at step N"), and so does the round-1 `page` variant.
