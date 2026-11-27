# Round 6: summary polish, section lists and record screens

The base is the round-5 output, which is the live page. The same generator
builds both cases. The screenshots are in the session scratchpad's
`viewer/shots/`:

- `A6-` and `E6-` summary and detail shots: the standard 16.
- `A6-list-*` and `E6-list-*`: every rail section, at 1280 px, light.
- `A6-rec-*` and `E6-rec-*`: one record of every kind, at 1280 px, light.

## A. Summary

1. **No visible "Summary" heading.** The page opens with THE ANSWER. The h2
   is still there for screen readers and for focus after navigation (class
   `sr`).
2. **Shorter open-item headings.** A heading no longer quotes a full record
   title.
   - **Tests** get a short noun phrase from their `environment` field, which
     says where the test ran or with what. The first comma segment is kept,
     cut before "on", "by", "for", "at" or "in", and words with digits (model
     codes) are dropped. Examples: "the trail camera test", "the bowling club
     sprinkler controller test", "the manual plastic gauge reading". When
     several tests share a place, the day is added ("the St Brigid's cold
     room test on 10 November"). When the day does not tell them apart
     either, the heading falls back to the first five words of the title
     with an ellipsis.
   - **Other records** use the first four or five words of their title.
   - Every heading at 1280 px is 78 characters or fewer, and fits on one line
     in the screenshots.
   - **The gap's screen** shows the full title as a subtitle under the
     heading. It also has a "Short name" block, marked derived, that says
     what each short name stands for and where it came from.
3. **Stop or defer** has the short heading "Or stop here, or defer" and its
   own screen (`#stop-or-defer`). That screen shows:
   - why the product offers it;
   - the three moves in plain words, each with the product's own wording
     quoted;
   - the schema command for each move, in "ID and commands".
4. **Every count is a link.**
   - Each tally badge goes to its list: tests go to Tests, and comparisons
     go to a new Comparisons list grouped by outcome.
   - "Rival explanations ruled out (2)", "Options not chosen (2)" and the
     other set-aside labels go to their section.
   - "9 uncertain comparisons" goes to a new Uncertain comparisons list, the
     comparisons named in the decision's `challenges.accepted_over`.
   - "2 hard criteria met only on conditions" goes to the decision.
   - The note about open questions goes to the questions.
5. **Reviews of a replaced decision** are no longer repeated on every line.
   - The list starts "This decision:", with ordinals counted within that
     group (1st, latest).
   - Below that, a collapsed "Earlier decision (replaced): 2 reviews" names
     the earlier decision once.
   - The "Validated, then challenged" sentence still covers only the current
     answer.

## B. Section lists

Rules for every section:
- **One status per row:** a row shows its first badge only. A conclusion
  shows Validated and no longer also shows Current.
- **Short rows:** at 900 px and wider, a row title stays on one line and ends
  in an ellipsis. Hovering shows the full title. Narrow screens still wrap.
- **Spacing:** groups are further apart (34 px) and their headings sit closer
  to their rows.
- **Intro:** each section has one plain sentence saying what it is for. When
  the grouping is derived, the marker sits in that sentence instead of a
  second line.
- **History at the bottom, collapsed:**
  - rejected or superseded conclusions and decisions;
  - ruled-out explanations;
  - superseded retrospectives;
  - files under Sources;
  - resolved or deferred gaps;
  - reviews of replaced or rejected records, now in their own group under
    Reviews;
  - the 13 comparisons in Options, collapsed because the list is long.
- **Tests** lead with the kind-of-result groups. Plans and coverage plans
  come after them.
- **Evidence is grouped by what it is used for:** supports the current
  answer, recorded against it, used in comparisons or earlier decisions,
  weighed for or against an explanation or a set-aside answer, not used yet,
  and invalid. I tried grouping by test first. Most tests produce one
  reading, so the explanatory case had eight groups of one row each, and
  documents made up a ninth, catch-all group. Grouping by use gives at most
  six groups and says why each piece matters. Each group comes from the
  records that cite the piece, so it is marked derived.

## C. Record screens

- **Summary first.** After the title and status line, a lead panel shows the
  two or three fields a reader needs most (`LEAD` in `generate.py`). A rule
  separates it from the other fields.
  - Decision: Chosen, Hard conditions and Reversed if.
  - Test: why it is in its group, and what it produced.
  - Conclusion: the deciding test, what is against it, and the caveats.
  - Explanation: what would rule it out, and what supports it and what is
    against it.
  - Option: its role in the current decision (Chosen or Not chosen,
    derived), then how it compared on each criterion.
  - Criterion: how each option did.
  - Comparison: its basis, its option and its criterion.
  - Assumption: what happens if it is wrong, and why it is in doubt.
  - Review: what it is about and the gaps it found.
  - Gap: what it means, and whether it would change the answer.
- **Long lists collapse.** A list of more than six rows shows five, then
  "Show all N (M more)". For example, the decision's 13 comparisons and its 9
  uncertain comparisons.
- **Short fields fold.** A field with one short line (60 characters or
  fewer) goes into a "Details (N)" disclosure at the bottom.
- **Labels.** The label column is 12.5rem wide. Long labels are shorter now:
  - "Condition criteria"
  - "Reversed if"
  - "Uncertain comparisons"
  - "Computed concerns", which now has the confidence level as its first line

  No label is longer than 40 characters, so none wraps to three lines.
- **Retrospectives** are titled "What the case learned", or "(earlier
  version)" for a superseded one, instead of "Retrospective written at step
  64".
- **Options and criteria** no longer list their comparisons twice. The
  comparison list replaces those rows in "Where this is used".

## Not changed

- The Status key's "Words used here" table still assumes an explanatory case.
- The round-1 `page` variant does not have these changes.
