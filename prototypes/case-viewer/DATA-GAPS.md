# Data gaps found while building the case viewer

These gaps were found against RC 0.1.0-2c599aff (sha256 f2e89133...) on a copy of
the human-gate explanatory case, at journal sequence 67. Each one is something a
read-only human view needs but cannot get from the JSON output, or can get only
awkwardly. They are inputs for a real product feature, not bug reports.

## Finding the records

1. **No command lists every record in a case.** The viewer finds records by
   following every ID in `brief`, `next`, `frontier`, `blindspots` and
   `retrospective`, then every ID in each `show`. It also runs broad `search`
   queries ("the", "a", "of") as a second net. One assessment
   (`assess_…18a0`, which rules out the wind explanation) appears only in
   `explain` output, because `show` does not list the assessments that name a
   record. A note that nothing cites may not be found at all. A product view
   needs an enumeration, for example `show --all` or a case index.
2. **Notes are not discoverable.** Nothing tells the viewer which notes exist
   on a record. No note was recorded in this case, so this is untested. The
   owner's note was missing from the vault, and the same thing could happen
   here.

## Human titles

3. **Many records have no human title.** For runs, measurement observations and
   inquiries, `title` is "run run_…", "obs obs_…" or "inq inq_…". The viewer
   builds a title from `intent.intent`, `value`, `unit` and the run's intent,
   and from `purpose`. For artifacts, `title` is the MIME type. The viewer uses
   the source identity instead.
4. **`summary` of a quoted observation joins the statement and the quote with
   no separator**, for example "...the watering window. battery critical,
   shutting down".

## Evidence path

5. **Excerpts for measurement observations need one extra command for each
   observation.** `brief` citations cover quoted observations only. To show
   the bytes of a selector, the viewer runs `evidence read --selector-file -`
   once for each selector.
6. **There are no line numbers for byte-range selectors without a quote.** The
   viewer cannot say "line 21" for the gusty-night reading, but it can for
   quoted rows.
7. **CSV excerpts have no column names.** The viewer reads the first lines of
   the file and skips `#` comments to find the header row. The product could
   return the header with the excerpt.
