# ADR 0025 – `investigation web`: a live, read-only case viewer replaces the vault as the way people read a case

Accepted with bn-13ul; 2026-11-27 (owner). Supersedes, once the human gate passes with it, the human-reading role of the vault in ADR 0004 (Vault), ADR 0009, ADR 0012 and ADR 0019. [Prototype](../../prototypes/case-viewer/README.md) · [Data gaps](../../prototypes/case-viewer/DATA-GAPS.md) · [Gate protocol](../../training/human-gate/protocol.md) · [Deferred](../deferred.md)

**Note (2026-12-28, bn-1dfs).** Both prototypes are removed from the tree, `prototypes/gpui-spike/` included. They are in the git history at `8380cf37`. The sealed trial (bn-1ktn) that waits on the human gate below is no longer a release requirement.

**Problem.** In human gate session 1 (bn-3ijp, 2026-11-26) the owner read two cases in the generated Obsidian vault. They passed 3 of 10 tasks, gave up on 3, and stopped after the first case: "it's so hard to read this stuff and figure out what's what". They also said that nothing a person reads needs to be editable, and editing is what Obsidian is for. Over ten rounds (bn-127j) a read-only HTML prototype, built only from the RC's JSON reads, reached a layout that the owner accepted: a sidebar, one record per screen, a summary in three groups (the answer, how far to trust it, what is still open), status in words, and a comparison grid for decisions. Building it found 34 gaps where the product does not record or return what a person needs. The prototype is a Python generator that writes one static file per case. People cannot run it, and it does not change while an agent works on the case.

**Decision.**

1. *One command.* `investigation web [--case CASE] [--port N] [--no-open]` starts a local server in the foreground, prints its URL, and opens it in the default browser (`xdg-open`, `open`, or `start`). The process stops on Ctrl-C or on SIGTERM. It has no daemon mode, no background service and no configuration file. Without `--case`, the first screen lists the workspace's cases. With one case, it opens that case.
2. *Read-only.* The server answers `GET` only. It has no route that writes, and it does not take the commit lock. It reads through the store like every single-case read (ADR 0011): one case verified, under the shared coordination lock, and writers are preferred. A viewer left open never blocks an agent's commit for more than one read.
3. *Live.* The server polls the open case's head every 500 ms with the same `stat` identity that the index freshness test uses (ADR 0011, PERF.09). This costs no file reads while nothing changes. When the head changes, it reloads the case and rebuilds the view, at most once a second, and sends one server-sent event (`changed`, with the new head sequence). The page then fetches the new view. It keeps the screen, the scroll position and the open disclosures. It marks the records that were added or changed in this update for a few seconds, and it shows "updated N s ago". A page that loses the connection says so and retries. It does not show old data as current.
4. *The derivations live in Rust, in one view model.* Everything that the prototype derives in `generate.py` and `app.js` moves into one Rust function from a verified case to a `CaseView`: chosen and not-chosen options, the trust rows, short labels, the kinds of test result, why a comparison is uncertain, whether a challenge is still open, the open items with plain titles, the evidence path to the excerpt, and the "derived" footnotes. The page only lays this out. The view model and the head watcher of item 3 live in their own crate (`investigation-view`), with no HTTP, HTML or GUI dependency, so that a later native frontend can use them unchanged (see the gpui-kit alternative below). Tests cover the view model directly. The CLI (`brief`) and agents can use the same answers later. That reuse is a separate decision.
5. *The view JSON is private.* The server's JSON is the page's own format, and it is versioned with the binary. It is not part of the frozen v1 contracts (ADR 0007), and it is not documented as an API. This keeps the command clear of the "generic local REST API" that `docs/deferred.md` defers. A stable view contract needs its own ADR.
6. *Local and private by construction.*
   - The server binds `127.0.0.1` on a free port. `--port` chooses one.
   - Each start makes a random 128-bit token. The URL carries it once, and the server answers that request with an `HttpOnly`, `SameSite=Strict` cookie. Every request without the cookie gets 403. This stops other local users and other browser tabs.
   - It refuses a request whose `Host` is not `127.0.0.1:PORT` or `localhost:PORT`. This stops DNS rebinding.
   - It sets a strict `Content-Security-Policy` (`default-src 'self'`) and sends no CORS headers.
   - The page loads nothing from the network: no web fonts and no CDN. It works offline.
   - Evidence bytes are served only as escaped text excerpts, never as active content.
