# Round 3: the owner's changes to variant A

The owner edited the published variant A page directly. Their copy is
`owner-revised-a.html` in the session scratchpad. I compared it with the
generator's output from the same `dump.json`. This file lists each change and
where it now lives in the generator.

**Result:** the embedded JSON is byte-identical to the generator's output,
including the `generated` timestamp, because the owner changed no data. The JS
is byte-identical. The CSS differs in one way: the tooltip shadow is now a
`--shadow` token, so every colour stays a theme token. The rendering is the
same.

## Presentation changes

1. **Type.** Newsreader (serif) for headings, statements and quotes, IBM Plex
   Sans for the interface, and IBM Plex Mono for labels, badges, handles and
   bytes. The faces load from Google Fonts (`FONT_LINKS` in `generate.py`).
   Each face has a system fallback: Georgia and Times, `system-ui`, and
   `ui-monospace`. The root font size is 118.75%.
2. **Palette and tokens.** A cool paper and ink palette, with new tokens
   (`--surface`, `--sunken`, `--ink`, `--accent`, `--mark`) and new dark
   values. The light and dark blocks keep the required
   `:root:not([data-theme="light"])` and `:root[data-theme="dark"]` shape.
3. **Sticky header with a search box.** The case title links to the summary.
   A thick ink rule runs along the top. Below 640 px the header stops being
   sticky.
4. **Section rail.** The sidebar is flat, with right-aligned mono counts and an
   ink bar for the current section. "Status key" and "About" sit apart below a
   rule. Below 900 px the rail becomes bordered pills.
5. **Two-column records.** Each block of a record screen puts its label on the
   left (mono, uppercase) and its content on the right. Below 640 px it becomes
   one column.
6. **Summary layout.** The summary uses the same label/content rows. The
   current conclusion is a raised card with a large serif statement. The label
   of the strongest contradiction is in the warning colour. `app.js` adds a
   `data-line` slug to each summary line so the CSS can target lines.
   - **Note:** at 1280×800 the summary no longer fits one screen. It ends at
     the blocked list. This is the owner's choice, and I did not change it.
7. **Badges.** Badges are now tinted pills with mono uppercase text, a shape
   glyph and a word.
   - **Note:** the solid, dashed, double and dotted border styles for each tone
     are gone. Status still never relies on colour alone, because the glyph and
     the word remain.
8. **Lists.** A list is one bordered block with hairlines between rows. The
   title comes first, then the badges, the kind and the handle (CSS `order`).
9. **Tooltip.** There is one floating `#tip` box for every element with
   `data-tip`. It shows on hover and focus, stays inside the viewport, hides on
   scroll and Escape, and shows a bold title above the meaning. A visually
   hidden `.sr` span keeps each meaning for screen readers and plain text. This
   replaces the inline CSS tooltip.
10. **Search.** A search box sits in the header, and `/` focuses it.
    - Every word must appear in a record's title, kind, handle, full ID,
      status label or block text.
    - Results are ranked: a title match scores 3, a header match 2, a body
      match 1.
    - Results show the matching terms with `<mark>`, plus a snippet from the
      record body.
    - Enter opens the first result. Escape clears the search. Following a link
      clears it too.
    - The search runs in the browser over the embedded JSON and uses only
      `textContent`.
11. **Smaller details.** Breadcrumbs use `/` separators. Excerpts and code use
    sunken backgrounds with an accent rule. The status key is a two-column
    grid. Tables have shaded headers. Hover transitions apply only when the
    user allows motion.

## Content or data changes

None. The embedded JSON is identical, so no derivation or wording in
`generate.py` changed, and no new data gap is needed.

Search does reach more of the data than any screen did before: full IDs, kind
names and status labels. All of it was already in the JSON. Search only finds
what the crawl in `collect()` found, so gap 1 in DATA-GAPS.md (no command lists
every record) still limits it.

## Applies to variant B too

`app.css` and `app.js` are shared, so variant B now has the same type,
palette, tooltip and search box. The CSS already had a
`[data-variant='b']` rule.
