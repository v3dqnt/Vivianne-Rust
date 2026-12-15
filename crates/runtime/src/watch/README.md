# runtime/src/watch

The watch: a cheap second pair of eyes on a run, which hands the agent a short nudge when it should prove a claim,
stop repeating a failing step, or put back a test it weakened. It never runs tools or edits. Plan:
`docs/plans/intelligence-layer.md` (step 1 of it).

- `mod.rs`: `Watch`, the state of one run, and its checks: `unchecked` (files changed, never checked), `prove-it`
  (a finished or fixed claim after a failing check), `tests-weakened`, `stuck` (the same step failing three times).
  Each check speaks once per run, at most three nudges in all.
- `signals.rs`: facts read without a model: claims, weakened tests, a step's signature.
- `keeper.rs`: every 8 steps the helper model (never the agent's own) checks the run against the person's request; a drift becomes a nudge, at most twice a run.
- `judge.rs`: System One answers (Jev, then Laya) when one is there and sure, else the rules.
- `ledger.rs`: every judgement as a JSON line in `~/.viv/agent/watch/`, secrets masked, for training a Vivianne model.
  Off until `set_enabled(true)`.
