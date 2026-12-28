# Keep existing report references for conclusions, assessments and measurements

**Decision (bn-21jf):** Use backticked record IDs and the existing evidence paths. Conclusions and assessments already have IDs, and measurements are observations ([ADR 0023](adr/0023-validity-context-applies-to-measurements.md)). None needs a dedicated inline form or automatic quotation. This decision is separate from the observation rollout and does not change its default.

The experiment logs named below (`training/release-trial/experiments/`) are in the git history at `8380cf37`.

## What the Flint reports found

- Matched writing and reading (bn-2kug) (`case-17x`, `rpt-3ie` revision 1): The integrated writer used 4 evidence-discovery commands instead of 16 and copied no source quotes instead of two, while preserving the two workload sizes, adverse control and caveats. The reader gaps were returning to a repeated citation and reaching context beyond an excerpt. Both checkers still accepted a wrong derived number in prose.
- Matched handoffs (bn-2swl) (`case-3vv`, `rpt-3d4` revision 1): Existing and integrated reading both scored 15/18 fields (63 and 62 actions); ordinary Markdown scored 14/18 (79 actions). All readers found the corrections. The integrated reader alone preserved both older whole-call cohorts on case-337, but dropped the noise-floor or variable-load limit. The trial used one model and did not test changed access.

These results favor better navigation and review of the authored comparison, including its limits. They do not identify a failure caused by the form of the reference.

## What each reference means

Apply [ADR 0042](adr/0042-report-evidence-at-the-cited-revision.md#decision-for-existing-reports) to all three: resolve direct IDs at the report's checked snapshot and follow each edge at its recorded revision. Never substitute latest. Show later corrections separately; following a support edge does not add a direct citation. At read time intersect the stored audience, requested audience and current policy at every step. Hide restricted IDs, metadata and links, and withhold report prose if it would itself disclose protected material.

| Record | Flint example and semantic boundary | Visibility and revision | Reader benefit with existing IDs |
| --- | --- | --- | --- |
| Conclusion | The later phase answer (`concl-3ag`, revision 5) addresses the formerly open question `q-2ma`. A conclusion is the case's scoped answer. Cite it to attribute the answer; cite its underlying observations for source evidence. | Show the permitted pinned answer, status and caveats. Gate its support and any successor independently; keep freshness separate from conclusion status. The old report stays pinned even when it needs review. | Recover what the case said then, see what changed, and trace the basis without mistaking the answer for a source. |
| Assessment | `assess-wi7` points to `obs-dd9` revision 1; `assess-2q6` points to revision 2. An assessment is an attributed judgment about how evidence bears on a subject. Its relation and rationale are distinct from the selected bytes. | Show only the permitted pinned judgment and permitted subject and evidence links; suppress rationale that would reveal withheld material. Keep each observation revision on its own path even when both selectors return the same bytes. | Recover who judged which evidence and why, including contrary evidence and limitations, without conflating different review bases. |
| Measurement | The seven-round whole-call comparison (`obs-2jc`, revision 2) has an assessor-justified verification that links to `art-25p` (archive path). Cite the observation for the recorded comparison, with its units, cohort and limits. A validity judgment, a calculated claim in prose and a raw archive are different things. | Follow the pinned observation, its recorded judgment and exact evidence edges; check the archive's access and retention separately. Offer a permitted digest-bound byte read for the binary, never a fabricated line excerpt. | Trace the comparison to the verification and raw runs while keeping byte integrity separate from measurement validity and what the comparison supports. |

Revisit only if matched, independent work at equal access shows repeated attribution or quotation errors that persist with the existing pinned paths, or a repeated need to identify an exact judgment or measured field that the observation link cannot disambiguate. In the meantime the author states the comparisons and limits; the reviewer checks what the evidence supports.
