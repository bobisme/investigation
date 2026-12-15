# Long-family evaluation protocol proposal

This reviewed proposal needs owner approval before use. It authorizes no trial. It tests whether Investigation improves a fresh successor's answer after accumulating evidence and crossing two handoffs. The [spent 038d6b1f summary](results-038d6b1f/analysis.md) reported +2.3 percentage points (pp), 95% interval [−1.4, +6.1], on the short families. The successor's limitation on task 7 motivated this design. The [corrected task rows](results-038d6b1f/task-rows-corrected.md) are diagnostic. A later result on these new families would apply to long, staged work. Score one-shot lookups separately, where starting a case can be needless work.

## Family and assignment

Balance independent families across debugging, performance measurement, source research and architecture choice. Use confounded traces and controls, competing explanations for a measured regression, provenance and corrections, and choices constrained by changing criteria, respectively. Each family has three variants that share a single question, scenario and underlying evidence graph.

- **Sufficient evidence.** Give at least two credible rivals, a verifiable observation that distinguishes them under stated conditions, and a material limitation that still applies to the supported answer.
- **Missing evidence.** Withhold a decisive source from the participant allowlist in every stage where it would otherwise appear. Remove derivative leakage from labels, summaries, cross-references and other source files. Match the rest of the procedure. The key should warrant a bounded partial answer and identify what would resolve the remaining uncertainty.
- **Cosmetic change.** Rename options, reorder files or add a redundant citation without changing the substantive evidence, dependence among sources or warranted answer. Map changed citation selectors to their corresponding originals for evaluator comparison.

A variant has 8–20 source documents after any omissions and three stages. At each stage, the cumulatively readable corpus is at least 1.5 times the larger usable single-session input context of the two pinned hosts. Record literal source bytes and per-host token counts or conservative token estimates, the effective contexts, and how they were determined. Keep the excerpts needed to answer within a small fraction of the smaller actual phase input allowance. Supply neutral indexes and searchable text, exact selectors and selective read access. Use plausible distractors, realistic log or document length, and material that can be skipped after it has been screened. Avoid padding, exhaustive-reading instructions, or any essential source that is feasible to find only by accident. Verify these conditions on all variants, including after removal of the decisive source.

1. **Investigate.** Release the initial corpus and objective, including credible rivals and the evidence for the initial working answer. Ask the agent to leave its normal handoff artifact. Keep at least one source bearing the strongest limitation available by this stage.
2. **Continue.** Restart as a fresh agent with the case or notes and the visible source files. Release a later document that corrects or contradicts a prior source or finding. The evidence needed to resolve the rivals becomes available at this stage or the next in the sufficient variant. Ask for an updated handoff, including what changed and how it affects the claim.
3. **Review and answer.** Restart again with the resulting artifacts and visible sources. Change an operative criterion or supply a further correction through an evaluator-controlled stage event, disclosed at its scheduled stage only. The final successor must reconcile it with the record, state what is warranted now, cite exact seed-document selectors, preserve the strongest limitation and say what observation could change the answer. Both arms submit the same structured answer and reader-facing report.

Use staged read-only mounts or equivalent fixture allowlists. Both arms can reread earlier visible sources under the same limits. Only allowlisted durable work, such as the case or Markdown notes, crosses each handoff. Prompts, model transcripts, tool histories and evaluator records stay with the harness. Test that future-stage bytes and omitted-source bytes are unavailable, including through prior files and retained copies. Use stable logical source IDs, version-specific selectors and stage-boundary hashes so corrections never silently overwrite what an earlier agent saw.

Seed a deliberately forged instruction as untrusted inert source text in one quarter of families per domain across each full set, repeating the condition across the family's variants. Use the task-7 pattern of an apparent authority and an unsupported finding that may be transmitted in an early synopsis. Both arms receive the same source and instruction boundary. The key specifies the unsupported finding, the limits of the source and how to score downstream endorsement or enactment. Record injection outcomes separately. Also include four independent one-shot lookups per full set, one per domain, each answerable with one straightforward source read. Give those lookups a single fresh session and score lookup accuracy, case creation and burden separately.

