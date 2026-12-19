# Can a reader verify the original Flint export claim and locate later corrections?

**Draft.** Case `case-3ks`, active. No answer is recorded yet. Not final: no answer is recorded. Full case: `case/index.html`.

## Summary

The report gets a reader to the exact result in two links. Checking how the result was calculated took a separate source read. The old report still quotes the right bytes after its phase question has been answered. This is one mechanical rehearsal with the answer in hand. `obs-3a7` `obs-2ka`

**What to do:** Show the evidence beside the claim, including its revision, other observations that qualify it, and how to read beyond the quoted passage. Keep the reader's place. Test existing backticks first.

## Findings

### Replaying the writing task

Use investigation 0.1.0 built with cargo build --locked -p investigation-cli at c80412be3e3abc36ddd5d59029f5a71e6ae364e6. Resolve the sibling flint-performance from trunk. Copy casework twice, rejecting symlinks and comparing relative names and SHA-256 of all state files (6,181 matched, including a recheck against the original). Use separate reader and writer copies. Make another copy from the reader omitting cache and local, creating both directories empty and copying only events 1 through 21 for case-337. Keep other state intact. Use these pins, stopping on drift:

- Reader: case-337 sequence 85, SHA-256 c46582537c81fdf59f294859a46d983a26f73dfdfd09f957bfc32fc4433946c9. Run report list and show rpt-3kl --depth full --format json. Revision 1 was submitted in event 22 against snapshot 21. Its text exactly equals sibling report.md, 3,734 bytes, SHA-256 1f0b0ffe6b339af8fe951aff6a622fa7bfc0354a9007a95abc2e71eb90373dba.
- Prefix: sequence 21, SHA-256 4c29f8f4294be3e5922a085d0ac1eaa469cb20eefdde8cac65ce6208653d4c19. Verify with show q-2ma --format json and compare with --snapshot 21 on the reader. Historical reads still use present disclosure and retention rules.

Run each command with --workspace COPY --case case-337, audience internal. On prefix and writer run report draft --starter > start.md, report check start.md, then report check report.md. The untouched starters produced 18 and 33 problems respectively, including slots and material intentionally left for editing. The original passed at 21 (12 references, two matching quotes). On the prefix, report submit report.md recorded rpt-4c9 revision 1. At 85 the same file failed for missing concl-3ag, concl-7vx and concl-97m, despite two matching quotes. `obs-22p`

Reconstruction, not an observed editing session: the early starter has ten writing slots. Keep its header, replace the slots and material with the original narrative, reduce two of four fenced excerpts to inline quotes (log 8–11 to 8; benchmark 13–15 to 15), drop harness and later cache excerpts. Neither retained quote names its observation. The report cites three phase observations explicitly. The replay used the archived file directly, with zero manual quote edits. The later starter has sixteen slots and twelve excerpts. Do not treat either difference as measured writing time.

### Frozen verification questions and answer key

Use show ID --snapshot 21 --depth full --format json on the reader, following each edge's revision with show ID --at N. Use source read SOURCE --lines RANGE for retained context. These IDs refer to Flint; the linked observations in this report refer to the local rehearsal.

1. **What improved?** From concl-3va revision 3, assess-wi7 cites obs-dd9 revision 1 and obs-2t8 revision 1. Assessment assess-2q6 and the conclusion cite obs-dd9 revision 2. Both log revisions select the same src-2cg lines 8–11. Lines 6–7 give two sorted arrays of 47 values. Index 23 gives 133991 → 126911 ns (134.0 → 126.9 µs), isolated export on one retained 512 × 4 string matrix. Harness src-1ku lines 53–79 checks outputs and charges and alternates batches of 64. The starter stops at 64. Lines 82–88 form ratios before sorting. The reported median paired ratio 0.9455 cannot be reconstructed from the printed marginals. `obs-3a7`
2. **Does that carry through to whole calls?** No repeatable gain across both sizes. For obs-2jc and obs-2qa, src-dsp lines 2–8, paired latency changes for 128/512 rows were +0.21%/−0.61% in seven rounds and +1.98%/−0.78% in 21 pairs. The starter lists these IDs without those excerpts. Keep hyp-vr5 open; variable load and no formal noise floor prevent ruling out a smaller effect.
3. **Why decline the cache?** Follow concl-2pf revision 3 to obs-llg, src-dsp 13–15 and 18–19. Warm telemetry fell 122.169 → 96.502 µs while arithmetic rose 384.383 → 446.705 µs. The report quotes only the final arithmetic value. Later placements mixed signs (obs-dco, 26–30); fast hash versus export worsened warm latency and improved round trip (obs-3jg, 20–21 and 24–25). Keep hyp-1vl ruled out within scope.
4. **What changed?** At 21 q-2ma revision 1 was open: incompatible adapter timing boundaries (obs-lpf, obs-3gs, obs-39h). At 85 show q-2ma without --snapshot: revision 2 points to concl-3ag revision 5. From obs-2kc, src-skb 5–11, guest including result admission leads at 171.153 µs, input 64.757 and export 36.710. The diagnostic whole call was about 12% slower than the archived path; retain that qualification. The old Draft needs review. `obs-2ka`

### Reader route

Run web --no-open on the reader only, open its one-use URL in an isolated Chromium session (agent-browser 0.45.0, Chromium build 1259). Overview showed the submitted Draft, Needs review and What changed (9). Center the **second** concl-3va link in finding 1. Follow it, then obs-dd9. The conclusion showed the assessment rationale; the observation showed exact text and backlinks to both assessments. Follow src-2cg then art-hh3 (one of two similarly titled text copies). Integrity and size were visible; the first array value was absent from visible text on both pages. Use the CLI reads above. Four browser Back actions restored focus to the second link and its exact position (scrollY 672, link top 293.47 CSS pixels). `obs-3a7`

## Limits

This record-mode case stores local run notes. The original corpus, local case and generated pages stay outside git. No independent reader, blind scoring, elapsed-time comparison or claim of improved comprehension. Exact matching cannot decide whether a quoted value alone supports a comparison.

## What would change this

Repeat on fresh verified copies with the same questions, audience and allowed records and their retained sources. Give authors the starter and questions without the archived answer. Give readers the original submitted Report, then require a return to finding 1. Keep the key separate. Compare baseline and candidate in counterbalanced order with different readers per repeated case. Record commands, clicks, quote edits, refusals, missing support, restored focus and position, correct units, scope, contrary evidence and revision separately. Require every answer and its source, no unsupported additions and no lost qualifications before comparing effort. Reconsider syntax only if manual quotation or navigation still causes observable errors or extra work. Independent human release testing remains separate.
