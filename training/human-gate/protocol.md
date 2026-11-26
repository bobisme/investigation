# Human experience gate protocol (W14.09, plan §20.6)

This gate asks whether a person who did not build a case can use the casebook. A reviewer does the ten §20.6 tasks on unseen cases, in the shipped vault and terminal, without a narrated tour. The observer counts wrong turns and requests for help. "A screenshot looking polished is insufficient" (§20.6). The gate passes only when the reviewer completes the tasks without a tour. Each misleading status label, overwhelming table or dead end it finds gets a fix or a recorded decision. Bones: bn-3ijp (the gate), bn-2esb (preparation).

## The candidate under test

The gate tests one installed release candidate, named by its digest:

| Field | Value |
|---|---|
| Version | `investigation 0.1.0`, build `2c599aff` |
| Path | `~/.local/share/investigation-rc/0.1.0-2c599aff/investigation` |
| SHA-256 | `f2e89133b9a829bf4f0a8325bd0723ee8555dd2d122e712a4524e424836fca37` |
| Viewer | Obsidian 1.15.1 (Flatpak), community plugins off |

The cases were built with this binary only. Its digest was checked before and after each build. The reviewer's terminal helper prints the digest of the `investigation` it puts on PATH, and the reviewer copies it into the tally. A session whose digest differs is void.

## Cases

There are two cases, one explanatory and one evaluative, as the gate requires. Both are synthetic and new: they reuse no demo scenario, walkthrough, fixture or dogfood case. Their topics stay private until the review is done.

- A worker agent built each case. The worker drove the release candidate's public CLI as an agent user would (`record`, `ingest` and the shortcuts) and wrote nothing into a workspace directly. No language model was used.
- Each case makes all ten tasks possible. It has a current bounded conclusion or choice, traceable to retained source bytes and exact selectors. It also has:
  - a recorded contradiction or limitation;
  - a failed test and a valid negative result;
  - open gaps for resuming;
  - one current and one stale authored synopsis;
  - more than one blindspot challenge, and a Retrospective with a supported and a speculative lesson;
  - a suggested measurement, a source that cannot be obtained now, and a blocker.
- Each case is rendered to its own vault with `vault render`, `[vault_policy] viewer_release = "1.15.1"` (set with `config set`), and the shipped `obsidian setup --apply`.

**Disclosed deviation.** `obsidian setup` needs the vault's `.obsidian/` folder, which the viewer creates on first open. The builder did not open the viewer. It created `.obsidian/app.json` as `{}` and then ran the shipped setup, which added only `useMarkdownLinks` and `newLinkFormat`. No plugin, theme, snippet or `community-plugins.json` exists, so the viewer opens the vault with community plugins off. The owner's viewer configuration (`~/.config/obsidian`) was not read or changed.

## Reviewer folder

The reviewer works in `~/investigation-gate/`:

| Path | What it is |
|---|---|
| `README.md` | How to open each vault, get a terminal with the release candidate on PATH, and set a narrow window with colour off |
| `env.sh` | Sourced from bash or zsh. It prepends the release candidate's folder to PATH and changes to the case's workspace. It changes nothing else |
| `tasks.md` | The ten tasks; a copy is [tasks.md](tasks.md) |
| `tally-explanatory.md`, `tally-evaluative.md` | The tally form; a blank copy is [tally-template.md](tally-template.md) |
| `case-explanatory/`, `case-evaluative/` | For each case: `materials/` (the attached files), `casework/` (the workspace) and `casework/vault/` (the vault) |

The README points to the shipped documentation only: `--help`, `onboard`, `docs agents`, `guide`, each vault's `Start Here.md`, and the repository documents at commit `2c599aff`. It gives no hint about where any answer is. It asks the reviewer to sign writes as `human:reviewer`, because `init --actor` recorded the builder's agent as the workspace's default actor.

## Reviewer rules

- The reviewer did not create the cases and has not seen their content, the build scripts or the key.
- No narrated tour. The observer answers only when asked. Each request for help counts, however small.
- The reviewer writes down each wrong turn, each time they got stuck, each help request, and the minutes for each task. They may give up on a task.
- The reviewer uses the vault, the terminal and the shipped documentation. They do not read the product source or the raw files under `casework/state/`.
- The reviewer does all ten tasks on one case, then all ten on the other, in the same order. With more than one reviewer, alternate which case comes first.

## Session

1. The observer checks the RC digest and restores the cases from the pristine archive if any earlier session touched them.
2. The reviewer reads `README.md` and `tasks.md`, opens the first case's vault and terminal, and starts.
3. The observer stays silent and keeps an independent count of wrong turns and help requests. Where the two counts differ, the tally records both.
4. After both cases, the reviewer fills in the free-text sections of each tally: misleading labels, overwhelming tables, dead ends, other observations.
5. Only then does the observer open the key and grade each task.

## Recording outcomes

Each session is recorded under `training/human-gate/results/` in a file named for the date and reviewer. The record holds:

- the RC version, build and SHA-256, the SHA-256 the reviewer's terminal printed, and the viewer version;
- the reviewer: who they are, their relation to the project, and whether they saw any case content before;
- for each case and task: done, the grade against the key (pass, partial or fail, with the reason), wrong turns, help requests and minutes;
- every misleading label, overwhelming table and dead end, each with a fix bone or a recorded decision;
- the limitations: how many reviewers, who they were, and anything that departed from this protocol.

The completed tallies are committed next to the record. Outcomes are kept against the digest above. A later build is a different candidate and needs its own session.

**Known limitation of the first session.** The planned reviewer is the project owner. The owner did not build these cases, but knows the product's model and vocabulary better than a new user would. The results must say so.

## Re-test rule

A fix to a label, table, note layout or navigation path changes the tested area. That area needs a re-test on the new candidate, with its new digest, by a fresh reviewer: someone who has not seen these cases or the key. A reviewer who has done a case cannot test it again, because they know where the answers are. Re-test with new cases, or with these cases and a reviewer who has not seen them. If no fresh reviewer is available, record the untested change as a disclosed limitation in the results and in bn-3ijp. Do not count a re-test by a reviewer who has seen the case.

## Where the key lives

The answer key, the build scripts, the request log of each build, the record IDs and a pristine archive of both case folders are in `~/.local/share/investigation-evaluator/human-gate/` (mode 700). They are outside the reviewer's folder and outside the repository. The key gives the expected answer for each task, per case, the acceptable alternatives, and the traps the builder saw.

This repository holds only content-free material until the review is done: this protocol, the task sheet and the tally template. After the review, the cases' build scripts, the key and the results are committed under `training/human-gate/`. Any later reviewer then counts as having seen these cases.
