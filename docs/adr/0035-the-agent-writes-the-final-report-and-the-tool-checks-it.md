# ADR 0035 – The agent writes the final report, the tool checks it against the case, and the full case ships beside it

Accepted with bn-1coz, 2026-12-03, by the lead under the owner's delegation. Changes plan §15.4 for the report a person reads first, and changes the role of ADR 0028's `case-report`. Keeps §16.1 and §16.3. [Samples](0035-samples/) · [Account](../../crates/investigation-view/src/account.rs) · [Thread index](../../crates/investigation-core/src/thread.rs) · [Citation rules today](../../scripts/grade-finish-report.py)

**Problem.** The owner asked for help so that an agent can prepare a final report in which "the evidence pointing to that conclusion must be clear". We read plan §15.4 ("reports render deterministically, no model call") as applying to that report. The report track (bn-2ebe) therefore built a renderer. ADR 0028 gave it an answer-first layout. At `case-report.v22`, the pkg-cost dogfood report (`case-2tz`, bn-3udq) is 245 lines, and its answer starts at line 9. The owner read it:

- "I'm impressed by how readable it is by being deterministically generated."
- "It's still hard for me to read, especially being unfamiliar with the specifics. It's *a lot* of data."
- "I imagined Investigation would help agents write reports with evidence instead of generating them."
- "I'm thinking about pentest reports I've read. The authors didn't just dump a ton of evidence in there. They structured it and put just enough evidence in there to make the points clear. I imagined an agent would do the same thing and we'd have the full `web` evidence as an artifact that people and agents could explore if they wanted more."

A renderer cannot choose. It cannot pick the two quotes that make a point and leave out the twenty that repeat it. It cannot write "we cannot tell" when that is the answer, or define a term for a reader who does not know the project. An agent can do all of that, but an agent can also say more than its evidence supports. The query-scope case (`case-28a`) shows this risk: its first answer said more than its evidence twice before review caught it. This ADR splits the work. The agent writes. The tool checks everything that can be checked without a model. A reviewer checks the rest. The full case goes beside the report.

**Decision.**

1. *Three parts.* The handover of a finished case is one directory:

   ```text
   REPORT_DIR/
     report.md      the report the agent wrote, as submitted (item 6)
     case/          export --kind web (item 8): index.html, one page per record, the sources,
                    and case-report.md, the generated record of the case (ADR 0028)
   ```

   `report.md` is what a person reads first. `case/` is for a reader who wants more: every record, quote and source, with the same IDs. The generated `case-report` becomes the *record companion*. It is complete, deterministic, and inside the bundle. It is no longer the thing a person reads first.

2. *The shape of a written report.* The agent instructions (v18) and `report draft` (item 5) give this shape. The check does not require headings:
   1. `# Title`: the question in plain words.
   2. The status line: "**Final.**" or "**Draft.**", the case ID, the close date when closed, each answer's conclusion ID, and the review that validated it.
   3. `## Summary`: the answer in one or two sentences, the two or three things the reader must know, then "**What to do:**".
   4. `## Findings`: one numbered heading per claim. Each finding has a short paragraph and only the quotes that make its point, usually one.
   5. `## What else we considered`: each rival explanation with its state and the evidence that decided it.
   6. `## How the answer changed`: only when a review objected or the answer was revised. Each version gets one line: what it said, and what changed it.
   7. `## Limits`, then `## What would change this`.
   8. A `Terms` line that defines each word a reader outside the project would not know.

   The agent writes in short, plain sentences, in the style of ASD-STE100 Simplified Technical English: one idea per sentence, active voice, common words, one word for one thing. This follows the owner's note on the generated report: "It could probably do with an agent passover using ASD-STE100." The tool does not check style.

3. *Citations.* A report cites the case in two ways, and the check reads both:
   - *A record ID in backticks*, such as `` (`obs-1bw`) ``. Any backticked word with the form of a record ID is a citation: a record prefix of the workspace, a hyphen, then base36. Bone IDs (`bn-30cw`) and other words are not.
   - *A quote*: a line of the form `` `FILE` lines A–B (`OBS`): ``, or `` `FILE` line A (`OBS`): ``, followed at once by a fenced `text` block. `FILE` is the source title the case recorded. The lines must lie inside one passage that `OBS` recorded (ADR 0034). The block must equal those source lines byte for byte, without their line endings. The report may quote fewer lines than the observation recorded. That is how it gives "just enough": `case-2tz` quotes lines 16–19 of an observation that recorded 15–20. The fence must be longer than any run of backticks in the quote (§16.1). Lines are never cut or joined. If a line is too long to quote, cite the observation by ID instead.

   An observation that has no line passage (a byte range, a JSON pointer, a measurement) is cited by ID only. The bundle shows its full basis. Numbers and quoted words in sentences are not checked; the review checks them (item 7).