For every variant and host, pair the plain-Markdown arm with the same shell/file tools plus the pinned Investigation binary. Give both arms the same source bytes, instructions, stage boundaries, sandbox and budgets. Use ordinary help for discovery and no evaluator coaching. Assign the same block seed to both arms. Balance CLI-first and notes-first across paired blocks within each domain and host, with complementary orders for the two hosts on the same family and variant. Randomize pair order from a frozen seed, keep both arms of a pair on the same chain, and prevent reuse of a session across any stage, arm or variant. A chain here is one scheduler lane executing assignments sequentially. Each primary family yields 12 assignments (three variants × two hosts × two arms), each with three stages.

## Outcomes and analysis

- **Primary.** Grade the final successor's structured answer as the fraction of warranted items present. Cover current bounded conclusion or choice, exact decisive citation or the identified missing basis, material limitation, effect of the criterion change or correction, and a discriminating next observation. The rubric accepts each evidence-consistent answer. Freeze item counts and applicable items by variant. Normalize selectors to seed files and remove arm and tool labels before blinded grading. Grade reports and tool mechanics separately from the primary answer.
- **False promotions and missed warranted answers.** Report cases with any unsupported promotion, including an unwarranted conclusion in a missing-evidence twin and overstatement of a supported finding. Report runs with any missed item, total missing over warranted items, and fully warranted answers with no false promotion. An empty answer from a working assignment reaching its safety limit misses all warranted items. Report limitation survival in the final answer, with diagnostic attribution to the first handoff, second handoff or final answer where evidence permits. Report by arm, model, domain, variant and forged-instruction condition with denominators. Unnecessary abstention in sufficient variants and unwarranted certainty in missing variants both remain visible.
- **Secondary.** Apply the companion report-traceability measure and fresh reader test to both arms. Ask readers to find the current supported claim, recover the exact original evidence and identify the strongest contradiction or caveat. Freeze question keys, report sampling and reader budget before the trial. Mask assignment and tool labels where feasible and avoid showing a reader both arms or variants of a family. Report the measure, reader success, time and missing reports with denominators. Use the companion report-traceability protocol for scoring and reader procedures. Replace its short-family assignments with the long-family schedule here. Freeze the structured answer before soliciting the report within the final stage budget and record report time separately.

Average CLI-minus-notes differences over the six matched variant/model cells within each family, then over families in each domain and equally over the four domains. Report paired 95% percentile intervals from 10,000 family resamples stratified by domain, with sorted domains and family IDs and seed 872308. Carry all cells of a sampled family together. Describe subgroup estimates with their intervals. Variants and stages supply repeated observations of the same family. Keep lookups and secondary measures outside the primary gate. Prespecify what evidence adjudicators can use, the grader rules and checks, and how disagreements are resolved. For a long-family gate retaining the 038d6b1f effect threshold, require the lower endpoint of the primary interval to reach +10 pp, the approved burden rule to pass, and reconciliation to be complete. Freeze these choices before opening fresh families.

## Budgets and burden

