# A reading guide for related cases

Use a reading guide when someone opening a workspace needs the big picture before the evidence. A reader can start with a few highlights, follow a topic from one experiment to the next, or jump to the complete searchable list. A guided case links back to its place in the topic.

```sh
investigation --workspace casework --read-only web --reading-guide ./reading-guide.json
```

This is a web-only prototype. It checks a trusted local file of up to 1 MiB at startup and reads it again when you load the list or a case. The file is an interpretation of the work. It has no effect on case records, CLI answers, reports or exports. It needs no model connection. Leave off the flag to use the ordinary viewer. A single-case viewer (`--case`) cannot load a workspace guide.

## Prepare a guide

A person or a separate summarizer can prepare this JSON from existing records. Use one entry per case. Replace the example IDs and digest with values from the same read.

```json
{
  "goal": "Which changes let us process more requests on the same hardware?",
  "terms": [["Cold call", "The first request after starting the program."]],
  "topics": [
    {
      "title": "Starting the program",
      "context": "A first request also pays for setup. Later requests can reuse that work.",
      "entries": [
        {
          "case": "case-123",
          "heading": "Does delaying setup make the first request faster?",
          "head_hash": "sha256:replace-with-the-complete-case-head",
          "record": "obs-234",
          "outcome": "Early result",
          "text": "In the small test, delaying setup cut the first request from 12 to 9 milliseconds. The large test is still open.",
          "highlight": true,
          "comparison": {
            "caption": "First request in milliseconds, small test",
            "values": [["Before", 12], ["After", 9]]
          }
        }
      ]
    }
  ]
}
```

- Get the case ID from `investigation --workspace casework --format json case list`. Read `investigation --workspace casework --read-only --case ID --format json brief` for the snapshot, outcomes and caveats. Inspect a source with `show RECORD --all` and check its snapshot matches.
- Cite a conclusion, observation, question, assessment or the case itself. Use the case for an open question or closure. Distinguish an idea, a measurement, a recommendation and a change that actually shipped. Put any important limit in the explanation.
- Order entries to tell the story. Keep the goal, topic descriptions and optional terms general. They should make sense even if any individual result disappears. Up to four entries marked `highlight` appear at the top. The other recent updates follow journal activity.
- An optional `heading` gives an individual case a short question. Open **Background and original question** to read the original wording, topic context and glossary. For a case with many findings, `"finding_headings": {"concl-123": "Setup took half the time"}` adds a short heading to that finding and its place in **On this page**. Keep each label within the cited finding’s scope.
- An optional comparison shows two nonnegative values in the same units on a shared scale. Copy the numbers from the cited record, with the units and scope in the caption. The viewer checks the record and snapshot. It cannot verify the accuracy of paraphrases, outcome labels or copied numbers.
- Keep the guide outside the workspace's case data and limit its audience to people who may read the whole file. Its text is plain text. The viewer never loads instructions or markup from it.

## When a case changes

On each request for the list, the viewer checks the case against the guide. It omits an entry if the case head has changed, the citation is missing or the case is restricted. A live case page also drops its explanation when its head changes. Reload the overview to see new and uncovered cases.

To refresh, compare the saved hashes with the new snapshots, revisit only affected explanations and their evidence, then replace the guide atomically and reload the page. If the file disappears or fails to parse, the viewer falls back to the ordinary cases. Never advance a hash without checking the text. No background job or automatic model calls are enabled.

## Remind agents at handoff

If your agents have a `reading-guide` skill that knows where to find this workspace’s guide, opt in on this machine with `touch casework/local/reading-guide.enabled`. The file is an empty marker. Remove it to turn off reminders.

A successful `case pause`, `case close` (including a batch) or `report submit` then includes a short reminder in the text and a `reading_guide` field in JSON. The reminder asks for a single update to that case after the agent’s final write. It carries no authority to edit case records, publish a guide or send evidence elsewhere. The CLI never runs the skill. Other workspaces, ordinary notes, dry runs, replays and cases with withheld content stay quiet.
