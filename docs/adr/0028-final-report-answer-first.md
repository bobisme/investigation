# ADR 0028 – The final report puts the answer first and quotes each piece of evidence under the claim it supports

Accepted with bn-32ad, 2026-12-02, by the lead under the owner's delegation. Refines plan §15.3 and §15.4 for `case-report` and `decision-record`, and keeps §16.1 and §16.3. [Samples](0028-samples/) · [Today's renderer](../../crates/investigation-render/src/export/case_report.rs) · [Shared blocks](../../crates/investigation-render/src/export/report_blocks.rs) · [View vocabulary](../../crates/investigation-view/src/vocab.rs)

**Problem.** The owner: "one key thing it needs to do is help an agent prepare a final report. if a conclusion is drawn, the evidence pointing to that conclusion must be clear." Today's `case-report` (`inv.export.case-report.v6`) is an audit list. On the closed pool case of bn-3n92 it prints 132 lines for a log of 4 lines:

- The answer is at line 85, in the 7th section. There is no answer at the top.
- The quotes are at lines 34–72. The conclusion cites them by observation ID only.
- Each citation reads "selector `whole` on `art-3c7` revision 1", although the quotes were taken with `--lines`.
- "Alternatives addressed: none listed", although the rival was rejected with evidence. "What would invalidate it: not recorded", although the explanation has a falsifier.
- The wording is internal: "effective `validated` (recorded `validated`)". 27 record IDs and 7 standing limits are in the body.

Human gate session 1 stopped with "information is so dense that this is untenable". The owner also rejected a one-line batch layout as "a mess" and a quickstart of several pages, so the report must be short and easy to scan.

**Decision.**

1. *Restructure `case-report` in place.* Its renderer becomes `inv.export.case-report.v7`. No ninth export kind is added: plan §15.4 fixes the kinds and what each must contain. Every required element keeps a place:

   | §15.4 element | Place in v7 |
   |---|---|
   | Objective | The title, and one line under it when the objective differs from the title. |
   | Methods | "Why", when a causal test is recorded; the appendix lists plans and runs. |
   | Original observations | "Evidence", quoted under each claim; "Other results" for observations and runs that no answer cites. |
   | Alternatives | "Alternatives considered", under each answer. |
   | Supported conclusions | One answer block per current conclusion (item 3). |
   | Limits | "Caveats and what would change this", for the case's own limits; the appendix, in 3 sentences, for the standing ones. |
   | Open issues | The draft banner (item 8) and "Open questions". |
   | Retrospective highlights | "Still unknown" under the caveats; the rest of the account in the appendix. |

   `decision-record` takes the same frame as `inv.export.decision-record.v5` (bn-3m2y): "Choice" blocks in place of "Answer" blocks, the comparison matrix under "Options considered", the reversal conditions and the reopen trigger under "Caveats and what would change this", and blindspot and criterion warnings in the banner and the caveats. `analysis-report` follows in the same bone.

