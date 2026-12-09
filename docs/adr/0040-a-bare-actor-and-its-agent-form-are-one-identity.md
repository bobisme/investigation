# ADR 0040 – A bare actor and its `agent:` form are one identity for independence checks

Accepted by the lead under the owner's delegation, 2026-12-08 (bn-3jrs). Builds on [ADR 0039](0039-a-deciding-actor-accepts-in-one-step.md) (the proposer is refused). [Comparison](../../crates/investigation-core/src/header.rs) · [Tests](../../crates/investigation-cli/tests/decision_accept_one_step.rs)

**Problem.** A session's actor is recorded as written: `flint-dev` (bare, from `AGENT=flint-dev` before the launcher added the type) or `agent:flint-dev`. Independence checks compared the strings exactly. In the flint casework, `concl-hrk` was recorded by `flint-dev`, and `review queue` run as `agent:flint-dev` listed it under "Awaiting you", so the proposer's own session could review or accept it.

**Decision.**

1. *One comparison.* `Actor::same_identity` (with `Actor::is_among` for a set of authors, and `same_actor_identity` for strings) treats a bare `X` as `agent:X`. A name with a type prefix keeps it: `human:X` is not `agent:X`. Only an absent prefix is filled in; nothing else is normalised.

2. *Every independence check uses it.* The proposer refusal in `decision accept` and the queue grouping in `review queue`; `distinct_actor` in pack policy; the guardrails `distinct_actor` and `human_confirmation`; the `lesson.admit` self-admission check; the `ReviewerRecordedSubject` low-independence reason; the objection answer, resolve and withdraw checks in `review_ops`; the finishing review routes (author versus reviewer or raiser); and the review routes in the CLI.

3. *Recorded events are never rewritten.* The bare string stays in the journal, in `recorded_by`, and in what `show` and the queue print. Only the comparison changes.

**What this does not do.** It does not authenticate anyone: an actor string is a claim ([ADR 0007](0007-v1-schema-freeze.md)). It does not make `human:X` and `agent:X` the same, and it does not match `agent:X` against `bot:X`. The conclusion review path does not refuse a proposer's review; it records it and flags it as low independence, and now does so for the `agent:` form of a bare proposer.

**Schema.** No record shape, event, enum or operation changes. The core accepts and refuses a different set of actor pairs where a bare name and its `agent:` form meet.

**Tests.** A bare proposer is refused when `agent:` of the same name runs `decision accept`, and another actor still accepts; `human:X` accepts a bare `X` proposal; `review queue` puts a bare proposer's item under "waiting on another actor" for `agent:X` and under awaiting for `human:X`; a conclusion a bare actor proposed is queued as waiting for `agent:X`, and `agent:X`'s review of it is flagged `reviewer_recorded_subject`.