7. *One binary, no frontend toolchain.* The page is plain HTML, CSS and JavaScript ported from the prototype and built into the binary with `include_str!`. It keeps the prototype's look, the style the owner revised in the published artifact (light and dark themes, serif headings, status in words), not a framework's stock theme. There is no bundler and no Node or Bun step. The HTTP server is synchronous, with no async runtime. Slice 1 chooses between a small reviewed crate and a minimal `std::net` server that handles only `GET` and server-sent events, and records the choice in `docs/dependencies.md`.
8. *The data gaps are sorted, not all closed.* Each of the 34 gaps in `DATA-GAPS.md` goes to one of three places:
   - **(a) The view model computes it** from what is already recorded: 1, 2, 4, 5, 6, 7, 11, 12, 13, 14, 15, 17, 18, 20, 21, 23, 25, 26, 29, 30 and 31.
   - **(b) The product must record it.** This needs new optional fields or operations, each under ADR 0007's additive rules and its own bone: 3 (human titles), 8 (caveats cite evidence), 9 (a conclusion names its question), 10 (a rejection names its replacement), 16 (lesson support), 19 (a defer action), 28 and 33 (short labels for tests, criteria and options), and 34 (a challenge's status). Until each lands, the view model derives what it can and marks it derived, as the prototype does.
   - **(c) Layout only, kept in the page:** 24, 27 and 32.
   - **Gap 22** (short IDs) is bn-3sez.
9. *The vault stays until the gate passes.* `vault render` and the Obsidian plugin keep working, unchanged, until the human gate passes using `investigation web` on a case and reviewer it was not tuned on. A separate bone then removes the vault projection. That bone supersedes ADR 0009, 0012 and 0019 and the vault part of ADR 0004. Until then the vault is the fallback, and `web` is the human surface that the gate measures.

**Rejected alternatives.**

- *Keep the vault and improve its notes.* Session 1 failed on finding things, not on note content. The prototype needed one record per screen, grouped status and a grid, none of which a folder of notes gives. Editing, Obsidian's strength, is not needed.
- *A static HTML export, the prototype as shipped.* It cannot show an agent's progress, which is the main reason to watch a case. A `--snapshot FILE` option of `web` can come later from the same view model.
- *A native desktop GUI now, on gpui-kit (spike bn-25w9, 2026-11-27).* The spike rendered the summary, the grid, a record screen and a live reload from the prototype's data with gpui-kit 0.11.0 (Zed's GPUI, through the published fork `gpui-pre` 0.3.14).
  - *What worked:* links that can be clicked inside wrapping Markdown, tooltips, text selection, live reload that keeps the screen and the scroll position, offscreen screenshots driven by input, and native Wayland.
  - *What did not:* superscripts, coloured text inside a paragraph, and a grid with headers that wrap; the stock table has equal-width columns. AccessKit exposed 8 nodes for the whole summary, and the sidebar items had no names.
  - *Cost:* the tree has 504 crates against about 190 for this decision, and a 40 MB binary. It fails `deny.toml` on MPL-2.0, 0BSD and CC0 licences and on 9 unmaintained crates. Parity was estimated at 3–5 weeks, against 1–2 weeks for this decision.
  - *The option stays open:* the owner wants a native `ui` command later, so the view model and the live-reload logic are kept free of any frontend (item 4). A native frontend then needs only its own drawing layer, its own ADR and a dependency review. The spike stays in `prototypes/gpui-spike/` as a reference.
- *A terminal UI.* It suits one-line status. It is poor at the grid, the long evidence excerpts and links between records, which the prototype showed are central.
- *WebSockets.* Updates flow one way, from the server to the page. Server-sent events are plain HTTP, reconnect by themselves, and need no extra protocol code.
- *Filesystem notifications (inotify and others).* They add a dependency and behave differently on each platform and on network filesystems. Polling one `stat` every 500 ms costs almost nothing and reuses the identity the index already trusts.
- *Derive in the browser, as the prototype does.* JavaScript derivations are not covered by the Rust tests, would drift from the CLI, and cannot be reused by `brief` or agents.
- *A TypeScript or Bun build for the page.* This adds a second toolchain to a single Rust binary for a page of a few thousand lines.

**Consequences.**

- *A new long-running read path.* One process holds the shared lock only while it reloads. A reload after each commit costs one single-case read: 23 ms at 6 cases and 214 ms at 130 cases (W12.08). Rate limiting caps it at one a second.
- *Security surface.* This is the product's first network listener. It is loopback only and protected by a token, with no write routes. The tests check each rule in item 6.
- *Compatibility.* No change to the journal, the schemas or the v1 contracts. The gap fixes in class (b) change the schemas additively, each under its own bone.
- *The human gate.* The gate protocol and tasks are reworded for `web`. The re-run uses a fresh case and a reviewer who has not seen these cases. The paused sealed trial (bn-1ktn) waits on that re-run.
- *The prototype.* `prototypes/case-viewer/` stays as the reference for layout and wording until slice 1 matches it. Then it is removed. `prototypes/gpui-spike/` (its own cargo workspace, outside the root build and `deny.toml`) stays as the reference for a later native frontend.

**Tests.**

- *The view model:* unit tests over the scenario fixtures for each class (a) derivation, including the evaluative and the explanatory shapes.
- *The server, as integration tests against the binary:*
  - a request without the token or cookie gets 403;
  - a request with a foreign `Host` is refused;
  - every non-`GET` method is refused;
  - no route writes to the workspace (its bytes are unchanged after a crawl of every route);
  - after a commit in another process, a `changed` event arrives within 2 s;
  - a viewer that stays open does not delay a commit beyond one read.
- *A browser smoke test:* every route of two scenario cases renders with a heading, as the prototype's route test does.
