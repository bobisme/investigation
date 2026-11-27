# Case viewer prototype

A throwaway prototype (bn-127j) of a read-only human view of one case. It writes
one self-contained HTML file with inline CSS and JS. The file opens from disk
and can be published as a single page.

Variants A and B load the owner's chosen faces (Newsreader and IBM Plex) from
Google Fonts. That is the only network request. Every face has a system
fallback, so the page still reads offline. The round-1 `page` variant makes no
network requests at all. `CHANGES-round3.md` lists the changes the owner made
to variant A. `CHANGES-round4.md` describes the three-group summary and what
changed so that the viewer also reads an evaluative case (a decision between
options). `CHANGES-round5.md` lists the seven refinements that followed. `CHANGES-round6.md` covers the summary polish, the section lists and the record screens. `CHANGES-round7.md` covers the comparison grid, the Status key words and five fixes. `CHANGES-round8.md` covers the short grid labels, the lighter uncertain cells, the Chosen / Not chosen badges on the Options list and five more fixes. `CHANGES-round9.md` covers the redesigned Summary: the aligned trust list with tally bars, the quieter card, one open list and one heading hierarchy. `CHANGES-round10.md` covers four Summary follow-ups: no card and row repetition, an aligned bar column, sentence-case card badges and whether a challenge is still open.

`--variant` picks the layout:

- `a` (the default) is a navigable app. A sidebar, which becomes a top menu
  below 860 px, switches between sections. Each section is a list of titled
  rows, and a row opens that record's own screen.
- `b` is a summary with drill-down. Every line of the short summary opens one
  detail screen, and the path is summary, then detail, then back.
- `page` is the round-1 long page.

Variants A and B embed the case once as JSON (`<script type="application/json">`)
and render one view at a time with `app.js`, which sets all record text with
`textContent`. Routes are plain hashes such as `#run-1eh`, `#tests` or `#gap-2`,
so the browser's Back button works. The file starts with `<title>` and `<style>`
and has no `<html>`, `<head>` or `<body>` of its own, because the artifact host
wraps the page.

Variants A and B have a search box in the header; `/` focuses it. Every word
of the query must appear in a record's title, handle, full ID, status label or
text. Hovering over or focusing a status badge shows its meaning in a floating
box.

Each record shows a short handle, `<kind>-<hash>`. The hash is a port of
`terseid::hash` (in `~/src/terseid`) over the full record ID. One hash length
applies to the whole case: the shortest from 3 at which every handle is unique,
and never shorter than terseid's birthday threshold for the record count.
Short handles are a prototype; the product still uses the full ID, so every
command on the page uses the full ID.

It reads the case only through the JSON output of read-only `investigation`
commands, run with `--read-only`: `brief`, `next`, `frontier`, `blindspots`,
`retrospective`, `search`, `show`, `explain` and `evidence read`. It never opens
`state/` or `cache/` and makes no product change. Standard-library Python only.

## Run it

Run it on a copy of a case, never on the original:

```sh
python3 prototypes/case-viewer/generate.py \
  --workspace /path/to/copy/casework \
  --dump /tmp/case-dump.json \
  --variant a --out /tmp/variant-a.html
```

- `--binary` selects the binary. The default is the frozen RC
  `~/.local/share/investigation-rc/0.1.0-2c599aff/investigation`. The script
  refuses to run if the binary's sha256 differs from `--sha256`. Pass
  `--sha256 ''` to skip this check.
- `--dump` saves everything the script collected. To change only the page,
  re-render from the dump without running the binary:
  `python3 prototypes/case-viewer/generate.py --from-dump /tmp/case-dump.json --out /tmp/case.html`
- `--display-workspace` sets the workspace path in the commands that the page
  shows. The default is `./casework`.

The page is a snapshot of one journal sequence. To see a new note or record,
run the generator again.

## Where to change things

The code is in `generate.py` (collection, derivations, the view model), `app.js`
(views and routing for A and B) and `app.css`. In `generate.py`:

- `collect()`: the commands that are run, and how records are found.
- `STATUS`: every label, with its word, its shape glyph and its one-line meaning.
- `Case.test_kind()`: groups tests by kind of result (derived).
- `Case.lesson_label()`: labels retrospective lessons (derived).
- `plain_gap()`: the plain wording for each gap rule, shown on the gap's screen.
- `gap_heading()`: the short heading for each gap rule, used in lists.
- `short_name()` and `place_name()`: the short noun phrases in headings (derived).
- `LEAD`: the fields each kind of record screen shows first.
- `AppModel.matrix()`: the options-by-criteria grid; `matrix()` in `app.js` draws it.
- `WORDS`: the Status key's words, shown for the kinds a case has.
- `AppModel`: the JSON view model for variants A and B. It holds the summary,
  the section lists, and the blocks of each record screen.
- `AppModel.summary()` and its helpers `caveat()`, `ruled_out()`,
  `review_trail()` and `open_items()`: the three summary groups (the answer,
  how far to trust it, what is still open).
- `AppModel.rec_dec()`, `rec_opt()`, `rec_crit()`, `rec_cmp()` and `rec_asm()`:
  the screens of an evaluative case's records.
- `terse_hash()` and `make_handles()`: the short handles.
- `Page.*`, `CSS` and `JS`: the round-1 long page.

`DATA-GAPS.md` lists the data that the viewer cannot get from the JSON, or can
get only awkwardly.