2. *Section order.* The body has these sections, in this order. A section is left out only where this list says so.
   1. `# Title`, then the status line: "Final" or the draft banner (item 8).
   2. `## Answer`: the statement in bold, its state in words (item 5), and the review in one sentence. Then: the question it answers, the scope, and the significance or "Significance: not recorded". The question is left out when the case has one question and the title is its wording.
   3. `## Why`: the confirmed explanation; the causal test, when one is recorded; the reasons of the assessments that support the explanation. An empty slot reads "not recorded".
   4. `## Evidence`: each supporting observation: its statement, then its citation, then its quote (item 6).
   5. `## Alternatives considered`: each rival: its statement, its state in words, and the reason and evidence that ruled it out, or "Still open".
   6. `## Caveats and what would change this`: recorded caveats; what would change it (the answer's own statements and the falsifiers of its confirmed explanation); reviewers' caveats; objections and dissenting reviews; challenge findings; "Still unknown" from the retrospective. Only the first two always appear; each of the others appears when recorded.
   7. `## Earlier answers`, when a conclusion was superseded (item 3).
   8. `## Other results`, when an observation or run is cited by no answer. Negative, invalid and inconclusive results stay visible here.
   9. `## Open questions`, while the case is open.
   10. `## Appendix: records and verification`.

   The appendix holds what a reader needs only to check the report: the snapshot and head hash, the renderer version, the audience and whether anything was withheld, each record's ID and revision, the review's method, isolation and reviewed basis, confidence, the assessments, the lineage of each source (source, artifacts and digests), sources that no answer cites, methods, the retrospective, human files, the standing limits in 3 sentences, and the command that opens the case at the snapshot. The body has no record IDs, no digests and no section introductions.

3. *Several conclusions.* Each current conclusion gets its own answer block, headed `## Answer 1`, `## Answer 2` and so on, with `###` subsections. Blocks are grouped by the question they answer, in the order the questions were recorded. Within a question, validated comes first, then review ready, then candidate; within a state, the most recent comes first. A field that equals the same field of an earlier block is said to be the same, not repeated (demo debug, Answer 2). A superseded conclusion is one line under "Earlier answers": its statement, "replaced by Answer N", and the reason when one is recorded. A retracted or rejected conclusion is one line there too, with its state. `decision-record` orders choices in the same way: accepted, then proposed, then the most recent first.

4. *No conclusion yet.* The report leads with "**No answer yet.**" and the banner. Then:
   - `## What is known`: valid observations, each statement with its citation and quote. First those that a current assessment cites, then the others in journal order, up to 8. The appendix counts the rest.
   - `## Live explanations`: each hypothesis not ruled out, with the reasons of the assessments for and against it, and its falsifier.
   - `## Ruled out`: as under "Alternatives considered".
   - `## Open questions`, then the appendix.

   This is the handoff shape. The `handoff` kind keeps its own §15.4 contract. It can reuse these blocks later.

5. *Plain words.* A state is shown with the label of the web viewer's vocabulary (`investigation-view`, `vocab.rs`), which the owner reviewed over ten rounds. The report uses the same table and adds only these phrases:

   | Recorded | The report says |
   |---|---|
   | Conclusion `candidate` | Candidate: put forward as an answer, not yet reviewed. |
   | `review_ready` | Ready for review: nobody has validated it yet. |
   | `validated` | Validated: a review accepted it on the recorded evidence. |
   | Effective `disputed` | Disputed: an objection to it, or to what it rests on, is open. Then the objection. |
   | Effective `needs_review` | Needs review: the named record changed after it was written. Then the cause, in words. |
   | `superseded` | Replaced by Answer N (or Choice N). |
   | Effective state differs from recorded | "Validated, but needs review now: …". The two words are shown only when they differ. |
   | Hypothesis `proposed` or `active` | Still open. |
   | Hypothesis `rejected_within_scope` | Ruled out within this scope. |
   | Hypothesis `retired` | Set aside. |
   | Decision `proposed`, `accepted` | Proposed, not accepted. Accepted. Accepted on conditions, when hard conditions are recorded. |
   | Isolation `same_session_self_review` | a self-review in the same session (low independence) |
   | `fresh_context_unblinded` | in a separate session that saw the answer (or "… whether it saw the answer is not recorded") |
   | `fresh_context_blinded` | in a separate session that did not see the answer |
   | `external_evidence_backed` | checked against evidence from outside the case |
   | Review dependencies `shared` | and shares its evidence |

   Authored text (statements, reasons, caveats) is shown verbatim as escaped prose. When it ends without punctuation, the renderer adds a full stop. It changes nothing else.

6. *How much quoted text.* A quote is shown in full when it has at most 12 lines and 1,200 characters. A longer quote shows its first 5 and last 5 lines in two blocks, with "… N lines not shown (lines A–B) …" between them. A line longer than 300 characters is cut at 300, and a sentence after the block says so. The citation always names the full recorded range. A quote appears in full once, under the first claim it supports; a later claim names the file and lines and says "quoted above". The report quotes only the recorded quote, never lines around it. A measurement without a quote shows its value, its file and selector (the JSON pointer, or "whole file"), and how it was read (its extraction method); the report invents no line. Each quote is in a fenced block labelled `text`, whose fence is longer than any run of backticks in the quote (plan §16.1). Captured text never appears in prose. The bound of 2,000 characters and 40 lines stays for the kinds that keep the old layout.

7. *Length.* Before the appendix, the closed pool case fits in 40 lines. A golden test in bn-2n8v holds this budget. A draft adds only its banner. The body has no section introductions, and each caveat, alternative and review takes one line.

8. *The draft banner.* A case that is not closed opens with "**Draft.** N steps stand between this and a final answer:" and a numbered list. Then one line, "Next step:", gives the first item in words and the `next` command. The list uses the finishing rules of `next` (bn-2p6n); the renderer does not derive them a second time (bn-hs4l). The items come in the order of the work:
   1. An answer has no recorded reasoning: no assessment supports its explanation.
   2. An alternative is still open, named.
   3. An answer records nothing that would change it.
   4. An answer or choice needs review, or is disputed, with the cause.
   5. A hard criterion is unknown for every option (decisions).
   6. An answer is not reviewed, or a choice is not accepted.
   7. A question is still open.
   8. No retrospective is recorded, when the close rules need one.
   9. The case is not closed.

   A closed case reads "**Final.** Closed as OUTCOME on DATE." This also applies to an inconclusive or abandoned outcome. When a record changed after the close, a second sentence says so: "Since closing: …". A gap about a withheld record is not counted or listed.

9. *Output targets.* As now, `export --kind case-report` writes `case-report.md` and `export-manifest.json` in a new directory. The planned report command (bn-3hne) prints the same Markdown, the appendix included, to stdout. Its text form, and that of `export`, also prints the banner's first line, so an agent sees it without opening the file. Static HTML is not in scope yet: the web viewer's report screen (bn-25cg) serves people who want a page. Plan §15.4's optional inert HTML can come later from the same blocks.

**Audience.** For an audience that may not see a rival, the rival is not named or counted, and its answer carries the fixed caveat of `inv.export-policy.v2` in place of the rival's line:

> - Caveat: Material that challenges or reviews this record is withheld from this audience. Its effective state was computed with that material, so it does not read stronger than it is.

For `public`, where caveats are not approved, the answer is withheld too (§16.3). The banner counts only shown records. Effective states are still computed on the whole case before anything is withheld.

**What the data model cannot supply yet.** The samples are written as if these were fixed, and their notes mark the lines that depend on each one.

- *A conclusion names what it confirms and rules out (bn-1amh).* No record says that the pool conclusion confirms `hyp-2h1` or rules out `hyp-36f`. "Confirmed explanation", "Reasoning", the rival's ruling and "Would change it" need `--confirms`, `--rules-out` and `--would-change`. Today only `causal_factors` names an explanation, as in demo debug.
- *A conclusion names its question.* No field links a conclusion to a question (ADR 0025, data gap 9). The report can find it through a confirmed hypothesis's `question_ref`, or through a `question.resolve` that cites the conclusion in `evidence_refs`. A conclusion that names no hypothesis, which plan §1.2 allows, and answers no resolved question cannot be grouped by question (item 3).
- *A clean close reads as needing review (bn-2lrc).* Resolving the question marks the hypotheses and the retrospective as needing review, so the closed pool case reads `closed / needs_review`.
- *Line spans of repeated lines.* `--lines N` is stored as an exact quote over the whole artifact. The store keeps no line number. The brief and the report find the lines by searching for the quote. When the quoted text occurs twice, the quote state is `ambiguous` and no line can be cited. Example: `dup.log` with the same line at 1 and 3, quoted with `--lines 3`, records `text_quote.state ambiguous` and validity `unknown`, and the brief prints no cite line. Logs repeat lines often. bn-1sob needs a stored line or byte range for this case.
- *Measurements have no statement.* A measurement's title is a placeholder ("obs obs-srf"), and its value often appears nowhere in the file (28007 ms is the difference of two timestamps). The report names it by its value and extraction method. Options and criteria have only their full names, so the decision table's headers are long; the renderer does not shorten authored text. Short labels are ADR 0025's data gaps 3, 28 and 33.
- *A decision records no reason.* A decision has trade-offs, consequences and hard conditions but no rationale field, so "Why" for a choice shows those.

**Samples.** In [`docs/adr/0028-samples/`](0028-samples/), written by hand from the records of real cases built with the release binary at `855051e4`, so every quote, line number and ID is real:

- [pool-closed.md](0028-samples/pool-closed.md): the pool case of bn-3n92, finished one command at a time (`case-2d1`).
- [pool-draft.md](0028-samples/pool-draft.md): the same recipe with the conclusion unreviewed and the rival not ruled out (`case-3sb`).
- [demo-debug.md](0028-samples/demo-debug.md): `demo --scenario debug`, two answers to one question (`case-ykn`).
- [demo-choice.md](0028-samples/demo-choice.md): `demo --scenario choice` as a `decision-record` (`case-2ro`).
- [pool-before-after.md](0028-samples/pool-before-after.md): today's export and the sample side by side. [pool-closed-before.md](0028-samples/pool-closed-before.md) is today's export, byte for byte.

**Rejected alternatives.**

- *A ninth kind, `final-report`, beside `case-report`.* Two reports of one case would differ on what they show, and §15.4's list would need a new row. A new renderer version says that the format changed.
- *Keep quotes in one section and link to them.* This is today's layout. The reader has to move between the claim and the quote, which was the main complaint.
- *Repeat a quote under every claim that cites it.* This is clearer for a short quote, but a long quote cited twice doubles its length. One full quote and a back reference keep the 40-line budget.
- *Merge conclusions that have the same statement.* The renderer would decide that two records mean the same thing. Each record keeps its block, and the fields that are the same are not repeated.
- *Inert HTML now.* The web viewer already gives people a page. A second HTML surface would double the review work for audience rules.

**Consequences.**

- *Goldens.* The samples become the first goldens of bn-2n8v (blocks), bn-ug5e (wording and appendix) and bn-hs4l (banner). Their IDs come from these workspaces. The goldens rebuild the same cases from fixtures.
- *Compatibility.* The export kinds, the manifest schema and the v1 contracts do not change. The renderer versions change: `case-report.v7` and `decision-record.v5`. A report is not a v1 contract.
- *Version numbers taken since (2026-12-01).* Other changes shipped first and took the planned number and the next ones: `case-report.v7` (bn-1sob, citations), `case-report.v8` and `analysis-report.v3` (bn-h778, statements never cut), `case-report.v9` and `analysis-report.v4` (bn-1amh, ADR 0029). The restructure takes the next free number when it lands; where this ADR says v7, read that number.
- *Verification.* Every citation in the body names a file and lines, a byte range, a JSON pointer or the whole file. bn-2e7u checks that each one resolves to the quoted bytes.
- *Risk.* A shorter report shows less on its first screen. Everything that leaves the body is kept in the appendix, and nothing is dropped.

**Acceptance.** On 2026-12-02 the owner delegated the decision to the lead ("Don't block on me to approve the samples. You know what we're trying to achieve and the constraints we have."). The lead accepted the samples as written. Lines marked † wait for bn-1amh and lines marked ‡ for bn-2lrc; the renderer bones build to these samples, and the owner sees the result in the dogfood report of bn-3udq.