4. *`report check FILE` (bn-1fr8).* Deterministic, with no model call. It reads the case at the head, or at `--snapshot N`, for one audience (`--audience`, the export default when not given). Its result is *refused*, *pass with warnings* or *pass*. It reports each problem with the report line and the fix.

   | Refused: the report cannot be submitted | Warned: submitted, and the warning is kept with it |
   |---|---|
   | A backticked record ID that does not resolve in the case, or that is withheld from the audience | A caveat of a cited conclusion, or of the review that validated it, that no paragraph or list item matches (below) |
   | A quote that does not equal its source bytes, lies outside the passage its observation recorded, or comes from a source withheld from the audience | A quote of more than 12 lines or 1,200 characters (ADR 0028 item 6's limit; "just enough") |
   | No status line, or a status line that names another case | A quote from an observation that is not valid and active. The warning names its state, so the report can say so |
   | "**Final.**" when the case is not closed, or when a cited current conclusion is not validated and current, or has an open objection | A superseded conclusion, or an objection to a cited conclusion, that the report does not name |
   | A current conclusion of the case that the report does not cite | A body of more than 120 lines before `Terms` |
   | A rival that the report does not name, or names with a state that contradicts the case (below) | |
   | A review described with an isolation it does not have: "independent" or "in a separate session" for a self-review in the same session (ADR 0028 item 5's table) | |
   | A slot left from `report draft` (`<!-- write: … -->`) | |

   *Rivals.* For each cited conclusion, the rivals are the hypotheses of the question it answers that it does not confirm: those it rules out, those it keeps open (`--keeps-open`, bn-39v3), and those it does not address. `investigation_view::account` already derives this list (ADR 0029). The paragraph or list item where a rival's ID first appears must contain the words for its state:

   | The case says | The words |
   |---|---|
   | Ruled out by the conclusion, or `rejected_within_scope` | "ruled out" |
   | Kept open, or still open and not addressed | "open" ("Left open", "stays open", "still open") |
   | `retired` | "set aside" |

   A confirmed hypothesis needs no words. But it is refused when it is called "ruled out", and a ruled-out rival is refused when it is called "confirmed". The words are matched without regard to case.

   *Caveats.* A caveat matches a paragraph or list item that holds at least half of the caveat's content words. Content words are lowercase words of three or more letters or digits, without a fixed list of common words. This rule is deterministic but cannot see paraphrase. On the samples it found all 7 conclusion caveats and 2 of the 6 review caveats; it missed `rev-146`'s caveat on the interval even though the report's Limits deal with it. That is why a caveat only warns, and why the warnings are kept for the reviewer.

   The check also says what it did not check: whether each sentence says no more than the records it cites.

5. *`report draft` (bn-2u2h).* It prints the shape of item 2, filled from the case. It gives the status line with the true state; the conclusion statements; per confirmed explanation, the supporting observations with the one or two shortest quotes already in citation form; each rival with its state words and the evidence that decided it; each caveat; each objection and revision. Every place where the agent must write in its own words is a `<!-- write: … -->` slot, which the check refuses. A draft is a list of material, not a report.

6. *The report is a record (bn-2gmb).* `report submit FILE` runs the check. When the check passes, it stores the report bytes, their digest, the snapshot, the audience and the warnings as a `report` record. A new submit makes a new revision. The record does not make anything stale: it finishes the case, like ADR 0030 rule 9. It becomes stale itself when a record it cites, or any conclusion or hypothesis of the case, changes after its snapshot. A report can be submitted on a closed case, and `next` on a closed case with no current report gives the report as the step after close: `report draft`, `report check`, `report submit`, `export --kind web`. A Draft report can be submitted at any time, for example to hand over a case that is still open. The close itself does not need a report. ADR 0031's finishing steps stay as they are.

7. *Review of the report.* `report request-review REPORT_ID` asks for a review, as `conclusion request-review` does for a conclusion. The reviewer reads the report against the case and records the result with `review submit` on the report record. This is the only guard against prose that says too much. The reviewer brief asks, sentence by sentence: Does a cited record carry this? Are the numbers the records' numbers? Do the strength words fit ("shows", "suggests", "we cannot tell")? Is something missing that a reader needs, such as a contrary result? An objection is answered by a new revision of the report, as for a conclusion (ADR 0030, ADR 0033). A report review is not needed to close or to export. The report does not state its own review, because the review comes after the submit. The bundle states it (item 8).

8. *The bundle (bn-3jki).* `export --kind web` writes the case viewer (ADR 0025) at one snapshot as inert, self-contained HTML, with no server and no network. This is plan §15.4's optional inert HTML. When the case has a current report for the export's audience, the first page shows it, rendered from the stored bytes. Each cited ID is a link to its record, and above the report a generated banner shows:

   > Report checked at snapshot 19 (pass, 4 warnings). Not reviewed. [The warnings](…)

   Every record has a page with a stable anchor (`case/index.html#obs-ies`). Agents can read the bundle as files. The generated `case-report.md` is in the bundle, unchanged.

9. *Audience.* A report is written for one audience. Every check, submit and export names it. A report that cites a record withheld from that audience is refused (item 4). It is not redacted: the agent writes a separate report for the narrower audience. For `public`, the §16.3 rules apply to the bundle as they do to every export.

**What changes in the plan and in earlier ADRs.**

- *Plan §15.4.* "Reports render deterministically, no model call" now covers the check, the draft, the bundle and every export kind. It does not cover the report a person reads first, which the agent writes. The export kinds and their contracts do not change. `web` is the optional inert HTML that §15.4 already allows.
- *ADR 0028.* Its layout stays for `case-report`, which is now the record companion. Its 40-line budget and its "the reader reads this first" goal move to the written report, as guidance, with the warning at 120 lines. The renderer bones that only shorten the companion for a first-time reader stop. Bones that make the companion correct continue: bn-10oy (ordinal names, earlier reasoning shown as current, long quotes of a rival).
- *ADR 0029, ADR 0034.* Unchanged; the check reads them.
- *Goal bn-3n92.* "Finish and report" is done when an agent hands over the directory of item 1 and the report passes the check.

**Samples.** In [`docs/adr/0035-samples/`](0035-samples/). They are written by hand from two real cases in the dogfood workspaces, so every ID and quote is real. A prototype of the check confirmed that all 33 cited IDs resolve and that all 4 quotes equal their source bytes inside the recorded passages. The caveat counts come from the matching rule of item 4, run on the samples.

- [pkg-cost.md](0035-samples/pkg-cost.md), the report on `case-2tz` (70 lines; the generated report is 245). Two quotes, one rival ruled out, one explanation left open. Its check, [pkg-cost.check.txt](0035-samples/pkg-cost.check.txt), passes with four warnings for review caveats.
- [query-scope.md](0035-samples/query-scope.md), the report on `case-28a`. This is a corrected answer: one objection, two revisions, three reviews. "How the answer changed" gives each version in one line. Its check, [query-scope.check.txt](0035-samples/query-scope.check.txt), passes. Writing it found a gap that is easy to miss in the generated report. `rev-2sv`'s caveat says that the noise estimate rests on one Luna swing, with no Haiku repeat. The first draft of the sample called a change of 3 noise and did not say this. The lead found it while listing the review caveats for the check output, and the sample now says it in finding 2.

A refused check, for a report written from the first version of `case-28a`'s answer, before the objection (constructed for this ADR):

```text
$ report check first-draft.md
report check: refused, 4 problems. case-28a at snapshot 21, audience internal
  line 3   "Final." but concl-3ir has an open objection (obj-ay6). Write "Draft.", or settle obj-ay6:
           investigation objection list --under concl-3ir
  line 9   hyp-2pw is called "ruled out", but concl-3ir does not rule it out and it is still open.
           Say "open", or record the ruling: investigation conclusion amend concl-3ir --rules-out hyp-2pw ...
  line 14  the quote is not evidence/failures-part8.txt lines 3-4: line 3 differs from byte 288 on.
           Copy the lines exactly, or quote fewer: investigation source read src-vrb --lines 3-4
  -        hyp-1eb, a rival that concl-3ir rules out, is not named. Name it with "ruled out".
```

**Rejected alternatives.**

- *Keep the renderer and shorten it further.* A renderer cannot choose the evidence. Each cut that the owner asked for (ADR 0028) made the report shorter, but it did not make the report readable for a reader who does not know the project.
- *Have the tool call a model to write the report.* This would put a model call inside a deterministic tool, against §15.4 and the hosted-host rules for evals. The agent that ran the case already has the context and is already paying for it.
- *Let the agent write prose with no check.* The `case-28a` answer said more than its evidence twice before review. A report without a check would repeat that, with nothing to show the reader that the quotes are real.
- *Refuse on caveats.* The matching rule misses paraphrase (it missed 4 of 6 review caveats on the samples, one of them dealt with). If unmatched caveats were refused, agents would have to copy caveats word for word, and the report would read like the generated one again.
- *Require a fixed set of headings.* The check is about evidence, not form. `report draft` gives the form, and reports for decisions or handovers can differ.
- *Inline links in the Markdown (`[obs-1bw](case/index.html#obs-1bw)`).* These make the file hard to read as plain text, and an agent writes them wrong. The bundle adds the links when it renders the report.
- *Let the report state its own review.* The review comes after the submit, so the text would always be out of date. The bundle's banner states it.

**Consequences.**

- *Order of work.* bn-1fr8 (check) first. It ports the citation rules of `scripts/grade-finish-report.py` (c) and `crates/investigation-cli/tests/citations.rs`, and it reuses `investigation_core::thread::LinkIndex` and `investigation_view::account`. Its golden tests are the two samples on fixture cases, and the refused example. Then bn-2u2h (draft), bn-2gmb (record), bn-3jki (bundle), and bn-3dv5 (the finishing eval's CLI arm hands over a written, checked report).
- *Agent instructions v18* add the report step and the writing style of item 2. *AGENTS.md*: the line "the write-up is its `report` output" changes to the written, checked report when bn-1fr8 lands.
- *Cost.* Writing a report costs model tokens, and rendering one did not. bn-3dv5 measures report length, grades and cost against the generated report on hosted Haiku.
- *Risk.* A report can pass the check and still overclaim in its prose. The defences are the review (item 7), the warnings kept with the record, and the bundle, which lets any reader check a claim against the records. The check also does not stop an agent from citing many IDs to look thorough; the review judges whether the citations carry the sentences.
- *Compatibility.* The export kinds, the manifest schema and the v1 contracts do not change. `report` is a new record kind. bn-2gmb raises the workspace format under ADR 0014, so that an older program does not write a workspace with records it cannot read. bn-1o1i shows what happens without that: an older binary drops fields it does not know.

**Acceptance.** On 2026-12-02 the owner delegated design decisions to the lead ("Don't block on me to approve the samples. You know what we're trying to achieve and the constraints we have."). The owner gave the direction on 2026-12-03, in the quotes above. The lead accepted the samples as written. The owner sees the result in a dogfood report written to this ADR once bn-1fr8 and bn-3jki land.

## Addendum: the report record as built (bn-2gmb, 2026-12-03)

Decisions made while building items 6, 7 and 9, by the lead's delegation:

- *Revisions.* One Report record (`rpt-`) holds one audience's report of a case. A later `report submit` for the same audience is a new revision of it, with `--reason`, as `conclusion amend` revises a conclusion; its reviews and objections stay attached, and a review of an earlier revision becomes history. A separate superseding record would have split the review history and needed a successor link that nothing else reads.
- *The bytes are in the record.* `text` holds the report byte for byte (UTF-8, at most 256 KiB, inside the request limit), with `digest` and `bytes`. Retaining it as a Source and Artifact, as ingest does, would make the report evidence of its own case: it would join the sources list, raise "source without observations" gaps and be quotable by the next report.
- *What the check found is stored with it:* `snapshot`, `audience` (also the record's classification level, so a report for `internal` is withheld from a `public` read), `stance` (`final` or `draft`), `verdict`, `cited_refs` (every cited record at the revision checked) and `warnings`.
- *Freshness rule 13* (`FRESHNESS_RULES_VERSION` 13; [schema-v1](../schema-v1.md)): `cited_refs` are change-only edges, and any conclusion or hypothesis accepted after the snapshot is a reason of its own (`changed_after_report`). Nothing cites a report but its reviews and objections, so it stales nothing; submitting one does not change a closed case.
- *Review* reuses the conclusion machinery unchanged: `review.submit` accepts a Report subject, its basis digest is the report's substantive fields, `objection.raise` accepts a Report, and a supporting review that `--answers` an objection resolves it (ADR 0030). `report.request_review` is its own operation because `conclusion.request_review` checks a conclusion's support and causal rules, which a report does not have. The blinded `review packet` does not cover a report: the report is the reviewer's whole subject.
- *Compatibility.* The published v1 ID pattern gains the prefix `rpt`. Every ID valid before is still valid, so `scripts/check-v1-schemas.py` allows a pattern change that only adds record prefixes, beside the ADR 0026 replacement ([ADR 0007](0007-v1-schema-freeze.md)). Two operations are added to the catalog: `report.submit` and `report.request_review`. The workspace format is 2 ([ADR 0014 addendum](0014-migration-framework.md#addendum-format-2-report-records-bn-2gmb-2026-12-03)).


## Addendum: the bundle as built (bn-3jki, 2026-12-03)

Decisions made while building item 8, by the lead's delegation:

- *The records are the review copy's notes, not the live viewer.* `investigation web` (ADR 0025) lays out a view model with a script that reads JSON from a local server. An inert bundle may not run a script that fetches, and a static rewrite of that page would be a second view of every record kind. The bundle instead renders the `review-vault` notes, planned by that kind on the same export input, to HTML. They already carry every kind's content with the audience policy applied: inclusion, the fixed caveats, the omissions and the guard that refuses a file naming a withheld record. The viewer's look (summary groups, live updates) is not in the bundle.
- *One page of records.* Every shown record is a section of `case/index.html` with its ID as the `id`, as item 8 names it. Per-record pages would put the kind in the path; one page keeps `case/index.html#obs-ies` stable for any kind and is one file to grep.
- *The report for the export's audience only.* The first page shows the current Report classified at the export's audience. A `restricted` export of a case with only an `internal` report says it holds no written report: a report is written for one audience (item 9).
- *Item 9 at export time.* A report whose `cited_refs` name a record withheld from the audience is withheld itself, for every audience, as `cites_withheld` (export policy `inv.export-policy.v3`): a fixed caveat cannot stand in for text that names the record. This applies to every export kind, not the bundle alone. A report whose text names any other withheld record is left out of the bundle as an omission.
- *The banner* states the check (snapshot, verdict, warnings), the report's freshness, its latest shown review and whether that review is stale, its open objections and any fixed caveat, from the records the export shows.
- *Sources* are pages of numbered lines for originals and derivatives; ingest manifests are not shown. An observation's section links the lines it quotes.
- *The vault shows a Report* as its own note (`Reports/rpt-….md`, vault renderer v38): the summary in words, when it was checked, the records it cites, the warnings and the text as an inert block, with its reviews and objections. A review whose subject is a report therefore links to it, in the working vault, the review vault and the bundle.
- *Compatibility.* `web` is a new export kind (product `review`); the manifest schema and the other kinds are unchanged, except that every manifest names policy v3. Two omission contents (`source_text`, `written_report`) and one reason (`not_text`) are added to the publisher's receipt, which is not a published schema.

## Addendum: the draft marks its material (bn-313r, 2026-12-04)

Decided by the lead's delegation, after the bn-3dv5 hosted eval (trial `finish-written-cand-fa6a528b`). Closers kept the draft's notes as report text: the `Because (assess-…)` lines and `Rests on:` lists, the whole conclusion statement as a Findings heading, the caveat bullets under their own Limits prose, and in one run all 8 draft quotes. Item 5 said "a list of material, not a report", but only the slots showed it. Plain list items read as finished text.

- *Material blocks.* Everything the agent chooses from is inside a `~~~material` fence: per answer its statement, the explanations it names, the assessments behind them, the evidence it cites and the shortest quotes in citation form; the rivals; the history; the caveats; what would change the answer. Item 4's refusals gain one: a material block left in. A quote moved out of its block as it is passes the check, so the pre-cited quotes keep their value. The title and status line stay outside, ready to keep.
- *Finding headings are slots.* The draft does not give the conclusion statement as a heading.
- *The answer's own words.* A confirmed explanation is printed as "Answer `concl-…` names `hyp-…`", not "Confirmed:", which contradicted an answer that called itself a candidate.
- *Versions name their revisions.* "How the answer changed" numbers versions of the statement and gives the record revisions each spans ("version 3 (revisions 8–9 of the record)"), so a record's "rev 8" and the draft's "version 3" can be matched.
- *Agent instructions v20* say what to do with a material block.

## Addendum: every line citation has a quote the check verified (bn-34jv, 2026-12-04)

Decided by the lead's delegation, after the bn-3dv5 hosted eval. Four written reports passed `report check` with quotes it never read: quoted words in a sentence after `` `source.txt` line 7 (`obs-b7v`): ``, a line citation used as a pointer with no quote, and fenced source text with no citation line above it. Item 3's "quoted words in sentences are not checked" left that hole. The grader (`scripts/grade-finish-report.py`) failed each of them.

- *A line citation needs its quote.* `` `FILE` line N `` (or a source name the case recorded, without backticks) has its quote in the fenced block right under its line, or in the double-quoted words of its sentence. Quoted words must appear in the cited lines, with "…" for a cut, inside a passage an observation recorded. A citation with no quote is refused unless a verified quote shows the same lines elsewhere in the report, as the grader allows a pointer back. The rule, and where a sentence ends, is in [schema-v1](../schema-v1.md#checking-a-report-the-agent-wrote).
- *A plain-text fence needs its citation line.* A `text` or untagged block with no line citation right above it is refused, unless it repeats a verified quote. A block with another tag, such as `sh`, is not read: the check cannot tell a command from source text, and a reviewer reads it.
- *A source name in quote marks is refused* (bn-ady8, 2026-12-04). `"source.txt" line 3: "…"` is not a line citation, so the check read none of its quotes and passed a close1 report on them. It now refuses that form when the name is a source the case recorded, and its fix gives the backticked form, `` `source.txt` line 3 ``.
- *Unchanged.* A record cited by ID alone needs no quote. Numbers and quoted words in a sentence with no line citation are not checked.

## Addendum: an unreadable `cited_refs` fails closed at export (bn-19bg, 2026-12-04)

Decided by the lead's delegation, from the bn-3jki review. Export inclusion read a report's `cited_refs` with a fallback to "cites nothing", so a report whose list did not parse would pass item 9's check. `report.submit` requires `cited_refs` and stores it as a list of exact references, so a stored report always has one; a missing list is as unreadable as a malformed one.

- *Withheld, not empty.* A report whose `cited_refs` is missing or does not parse is withheld as `basis_unverifiable`, the reason a statement whose closure cannot be walked already gets: what its text names cannot be checked against what is withheld.
- *Same scope.* As for a statement, this applies only when the export withholds something. When nothing is withheld, every record the report could name is shown.
- *Unchanged.* Submit validation, the export policy version and the withheld-ID text guard.

## Addendum: review status stays out of the answer (bn-1s06, 2026-12-04)

Decided by the lead's delegation, after the close3 hosted eval (trials `finish-close3-cand-e7679902-*`). In 6 of its 8 wrong answers the report named the right explanation but hedged it with review-status words: "Leading answer, not yet validated", "provisional", "not yet established". The status line (item 2) already gives the review status, and limits belong under `## Limits`. In most runs the hedge came from a reviser who answered an objection to a source's origin by weakening the statement, where the review guidance (ADR 0030) says such a limit is a caveat. None of the changes below refuses, and none reads what the answer is.

- *`report check` warns on review-status words in the answer.* The answer section is a `## Summary` or `## Answer` heading (alone, or with a number or a colon after it) up to the next `#` or `##` heading. Each sentence there with one of a short, fixed list of words warns once, at its line, and shows the sentence: "the Summary says "leading answer" and "not yet validated": "Leading answer, not yet validated: …" The status line gives the review status. State the answer the evidence supports; put limits and caveats under Limits." The list is: not yet validated, not validated, not yet reviewed, not yet established, not yet confirmed, pending review, awaiting review, leading answer, provisional(ly), tentative(ly). The same words under Findings or Limits do not warn. Hedges that can be the answer itself ("likely", "not established", "we cannot tell") are not on the list: a warning on them would push an agent to state more than the evidence supports.
- *`report draft`'s Summary slot* says: "the answer the evidence supports, in one or two sentences, then the two or three things the reader must know. The status line gives the review status; limits and caveats go under Limits".
- *`conclusion amend` reminds the reviser.* When an amend changes the statement or the scope while an objection to that conclusion is open, the receipt warns (`conclusion.objection_open`) that a limit nothing in the case can settle, such as where a source came from, is a caveat beside the answer (`conclusion amend CONCL --add-caveat TEXT --reason TEXT`), not a weaker statement. The case records no clean sign that an objection is about origin (bn-3rck's source rows show what an objection's evidence rests on, not what it says), so any open objection counts and the objection's words are not read. An amend that only adds a caveat does not warn.

## Addendum: the draft offers the quotes that decide (bn-1810, 2026-12-04)

Decided by the lead's delegation, from the owner's requirement that when a conclusion is drawn, the evidence pointing to it must be clear. Item 5 offered "the one or two shortest quotes" per named explanation. Shortest is not decisive. On the query-scope fixture the draft offered two short lines (`obs-1v6` and `obs-2ok`) and never `obs-qu9`, the session the sample quotes to show the pattern: its passage, lines 3–8, is over the check's 1,200-character limit, so it had no quote at all.

- *Ranked by how directly the deciding records rest on them.* For each explanation the answer names, up to two quotes of the evidence that its supporting assessments cite, in the order they cite it. Then, up to two quotes per named explanation in all (at least two per answer), the evidence that rules out a rival: its assessments against it, then its disposition, in citation order. Then the rest of the evidence the answer cites, shortest first. Length breaks ties only in that last group, and equal lengths keep the answer's order, so the draft stays deterministic. An answer that names no explanation gets the rule-out evidence and then the rest.
- *Each group says what it is evidence of.* "For `hyp-…`:", "Evidence that `hyp-…` is ruled out:" (with the state words, so the check reads the rival as named rightly if the label is kept), "Other evidence the answer cites, shortest first:". The material's quote heading reads "Quotes in citation form, the evidence that decides first".
- *A long passage is offered by its leading lines.* When an observation's passage is over 12 lines or 1,200 characters, the draft quotes its leading lines that fit, with a note of the lines it recorded. Item 3 already lets a report quote fewer lines than the observation recorded, so the quote passes the check as it is. Choosing a middle line would need a judgment the tool cannot make; the agent trims further.
- *Not every quote.* The material does not list a quote of every cited observation. Material must now be cut (bn-313r), but in the bn-3dv5 eval one closer kept all 8 of the draft's quotes, and more quotes invite more of that. The material already names every cited observation by ID, and `source read` gives any other passage. Two per named explanation, chosen by what decides, keeps the draft short and puts the decisive quote first.
- *Unchanged.* The check, the quote format, and which observations can be quoted (valid, active, from a source the audience may read).

## Addendum: the record companion names what it rests on (bn-10oy, 2026-12-04)

Decided by the worker under the lead's delegation, from the `case-28a` dogfood report (`case-report.v22`) and its independent review. The owner's requirement: when a conclusion is drawn, the evidence pointing to it must be clear. Three defects of the companion, named in the ADR 0028 bullet under "What changes" above, are fixed in `case-report.v25`, `analysis-report.v18` and `decision-record.v18`:

- *Records in a caveat or a review's history carry their ID.* "Needs review: Observation 15 changed after it was written. Superseded by Review 2" now reads "Needs review: Observation 15 (`obs-1v6`) changed after it was written. Superseded by Review 2 (`rev-1ob`), a later review by the same reviewer." This applies wherever the body names a record by a state or a reference: the cause of a "Needs review", "Replaces" and "Replaced by", "Superseded by", the unresolved questions of a closure, and the new "Rests on" lines below. A written report cites by backticked ID (item 3), so the companion now names those records the same way and a reader needs no appendix to trace them. Headings and answer labels ("## Answer 2") keep the label alone. This changes ADR 0028 item 2's "the body has no record IDs" for these places only; digests stay out of the body.
- *Each reason under "Why" says what it rests on.* Under each `Reasoning:` line, one line: "Rests on Assessment 3 (`assess-12l`), which cites Observation 5 (`obs-jm8`; not among this answer's evidence)." Each cited record carries, in its parentheses, what the case already records about it: that the answer does not cite it (not in its `support_refs`, nor in the `evidence_refs` of an assessment it cites), that the assessment cited it at an earlier revision ("cited at revision 1, now at revision 2"), and its state. Then the assessment's own state, which already says "Needs review: Observation 15 (`obs-1v6`) changed after it was written" when a cited observation was corrected or the explanation it weighs was amended (freshness `material_revision` on `evidence_refs` and `subject_ref`). No new rule judges a reason stale: a part-7 assessment beside part-8 ones now shows that its observation is not one the answer cites, and a reason whose basis changed shows the existing needs-review state.
- *A rival's quote is an excerpt.* A quote shown under a rival in "Alternatives considered" is whole up to 4 lines and 600 characters, else its first and last 2 lines with "… N lines not shown (lines A–B) …" between them, the form of ADR 0028 item 6 with smaller bounds. The citation above it still names the full span. The answer's own evidence keeps item 6's 12 lines, 1,200 characters and 5-line ends. On `case-28a` the ruled-out reply-limit rival showed 10 of a 38-line span; it now shows 4.
- *Rejected.* Putting the ID into every label (headings, "Answer 1") would repeat IDs the appendix already pairs and lengthen every line; the places changed are those a reader follows to check a claim. Marking a reason "from earlier evidence" by run, part or date would need a rule the case does not record.

## Addendum: a closed case takes no new hypothesis, and the check warns on one outside the answer (bn-3n76, 2026-12-04)

Found reviewing bn-2gmb on a copy of `case-2tz` (closed): `hypothesis add` created a new question and hypothesis, the report went `needs_review` (right), but the resubmitted report, which did not name the new hypothesis, passed. Item 4's rival rule reads only the hypotheses of the question the answer answers. Decided by the lead:

- *A closed case does not silently grow an open question.* `hypothesis add` on a closed case is refused (`GATE_FAILED`), with the route: `case reopen --reason TEXT`, which already exists. Reopening says why the finished case takes new work, and the report's status line then reads Draft until the case closes again. A batch that reopens the case and then adds the hypothesis passes. The refusal is the shortcut's; operation `hypothesis.create` is unchanged, since raw envelopes and fixtures write to closed cases on purpose.
- *The check warns, not refuses, on a live explanation outside the answered question.* A hypothesis that is `proposed` or `active`, under a question no cited answer answers, and not cited by the report, gives one warning: it names the hypothesis, its statement and its question, says the answer does not address it, and says to name it and say it is open or to reopen the case and settle it. It is a warning because the answer may be right for its own question; whether the new question matters is the reviewer's judgment. "Live" includes `proposed`, which `hypothesis add` records, or the bone's repro would not warn.
- *Unchanged.* The rival rule of the answered question (refusals for a rival not named or named with the wrong state). When no cited answer confirms an explanation, no answered question is known and there is no such warning, so an answer that confirms nothing does not warn on every live hypothesis.

## Addendum: the record companion says what each file is (bn-2elb, 2026-12-05)

Decided by the worker under the lead's delegation, from the `case-2tz` dogfood report (binary 4bc997be). Its appendix listed each source with three files and no word on what they were: two with the same SHA-256 and size, and one of about 300 to 600 bytes. It read as a duplicate write.

- *Finding: by design.* An ingest of a file (`source add`, `start --attach`) writes three Artifacts (`crates/investigation-store/src/ingest.rs`): the `original` bytes; when they decode as strict UTF-8, a text derivative (transformation `decode_utf8`) that every `--lines` quote and `source read` reads, and observations cite; and the `manifest`, the retained JSON import request. Decoding changes no byte, so the derivative's digest and size equal the original's. Blobs are content-addressed, so the bytes are stored once; only the record is written twice. Nothing in ingest changes, and existing journals read as before.
- *The appendix names the role.* Each file under a source carries its role after its label, as `explain` names an Artifact by its source and role (bn-2n7y), and says what it is: "File 1 (original): `art-3jk` revision 1, the acquired bytes, …", "File 2 (derivative): `art-16u` revision 1, decode_utf8 of `art-3jk` revision 1, the same bytes, …", "File 3 (manifest): `art-2d6` revision 1, the retained import request, …". An input the audience may not see reads "of another artifact". An Artifact listed without an included source carries the same words. `case-report.v26`, `analysis-report.v19`, `decision-record.v19`.
- *`show` titles an Artifact by what it is.* An Artifact has no authored title; it was titled by its format, or "art ID" when it had none, so `show SRC` listed "text/plain; charset=utf-8", "application/json" and "art art-3jk". It now reads "original: the acquired bytes", "derivative: decode_utf8 of art-3jk, the same bytes (text/plain; charset=utf-8)" and "manifest: the retained import request (application/json)". The words come from one function, `ArtifactBody::role_detail`.
- *Rejected.* Leaving the text derivative out of the appendix: observations cite it, so a reader checking a quote needs its ID. Dropping the derivative record when its bytes equal the original's: quotes are verified against the derivative's text, and old journals must stay readable.

## Addendum: a Draft leaves only the steps its submitter cannot take, or says why (bn-3nbw, 2026-12-05)

Found in the close4 runs (1204 r0011, 1203 r0003, 1204 r0005): `next` gave the exact remaining commands ("now: validate concl-2wv on rev-268 (supports)", then question resolve, retrospective and close), `report draft` said "The case is not finished. Finish it first", and the closer still submitted a Draft. `report check` only added the line "a Draft is right only for steps you cannot take", and `report submit` recorded the report. Decided by the lead's delegation:

- *A problem, not a warning.* On a Draft of an unfinished case, each finishing step that the acting actor can take now is one problem of `report check` (exit 5), so `report submit` records nothing. The problem names the step's position, its key and summary, then each command that takes it in full, as `next` gives it (the self-review route's review in place of the generic `review submit` when that route is the actor's), then the form that keeps the Draft: `--draft-reason KEY=WHY`. JSON adds `finishing.takeable`: each such step with `position`, `step`, `key`, `gap_id`, `summary`, `argv` (the commands) and `draft_reason`.
- *Who can take a step now* is read from the finishing steps (`FinishingStep::takeable_by`), not restated: the step is ready (it waits for no earlier step or inquiry) and not deferred by advice feedback (the deferral already records a reason). A step with review routes (bn-13gs, bn-3t9d, bn-vne1) whose first command is its review is the actor's only through the self-review: when that route is open and the actor is the answer's author. The other route is another reviewer, and while someone else disputes the answer, a self-review is withheld, so only they or another reviewer can move it; such steps do not count, and the Draft passes with the existing line. A routed step whose first command is something else (a re-pin, a request for review, a `case reopen` lead) is the actor's to start. Every other step (an amend, a validation on a review that already supports the answer, a resolve, a retrospective, the close) any actor can take. With no actor known to a read, a step only the author may take does not count.
- *The key.* The step's kind (`answer_not_reviewed`, `question_open`, ...), which is short and is the word the refusal prints, when one takeable step has that kind; otherwise its gap ID (`gap:RULE:SUBJECTS`), which `next` and `frontier` show. The gap ID is accepted in either case. One flag per step; a reason given twice, blank, over 1,000 characters, or without `=` is `INVALID_INPUT` (exit 2); a key that names no step the actor can take now is a problem, and so is `--draft-reason` on a "Final." report.
- *Recorded and shown.* `report check` and `report submit` both take `--draft-reason`. The check's status reads "Draft: case-… is open; left with a reason: KEY ("TEXT")". `report.submit` gains optional `draft_reasons` (each `step`, `gap_id`, `reason`; only with stance `draft`, one per gap), stored on the Report and part of its review basis; it is absent when empty, so earlier reports and their digests are unchanged. The submit receipt lists each, the summary of `show` and `report list` adds "N step(s) left with a reason", and the report's note lists them.
- *Unchanged.* The Final path and its refusals; `report draft`'s lead; root `--help` (its "or say what is left" phrase would need a co-run, out of scope).

## Addendum: a self-review that would settle someone else's objection is not a step to excuse; the offered isolation follows the session (bn-1xjf, 2026-12-05)

Found in the close5 runs: the bn-3nbw refusal fired 36 times in 10 runs, all false positives. In each refused run the "takeable" step was the author's self-review of an answer that another reviewer had objected to and then the author amended: `review submit CONCL --isolation same_session_self_review --answers OBJ`. A supporting review resolves the objections it answers, so that self-review would settle the other reviewer's objection on the author's word alone. Every closer declined and gave an honest `--draft-reason`, for example "an independent reviewer must check the current answer; obj-2if is open and a self-review would overrule it". The closer also runs in its own session (bn-30jn), but the offered command said `same_session_self_review`, and 1202 r0004's closer recorded exactly that label. Decided by the worker under the lead's delegation:

- *Not a step to take or excuse.* `FinishingStep::takeable_by` no longer counts the self-review route when the answer has an open objection that someone other than its author raised (`ReviewRoutes::others_objections`; it is not serialized). Such an objection needs its raiser (resolve or withdraw) or a review by another actor. A Draft that leaves that step passes with no reason, as a step that waits on another reviewer did before. When the raiser withdraws the objection, or a reviewer other than the author settles it, the self-review counts again. A step whose first command is `case reopen` (bn-26ba) is still anyone's to start.
- *Still offered in `next`.* bn-3t9d opens the self-review again after an amendment, and bn-2e02's refusal of a non-raiser's resolve points to the same route. Both stay: the self-review is honest when disclosed, and the report names the earlier reviews. The fix is in `takeable_by`, not in the routes, so `next` and the refusal do not disagree about what the routes are. They differ only on whether the Draft must take the route, and the routes' summary now says so: "A supporting self-review would settle OBJ, raised by someone else, on your word alone: an option, not a step a Draft must take or excuse."
- *The offered isolation follows the declared session.* `FinishingSteps::for_session` rebuilds the self-review route for the session the command declares (`--session` or `INVESTIGATION_SESSION`). If that session recorded no revision of the answer, and every revision declared a session, the route declares `--isolation fresh_context_unblinded --work-kind self_review`. Its "recorded as" sentence says it is a self-review in a separate session. The report sentence becomes "Reviewed only by its author: in a separate session that saw the answer" (or the bn-3t9d sentence after others' reviews). A session that recorded a revision, a revision recorded with no session, or no declared session keeps `same_session_self_review`. `next`, `report check`, `report draft`, a refused `case close` and `report`/`export --require-final` apply it. The generic step command keeps its `ISOLATION` placeholder, and the other-reviewer route keeps `fresh_context_unblinded`. Both are for a reviewer who is not the caller.
- *The reminder stops once it is answered.* When every step the actor can take now has a `--draft-reason`, the line under the status reads "Draft: N finishing steps remain (`next`); each step you can take now is left with a reason." It no longer says "a Draft is right only for steps you cannot take".
- *Unchanged.* The core gates: a supporting self-review still resolves the objections it answers, and bn-2e02's resolve rule. The Final path. Root `--help`.

## Addendum: the export headline reads Final as the draft does (bn-i2dd, 2026-12-05)

Found in the close4 eval (runs 1202 r0009 and 1203 r0012): the investigator validated on its own review and closed the case; then a reviewer objected, or a new review made the validation stale. `report draft` said "Not final: `concl-…` has an open objection", the closer submitted a Draft, and `export` printed "Final. Closed as answered on 2026-12-05.". The headline read only whether the case was closed. Decided by the worker under the lead's delegation:

- *One reading of Final.* Item 4's rule (the case is closed and each current conclusion is validated, current and has no open objection) is now `investigation_core::final_status::final_blockers`. The generated reports (`case-report.v27`, `analysis-report.v20`, `decision-record.v20`), the `export` and `report` headlines and `--require-final` use it on the conclusions the audience may see. `report draft` and `report check` already read the case by the same rule.
- *A closed case that is not final says why.* "**Draft.** Closed as answered on DAY, but not final: the answer has 2 open objections (`obj-vu4`, `obj-3mf`)." Other reasons read "the answer needs review" (with its cause when known) and "the answer is not validated". Then "Next step: `investigation --case CASE next` names what can be done now." `export --require-final` refuses it (exit 5), and its message now says "The case is not final".
- *The headline does not contradict the submitted report.* When the current report for the export's audience is a Draft, the headline is Draft too and names it: "The submitted report `rpt-1ba` is a Draft." If nothing else stands in the way, it says so and points to `report draft` for a Final status line. When the submitted report says Final but the case no longer is, the headline adds that the report was checked before.
- *Unchanged.* A case closed as inconclusive, abandoned or superseded claims no answer, so it still reads "**Final.** Closed as inconclusive on DAY." whatever its conclusions' states (ADR 0028 item 8). A case that is not closed keeps the draft banner of finishing steps.