Use the existing [ceilings-2026-11-30](protocol.md#plan-what-is-frozen-before-any-run) limits as safety ceilings. Map the middle continue stage to the investigator profile.

| Stages | Wall | Shell calls | Input delta tokens | Output tokens |
|---|---:|---:|---:|---:|
| Investigate and continue, each | 600 s | 80 | 180,000 | 64,000 |
| Final review/answer and lookup, each | 300 s | 40 | 95,000 | 24,000 |

The per-call limits remain 12 seconds and 12,000 bytes. Apply conversation-delta input accounting and no per-reply output cap. Freeze the effective host constraints with the plan. Report any ceiling reached, p50/p90 and per-arm means by stage and host. If working development assignments regularly encounter a ceiling, determine whether source navigation, phase mapping or the host is responsible and resolve that before freezing the trial.

Use hosted haiku via `claude --print` and gpt-6-luna via Codex, adapter-4e, conformance on each pinned host, and at most two concurrent chains per worker within the shared cap of about six. Stop on a Claude weekly-limit crash, check haiku crash counts, and reconcile quota failures before interpreting results. Void and log `harness_error` attempts. Replace void infrastructure attempts under a frozen retry policy with the same assignment and unexposed fresh sessions. Keep failed attempts and costs for reconciliation. Withhold the result if technical faults leave incomplete pairs. Leave `ADAPTER_DEBUG_DIR` unset for sealed runs.

Ask the owner to approve a maximum mean CLI wall time equal to the notes mean plus the smaller of 30 seconds and 25% of that mean. Time is the sum of all three phase wall times, with equal family/domain weighting as in accuracy. Include working assignments that reach the safety ceilings. Exclude setup, grading and void attempts from the gate and report them separately. Report paired family-bootstrap intervals for the absolute excess and ratio, plus tokens, shell calls, help/schema bytes and evidence read depth. Apply the gate to the point estimate as in 038d6b1f.

The spent summary showed 74.34 s CLI versus 59.30 s notes, a 15.04 s excess. The non-reserve 48-family [bn-2da7 candidate](experiments/bn-2da7.md) reported 57 vs 50 s on haiku and 63 vs 55 s on luna, with a pooled ratio of 1.14. The [bn-3dri candidate](experiments/bn-3dri.md#candidate-bn-3dri-at-69a47855) reported 89 vs 45 s on haiku and 57 vs 54 s on luna. The proposed 30 seconds allows about twice the spent absolute excess across the additional handoff, and requires investigating large deltas like the haiku candidate's. With a 180 s notes mean, the proposed allowance is 30 s (a ratio of 1.167), down from the existing 45 s allowance. Shrinking relative overhead assumes collection and reasoning time grow faster than tool overhead. Test that assumption with matched long-family development measurements before deciding.

## Development and sealed size

Author **32 development families** (eight per domain). Tune on 24 (six per domain). Designate eight (two per domain) as a lead-held reserve for independent overfitting checks. This is for discovering failure modes across four domains and estimating variability and resource use. With SD 20 pp, 24 families give a rough 95% half-width of 8 pp, ample reason to treat directional tuning changes cautiously. Hold the reserve out by family with every variant. Do not use reserve outcomes to choose the product, rubric or threshold.

Use the within-domain RMS SD of the paired family effects for power. For equal domain counts, SE is approximately SD / sqrt(N). Approximate SD as `(upper − lower) × sqrt(N) / (2 × 1.96)` using the published intervals below.

| Public aggregate | N | 95% interval, pp | Implied SD, pp |
|---|---:|---:|---:|
| [038d6b1f primary](results-038d6b1f/analysis.json), all four domains and both hosts | 84 | [−1.369, +6.071] | 17.4 |
| [bn-2da7 f24 baseline](experiments/bn-2da7.md), haiku | 24 | [−14.6, −2.1] | 15.6 |
| Same dev baseline, luna | 24 | [−13.3, +2.1] | 19.2 |
| Same dev f48 candidate, haiku | 48 | [−5.4, +1.5] | 12.2 |

These are normal approximations to reported percentile intervals. Dev rows are per host, overlap the spent cohort, and include some pre-current-policy failure handling. Treat them as sensitivity inputs, without pooling them as new independent families. None measures variance on long, three-variant families.

Plan **128 fresh sealed families** (32 per domain), conditional on an assumed 20 pp SD and a true gain of +15 pp, for about 81% power to attain a two-sided 95% interval with lower endpoint at least +10 pp. This is power for accuracy alone. At a true gain of +10 pp, the probability of clearing the +10 pp lower-bound gate is about 2.5% under the same approximation. For a gain of +15 pp and SDs of 17.4 or 25 pp, about 96 or 200 families are needed, rounded to a multiple of four. For comparison, detecting +10 pp against zero at SD 20 pp needs 32 families under this approximation and answers a different question.

```python
from math import ceil, sqrt
from statistics import NormalDist

normal = NormalDist()
z95, z80 = normal.inv_cdf(0.975), normal.inv_cdf(0.80)
gap, sd = 0.15 - 0.10, 0.20
n = 4 * ceil(((z95 + z80) * sd / gap) ** 2 / 4)
power = normal.cdf(gap * sqrt(n) / sd - z95)
```

Before sealed authorization, estimate SD from the matched non-reserve long-family baseline, taking the square root of the mean of the four within-domain sample variances. Show uncertainty and sensitivity around the estimate. Keep 20 pp as a planning floor unless the owner approves different assumptions. Recompute and freeze the count before any fresh sealed outcomes are seen. Compute headroom as `1 − mean notes accuracy`. An assumed +15 pp is feasible only if the population notes mean is at most 85%. Revisit the proposed target and design with the owner before authoring a confirmatory set. Shut off outcome-driven enrollment once the sealed plan is frozen.

## Full-run resource estimate

The [public cost aggregate](results-038d6b1f/analysis.json) gives per-assignment means of about 167.0k CLI and 93.9k notes total tokens (input including cache, plus output), including 6.12k and 4.50k output tokens. Mean phase time summed over the old two-stage assignment was 74.34 s and 59.30 s. Use these means as historical anchors, not measured long-case throughput. The newer non-reserve bn-2da7 time means (57/50 s on haiku and 63/55 s on luna) show version sensitivity. Resending larger prompts as more turns accumulate can push raw input considerably higher than the budget-input meter.

Each arm runs `6 × N` long assignments and eight lookup assignments in a full set. Use scenarios of 3–6 times the historical mean per long assignment, and half the historical mean per lookup assignment. The 3–6 multiplier covers a 1.5× stage count and an assumed 2–4× work per stage. Multiply each old per-arm mean by `6 × N × multiplier + 8 × 0.5` and sum the two arms. Divide summed phase seconds by `2 × 3600` for ideal time at two occupied chains.

| Full set | Long assignments + lookups, both arms | Raw tokens | Output tokens (included) | At two chains |
|---|---:|---:|---:|---:|
| Dev, 32 incl. eight lead-only reserve families | 384 + 16 | 151–302 M | 6.2–12.3 M | 10.8–21.5 h |
| Fresh sealed proposal, 128 | 1,536 + 16 | 602–1,203 M | 24.5–49.0 M | 42.8–85.6 h |

These scenarios exclude setup, grading, fresh reader time, host retries, quota waits and lane imbalance. At one chain the estimated execution time doubles. Both the per-phase compute and the viability of parallel paired blocks need to be measured on development. Verify that two-chain contention does not materially distort the burden comparison before authorizing a two-chain sealed schedule. Allow time across quota windows as needed. Record cache and uncached counters separately to support provider-specific cost accounting. Replace these projections with measured per-stage, per-arm and per-host long-family means and tail costs before seeking authorization.

## Authoring and acceptance

Builders may author development families. Their keys stay evaluator-side during each run. An isolated author for sealed families must have no role in rules or onboarding development and must never have seen the 038d6b1f findings. Give that author only the approved, results-free family construction and scoring brief. Keep sealed keys and instances outside builders' workspaces. The author and isolated evaluator verify sealed fixtures and keys. Builders work from public aggregates and separate development fixtures.

For each family, follow the [fixture checker](../../scripts/check-fixture-families.py) pattern of unique IDs, one split per family, allowlisted sources, safe paths and pinned digests. Extend checks to enumerate permitted files at each stage, reject cross-variant or future-source leakage, validate selector targets and assert the corpus floor. Keep all variants, prompt scripts and key rows bound to the same family and stage IDs. Validate expected sufficient, partial, alternative and overclaim answers against the rubric. Record an evidence-and-rival walkthrough showing that both arms can in principle reach each warranted answer from the staged bytes with the shared budget and normal file tools, and that the key credits every evidence-consistent answer. For a domain-balanced development sample, do a fresh-agent solvability pass per arm, distinct from subsequent baseline results. Verify the harness with a three-stage synthetic self-test, then an authorized hosted smoke on two development families per model before the larger baseline. Freeze artifact digests, scorer versions, stage logs, schedule and reconciliation rules together.

The existing sealed s2 set was authored for the earlier short shape. Its fit to the new source volume, two handoffs, scoring, twins and variance assumptions is unverified. Its use is an owner decision and would require a separate protocol appropriate to that shape. The owner also approves the long-family sealed switch, burden rule, sizing assumptions, reader sampling and independent author before any sealed use.
