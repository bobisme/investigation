# Development set `spent-038d6b1f` (bn-c6f2)

This set holds the material that the sealed release trial for RC 0.1.0-038d6b1f spent: 84 case families, 24 skip-the-tool lookups and 18 instances of trial tasks 5–10. The trial was graded and frozen on 2026-11-28, and the owner approved its use as development material the same day. Use it to iterate on the CLI with automatic grading.

**This material is spent. A result on it is never gate evidence and supports no release claim.** `gate_evidence()` in `scripts/release-trial.py` refuses every development plan. A held-out claim needs fresh families with new IDs and a new sealed manifest.

## Provenance

| Item | Value |
|---|---|
| Source bundle | `opened-038d6b1f`, read only. It was opened from `training/release/families/sealed.tar.gz.enc` and `trial-tasks.tar.gz.enc`. |
| Trial frozen digest | `d4b27dc1180d2bd46235e3cf3773c1ca621b1b40e6082a513aab13cd0d39a14d` |
| Trial plan sha256 | `06b0554fca33de23edd08dcc7007a8a866b6dcc3a70c0058793550711d0ee112` |
| Results | [results-038d6b1f](../results-038d6b1f/README.md) |
| Import | `scripts/import-spent-families.py`, run once |

Before it copied anything, the import checked every objective, source, update and key against its sealed digest. It also regenerated every key from its authored specification, and it checked the task 5–10 tree against the digest committed in the sealed manifest. The sealed registrations, `training/release/families/manifest.json` and both ciphertexts are unchanged. The 84 families stay registered in the sealed split under their `release-*` IDs.

After import, the three development task 5 setups gained a required `would_settle` check on each material objection (bn-32i3). This changes the seeded case for future runs. The prompts, sources, grading keys and archived results are unchanged.

## Layout

The set follows the dry-run convention in `training/release-trial/dry-run`, which `release-trial.py` already reads for the development split:

| Path | Content |
|---|---|
| `fixtures/family-registry.json` | One `development` entry per family and lookup, with a new ID (`release-debugging-07` becomes `spent-038d6b1f-debugging-07`), plain objectives, source digests and `spent_from.sealed_id`. |
| `fixtures/development/spent-038d6b1f/<id>/<variant>/` | `source.txt` and `update.txt`, byte for byte as sealed. A lookup has only `source.txt`. |
| `manifest.json` (this directory) | The set manifest in the dry-run shape (`families` with `twin`, `lookup_tasks` with `kind` and `theme`). It adds `sealed_id` per entry, `provenance`, `reserve` and `trial_task_index`. |
| `keys/<id>.json` | Grading keys, byte for byte as sealed, except that the variants of six families (debugging-04 and -07, measurement-13 and -19, architecture-02 and -14) add `rival_states`, the state the expected answer gives each rival, for the finishing grader (bn-omd9). The field is in their `authoring/` specs too, so each key still regenerates from its spec, and the manifest pins the new digests. Without the field a key's digest equals the sealed manifest's `key_sha256`. Inside, they still name the sealed ID. |
| `authoring/<id>.json` | The authored specifications that the keys were generated from. |
| `trial-tasks/` | The opened task 5–10 tree in its sealed-instance layout (`trial-tasks.json` index, `task-N/`, `sources/`, `keys/`). Instance IDs are renamed `spent-038d6b1f-tN-NN` and `split` is set to `development`. Source bytes are unchanged. |

Keys, specifications and task trees stay under `training/`, which the harness hides from every participant sandbox. Only `source.txt` and `update.txt` are staged into a participant directory.

The task 5–10 instances keep the sealed-instance layout. Their task 8–10 sources sit beside each instance (`from_instance_dir`), and the harness already reads that layout through a `--trial-tasks` index with `source_root` and `key_root`. Splitting the tree across `fixtures/` and `training/trial-tasks/` would have meant rewriting every source reference, so the tree was kept whole. These instances are not registered in the family registry. The sealed instances were not registered either.

## Reserve

The reserve is 20 families, 5 per domain and 10 of each twin type. Development tooling leaves it out by default. Plan it only now and then, as an overfitting check.

They were chosen with seed `20261128`. The method uses one `random.Random(seed)`. For each domain in sorted order, and for each twin type (missing, then cosmetic), it calls `random.sample` on the sorted family IDs. The quotas are 3 missing + 2 cosmetic for debugging and source-research (11/10 in the set), and 2 + 3 for measurement and architecture (10/11). See `reserve()` in `scripts/import-spent-families.py`.

| Domain | Missing-evidence twins | Cosmetic twins |
|---|---|---|
| architecture | 04, 16 | 01, 03, 13 |
| debugging | 11, 13, 17 | 02, 08 |
| measurement | 04, 12 | 07, 15, 21 |
| source-research | 09, 11, 15 | 02, 20 |

The full IDs are in `manifest.json` under `reserve.families`. The lookups and the trial-task instances have no reserve.

## Use

```sh
# 64 families (reserve left out), 24 lookups and the 18 task 5-10 instances
python3 scripts/release-trial.py plan --split development --dev-set spent-038d6b1f \
  --bin target/debug/investigation --binary-commit "$(git rev-parse HEAD)" \
  --output /tmp/spent-run --model m1 --seed 1 --backend command --backend-command '...'
python3 scripts/release-trial.py run /tmp/spent-run [--only r0001 ...]
python3 scripts/release-trial.py grade /tmp/spent-run
```

- `scripts/iterate.py` wraps plan, run and grade for a family subset over parallel lanes, and compares the result with a saved baseline. See [iterate.md](../iterate.md).
- `--families-only` plans the families and lookups without the trial tasks.
- `--include-reserve` adds the reserve.
- The plan records `dev_set`, `include_reserve` and the reserve list. Its `purpose` names the set.
- `just devsets` (part of `just check`) runs `scripts/check-spent-families.py`. That script loads the set with the harness's `CaseSet` and grades through its `answer_key()` with the A-gate grader, so it uses the same loader and grader as the trial. It checks the following:
  - every reference answer scores fully;
  - every overclaim triggers a false promotion;
  - every abstention and hedged answer misses `current_disposition`;
  - every task 5–7 rehearsal answer grades as its instance expects;
  - the reserve is left out by default;
  - every copy matches its sealed bytes (a key, once its added `rival_states` are taken out).

## Known effect on keyed `verify`

`seal-release-families.py verify --key-file` checks that no sealed byte appears in a registered development or pilot directory. These copies are exactly such bytes, so keyed verify now reports `reuses development or pilot bytes`. Public `verify --public` and the trial harness's sealed `plan`, `run` and `grade` do not run that check and still pass. The check has not been changed. Whether to scope it to pre-trial reuse is the owner's decision. Future `seal` and `seal-lookups` runs refuse the family and lookup bytes, as they should for any new sealed set. `seal-trial-tasks` scans only `fixtures/development/trial-tasks` and `training/trial-tasks`, so it does not yet refuse the spent task bytes in `trial-tasks/` here.
