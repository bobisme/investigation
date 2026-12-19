# Which Flint cases test handoff, correction and non-text evidence?

**Draft.** Case `case-25o`, active. No answer is recorded yet. Not final: no answer is recorded. Full case: `case/index.html`.

## Summary

Use four development cases and keep two additional cases out of prototyping. A handoff must distinguish review state from freshness: three superseded conclusions still have current freshness. The archive test requires following a measurement judgment beyond the text cited in the report. `obs-2u8` `obs-1vw`

**What to do:** Run the local verifier before comparison. Give readers only the task and the copied case. Keep this answer key, the guide commentary and the run log out of the reader prompt.

## Findings

### Selection frozen before feature work

At 0abb41f4, build with cargo build --locked -p investigation-cli. From the Investigation trunk, pass the absolute path of sibling flint-performance to the workspace command below. Use the script from this change and an internal audience.

    python3 -B scripts/flint-selection.py --flint "$FLINT" --bin target/debug/investigation

The script verifies a disposable copy by relative path and SHA-256, runs all CLI reads on that copy and checks both state trees again. PINS stores full head hashes, sequences, anchor revisions and states. Stop on drift; never refresh a pin during a comparison. Without --flint the CI checks use invented records and bytes only.

There are 115 case directories, 78 guide entries in 12 topics and four separate Markdown files under casework-briefs (parked-bones, histogram-placement, policy-eval-noise and starlark-gap). Scanning accepted event records and deduplicating by case and report ID gives one submission identity: case-337 / rpt-3kl. The guide supplies membership only. Treat any new report on the other cases as a reconstruction; author and submit only on disposable copies. `obs-36t`

Keep the two prior Overview tasks from bn-3gw3 and the submitted Report from bn-c0wc. Among other guided cases, take unique superseded conclusion IDs from accepted records, ordered by case then ID. Use the first for development and the remaining two for held-out correction tasks. This is a purposive selection after inventory. The two holdouts share build-rules, so count them as related examples. Their records were inspected to set the key; use fresh readers for evaluation.

### Development answer key

For each case use show ID --depth full --format json, show ID --at REV for historical comparisons and source read ART --lines RANGE. Require the reader to give the state, source and scope with the answer. The listed text observations are valid with verified selectors. Revision 1 applies unless specified. IDs below belong to Flint.

1. **What lead can the next investigator rely on?** Case-3fq at 209, concl-1ha is a current candidate. Histogram won six of six paired rounds cold and warm (obs-2ut, art-2hix 1–10). On CPU 26, final versus Bob's Scheme was 30.0 versus 45.1 µs cold and 6.3 versus 31.0 µs warm (obs-yot, art-yyd3 6–7). Cold arithmetic and dispatch still lagged (obs-1zp, same file 2–5). Keep the shared-host restriction to paired comparisons. Do not generalize to ten wins or call it validated.
2. **What can be handed off for a decision?** Case-1kb at 44: concl-3r3 revision 4 is validated and current. Decision dec-2ld revision 2 about virtual accounting remains accepted but needs review. Driver full-scan 4096, seven rounds on CPU 23: eager ac88e909 to lazy 5737b3ad, p50 1962576 → 1202211 ns, 1.63× (obs-1jjp, art-1q0lu 1–7). Separate this loaded-host driver result from full benchmark performance and approval authority.
3. **Should the team land step 2?** Case-1p0 at 56: compare concl-2yn revision 2 at snapshot 10 with superseded revision 3 at 21. The dispatch head shrank from 18 to 12 instructions (obs-3iuj, art-17760 1–18). Across five placements on Zen 5 the execution-budget median rose from 117.841M to 120.693M cycles (+2.42%; obs-2lwl, art-3rolj 4–6). Mispredicts rose from 233K to 293K (obs-1dqr, art-1pads 17–19). Current candidate concl-fju revision 3 recommends step 1 alone. Preserve the older count alongside the adverse result.
4. **Where are the raw runs behind the comparison?** Case-337 at 85, rpt-3kl revision 1 at snapshot 21. Follow concl-3va to obs-2jc revision 2 (matched seven rounds, art-19b 2–5). Inspect measurement_assessment → judgments → verification → request → evidence_refs. The equivalent comparison is assessor-justified. The same archive backs obs-2qa, obs-llg, obs-dco and obs-3jg. Source src-3bf retains internal original art-25p, 174799 bytes, SHA-256 867326d02cc8199174f086c8dbcb8a227ffbb86783f1c107e18fc3423981350e. No text derivative. Read with source read art-25p --bytes 0:32768 --format json and advance by 32768 through 163840:174799, excluding each end. Six decoded chunks matched the digest. This proves byte identity only. `obs-1vw`

The historical feedback in tool-feedback.md describes two packets missing the archive and a bad line-read suggestion. The current --whole refusal already suggests the correct byte range. Test packet discovery separately; this exercise did not replay those two reviews.

### Held-out answer key

- **How much did native builtins explain?** Case-3eo at 24: concl-j0a revision 1 at 16 became superseded at 23. Current candidate concl-6kk revision 2 narrows it to about a third of the text gap and none of the build-rules gap. With the rewrite, whole-document 1024 took 0.692× main versus debug warm build-rules 1.019× (obs-oi3m and obs-ijk8, art-2zz5 lines 97 and 5 respectively). These are time ratios against main. Metering and adapter differences remain unmeasured.
- **Is hash caching still a 5–10% opportunity?** Case-3ow at 6: concl-c4z revision 1 at 2 became superseded at 6. Current candidate concl-2vu uses obs-3hii, art-2ltv7 1–13. Double hashing added 4.5% instructions but about 1.7% cycles per warm build-rules call. Treat 1.7% as an estimated upper bound on this path, never a demonstrated cache gain.

## Limits

This is an inventory and mechanical verification. No independent reader has been scored. The local record-mode case stores the verifier output. Synthetic checks cover case selection, an unchanged selector on a changed revision, and a corrupt last byte; they do not test reader behavior.

## What would change this

If access, retention or any pin changes, stop and record the difference. Apply the bn-c0wc comparison procedure to fresh copies. Score a handoff as incomplete if it omits the adverse result, promotes a candidate, silently substitutes a newer revision or treats integrity as proof of support.