8. **Caveats are free text and do not link to the evidence they rest on.** The
   viewer can link the contradiction observation to the conclusion's caveat
   section, but it cannot link it to the specific caveat ("17 October logged
   1.6 mm…").
9. **A conclusion does not link to the question it answers.** The main
   question is still "open" while the conclusion is "validated". The viewer
   can only point out this mismatch.
10. **Rejected records do not name what replaced them.** The rejected wind
    conclusion has `successor_ref: null`, and rejected hypotheses have no
    successor. The viewer points to the current conclusion and to the live
    rival hypothesis, and labels both links as derived.
11. **A run does not list its observations.** Observations point to runs
    through `run_ref`. Observations of blocked or failed runs (camera log, club
    reply) have no `run_ref`. The viewer links them by the file the run
    attached, and only when exactly one run attached that file.

## Kinds of result

12. **There is no single "kind of result" for a test.** The viewer derives
    valid positive, valid negative, invalid, failed, blocked and other. It uses
    `execution_status`, `evidence_validity`, the measurement validity of the
    run's observations, coverage cells (only cells that cite the run directly)
    and the relations of assessments that cite the result. A shielded night
    that logged 0.0 mm becomes "positive" because an assessment cites it in
    support. This placement is defensible, but a person may not expect it. The
    product should state the result kind and its basis.
13. **An invalid observation still has status "active".** `effective_status`
    is "active" and `validity` is "invalid". People read "active" as "in use".

## Synopses

14. **The synopses of a case are not listed together.** `brief` gives counts
    (1 current, 1 stale) and one `show` argv. The viewer collects synopses from
    `authored_synopsis` on each record and from annotations with
    `role: synopsis`.
15. **A stale synopsis says that its subject changed, but not what changed.**
    The viewer runs `show --at <old revision>` and compares the fields itself.

## Retrospective lessons

16. **Lessons have no supported or speculative label.** The only label is
    `review_status: proposed_unreviewed`. The viewer derives "rests on valid
    tests" or "rests on unavailable or unverified sources" from the status of
    each cited record. One lesson cites a valid observation that states "the
    run log is not available". Its own transfer limit says it is untested, but
    that text is free text.
17. **A retrospective's `recorded_at` does not give its order.** The current
    retrospective (`…1d5e`) was recorded 28 ms before the superseded one. Only
    `status` and `successor_ref` tell which is latest.

## Next steps

18. **`next` and `frontier` give no human sentence and no runnable command.**
    They give a rule ID, a reason that contains raw IDs, a `schema_argv`, an
    `inspect_argv` and a method card. The viewer writes a plain sentence for
    each rule it knows (5 rules). Any other rule falls back to the product's
    wording. To act, a person must read a schema and write a JSON file for
    `record --input`.
19. **There is no "defer" action for a blocked source.** No gap or run
    operation is named for deferral. The page points to `run.reconcile`, to
    record that the result stays unknown, and to `question.resolve`
    (deferred).
20. **The `case.blockers_unchanged` gap names its blockers only in the text of
    its reason.** The viewer extracts the IDs from the reason string. The
    `stall.journal_items` refs carry them too, but that structure is deep.

## Reviews

21. **"Latest blindspot challenge" needs the acceptance sequence from the record
    header.** No field marks a review as the latest of its kind.

## Identifiers

22. **Full IDs are too long to read or say aloud.** The prototype shows short
    handles in the style of terseid. With 64 records, 3 characters are enough
    (for example `run-1eh`). The RC does not accept handles, so every command
    still carries the full ID. A product feature needs handles that `show` and
    the other commands accept, and it needs a rule for when the length grows.

## The answer and how far to trust it

23. **Nothing says that a conclusion or decision was challenged.** The summary
    says "validated, then challenged twice". The viewer finds the reviews whose
    `subject_ref` is the answer, orders them by acceptance sequence, and counts
    a blindspot review with the verdict `gaps_identified` as a challenge. The
    record itself has no such state, so the page marks the sentence as derived.
    The decision's `challenges.accepted_over` is stated directly, and the page
    shows it as stated.
24. **Explanatory and evaluative cases put the answer in different shapes.** The
    brief's `material_caveat` is a sentence (`value`) in one and a reason with
    `conditions` that name criteria in the other. A conclusion has no
    `question_ref`; a decision has one. The viewer handles both shapes, but a
    product field that names "the current answer and its caveat" for either
    kind of case would remove the branching.

## Wording and order for people

25. **Gaps have no short human title.** A gap has a rule ID and a long `reason`
    sentence that quotes full record titles. For list rows, the viewer builds a
    short imperative heading from the rule and its subjects, for example
    "Settle the failed test “Film the gauge through the 02:00-02:40 window”".
    `gap_heading()` holds the wording for each gap rule, and any other rule
    falls back to the long sentence. The `case.blockers_unchanged` heading
    ("Stalled: 2 blockers unchanged for 9+ steps") comes from
    `stall.journal_items`: the blockers are their refs, and the step count is
    the smallest `transactions_since:N` in their `fact` strings. The count is
    parsed from a string, not read from a field.
26. **Options record no chosen or not-chosen state.** Every option in the
    evaluative case is `eligible`, including the chosen one. The viewer labels
    the option named by the decision's `choice.option_ref` as Chosen and the
    other `compared_alternatives` as Not chosen, and marks both labels as
    derived.
27. **Step numbers are the only usable order.** Records have `recorded_at`,
    but in these cases every review was recorded within the same second, so a
    time to the minute cannot tell them apart. When the times differ, the
    viewer shows them. When they do not, it shows order only (1st, 2nd,
    latest) and says that all the reviews share one time. The step number
    stays in each record's "ID and commands" disclosure.
28. **Tests have no short name.** A short name for a test ("the trail camera
    test") comes from the free-text `environment` field: the first segment,
    cut before a qualifier, without model codes. When tests share a place,
    the viewer adds a day found in the text. A product field such as
    `instrument` or `short_label` would make this reliable.
29. **Nothing says what a piece of evidence is used for.** The Evidence list
    groups observations by the records that cite them, through backlinks
    over every record body. A product view that lists the citing records by
    role would remove the crawl.
30. **The stop-or-defer moves have no plain titles.** `next` gives an
    `operation` and a `purpose` sentence for each move. The viewer adds its
    own plain wording for `decision.propose`, `question.resolve` and
    `case.pause`, and shows the product's sentence beside it.
31. **The reason a comparison is uncertain is not recorded.** The decision's
    `challenges.accepted_over.uncertain_comparisons` lists 9 of the 13
    comparisons. Neither the list nor the comparisons say why. In this dump
    the list matches one rule exactly: the outcome is `unknown`, or there is
    no evidence, or a cited reading's `observation_validity.basis` is
    `recorded` and not `assessed`. The viewer states that rule as inferred.
    A reason field on each entry would make the tooltip the product's own.
32. **Assessments are too sparse for an explanation grid.** In the
    explanatory case, 5 assessments cover 4 explanations, and each weighs
    its own set of readings. An explanation × evidence grid would fill 13 of
    44 cells. The grid needs assessments that each weigh one piece of
    evidence against every live explanation, or `rival_expectations` stated
    as a relation.
33. **Criteria and options have no short label.** A criterion's `name` holds
    its threshold and conditions ("Peak air temperature through a 4-hour
    power cut, door closed"), and an option's `description` is a full
    sentence. Neither fits a grid header, a gap heading or a summary list,
    and the criterion names contain commas, so a list of them is ambiguous.
    The viewer derives 2–3 word labels ("Power-cut temperature", "Lease
    reach-in cooler") with `grid_label()` and marks them as derived. A
    `label` field written by the author would be more reliable.
34. **A challenge has no status.** A blindspot review records its findings
    as free-text `gaps` and `gap_dispositions` ("accepted"). Nothing records
    whether a later record answered them, and no frontier gap points back
    to the review. The only onward link is a `novel_gaps` entry's question
    reference. The viewer says a challenge is "still open" when that
    question's disposition is open, and "since answered" when it is not. A
    challenge with no question can only read "not yet answered by a later
    review". The challenge's own gap statements, such as "Wind direction
    comes from one reading at 02:00", cannot be tracked at all.
