# Vivianne intelligence layer ("the watch")

## Context
The main agent writes code, then says it is done. Nothing checks it apart from one fixed reminder in `runtime/src/agent.rs` (about line 990): "[You changed files and did not check them…]".

You want a layer of cheap, fast models running beside the agent that:
- nudge it towards better code;
- make it prove claims like "done" or "fixed";
- steer it away from AI-style padding and needless complexity.

It should run on Laya or Jev today, with a custom Vivianne model trained later. So every judgement the layer makes must be recorded in a form that can be trained on.

## What already exists (reuse)
- **`crates/ai/src/ai/jev.rs`:** System One, giving typed answers (bool, option, probability, scale) in about 20ms. `decide` returns `Option`, so a caller always has a fallback.
- **`crates/ai/src/ai/laya.rs`:**
  - `ask(text, questions, timeout)` returns typed answers.
  - `warm()` starts it ahead of time.
  - `ensure_running`. Laya now runs on a random local port and only answers when it is our own child process (fixed in L6).
- **`Agent::background_targets()` / `set_helper`** in `runtime/src/agent.rs`: the cheap helper LLM that titles and summaries already use.
- **The nudge seam:** `Message::context(..., ContextSource::Reminder)` pushed into history inside the finish branch of the agent loop. The existing "unchecked" and "present_plan" reminders use it.
- **`runtime/src/edits/`:** records which files each tool call changed, and when. That gives the diff and the "edited after the last test run" facts.
- **`runtime/src/review/`:** a second model reviewing a PR diff. Reuse its diff-cutting in `prompt.rs` for the code critic.
- **`runtime/src/advisor/`:** a stronger model in rounds. The watch is the cheap counterpart, and the two must not double-nudge.

## Design
New module `crates/runtime/src/watch/` with a README. It only reads the run and returns nudges; it never runs tools itself.

1. **Signals (`signals.rs`):** cheap facts gathered from history and edits after each tool result. No model is involved:
   - files touched and lines added or removed;
   - whether tests or the build ran after the last edit, and how they went;
   - the same failing command repeated;
   - edits to test files or assertions;
   - new `TODO`, `unwrap`, broad `catch` or `any`;
   - a claim in the reply ("done", "fixed", "all tests pass"), found by a small pattern list.
2. **Judges (`judge.rs`):** one trait, `Judge::decide(question, context) -> Option<Verdict { value, confidence }>`, with these adapters:
   - **Jev:** typed questions.
   - **Laya:** `ask`.
   - **Helper LLM:** a short JSON-only prompt, for questions that need reading code.
   - **Heuristic:** always available, and used when the others give `None`.

   A judge is picked per check, in order, by speed. A future Vivianne model is just another adapter.
3. **Checks (`checks/`):** each check takes signals plus an optional judge, and returns `Option<Nudge>`:
   - **Prove it (claim gate):** the agent says done or fixed, but nothing was verified after the last edit, or the verification failed. The nudge names what to run (the tests or build it already used). It replaces the current fixed reminder, so the prompt doesn't grow.
   - **Slop and complexity:** on the diff since the last check, the judge scores:
     - needless abstraction, comments that restate the code, and defensive code for things that can't happen;
     - an added-lines-to-intent ratio;
     - deep nesting, duplication, and over-long functions (heuristic first).

     The nudge quotes at most 2 concrete spots.
   - **Readability:** the helper LLM reviews only changed hunks against the project's own conventions (`AGENTS.md` and nearby code), returning at most 3 findings.
   - **Test tampering:** tests were deleted, assertions loosened, or a test skipped just to make a run pass. The nudge says so plainly and always fires; there is no judge.
   - **Stuck loop:** the same failing step three or more times. The nudge suggests stepping back or asking.
4. **Cadence and budget (`mod.rs`):** the watch runs after each edit batch and at every "finished". It holds back the next nudge after any one fires, with at most one nudge per turn and at most N per run. It respects the advisor (skip when the advisor is on and has just spoken). Nudge text is short and fixed per check, so the prompt stays light. The check that guards the prompt's token budget must still pass.
5. **Training log (`ledger.rs`):** every judgement is appended to `~/.viv/agent/watch/YYYY-MM.jsonl`. Each line holds: the check, the question, the redacted context, the judge, the verdict, the confidence, and the outcome (did the agent act on it, and did the following verification pass). This is the dataset for the custom Vivianne model. Secrets are redacted through `runtime/src/secrets.rs`, and the log is off when telemetry is off.
6. **Settings:**
   - A "Watch" page with an on/off switch, how strict it is (quiet, normal or strict), which judge to use (auto, Jev, Laya or the helper), and whether to keep the training log.
   - A `watch` field in `settings.json`, documented in `docs/cli-shape.md` (rule R5.1).
   - Nudges show in the chat as a small "Watch" note, so you can see what the agent was told.

## System One decisions (Jev or Laya: typed, about 20ms, checked on every step)
These are cheap enough to ask on every tool call or reply, and each answer drives a check or a route:
- **Did that step work?** (bool), for each tool result. A failure the agent ignores leads to a nudge.
- **What kind of turn is this?** (one of: code, debug, explore, question, refactor, chat). It picks which checks run and how strict they are.
- **Is the reply claiming completion?** (bool + confidence). It replaces pattern matching when confident.
- **Is the agent stuck?** (on a scale of making progress, circling, stuck).
- **Is this edit risky?** (scale: cosmetic, local, cross-cutting, risky). Anything risky gets the code critic and a stricter "prove it".
- **Does the reply match the diff?** (bool), meaning the summary says what was actually changed.
- **Is the agent guessing instead of asking?** (bool), when the request was unclear.
- **Escalate?** (one of: none, the helper LLM, the advisor). The cheapest judge decides whether a pricier one is worth calling.
- **How hard is the task?** (scale), feeding `inference/difficulty.rs` and routing, so easy turns use a cheaper main model.
- **Should context be condensed now?** (bool), from how much of the history is still relevant.
- **Is this command dangerous?** (bool), a second opinion before an approval card, which raises the card's warning.
- **Is the output noise?** (bool), deciding whether a long tool output is trimmed before the model sees it.

## Cheap LLM tasks (helper model: reads and writes short text)
- **Code critic:** reviews changed hunks for readability, naming, dead code and duplication, with at most 3 findings.
- **De-slop rewrite suggestion:** for a padded hunk, proposes the shorter version, shown to the agent as a hint and never applied directly.
- **Verification planner:** from the diff, names the exact test, build or command that proves the change. The "prove it" nudge uses this.
- **Proof checker:** reads the verification output and says whether it actually proves the claim (for example, the test that ran touches the changed code).
- **Test gap finder:** names a behaviour changed by the diff that has no test.
- **Root-cause check:** after a "fixed", asks whether the change fixed the cause or hid the symptom (caught an error, added a sleep, loosened a check).
- **Commit message and PR summary drafts** that say what the diff does, no more.
- **Turn summary for the person:** one honest line on what was done and what wasn't verified.
- **Convention extractor:** reads `AGENTS.md`, the README and nearby code once per project into a short rules card the critic uses.
- **Failure explainer:** condenses a long failing log into the one line that matters, for the agent.
- **Memory candidates:** facts worth saving after a run, for `crates/memory`.
- **Labelling for training:** marks each ledger entry with the outcome, which makes the Vivianne dataset.

## More features
- **Scope drift:** files changed that have nothing to do with the request.
- **Ask-first detector:** the agent guesses where it should have asked.
- **Dead code left behind:** a function that was replaced but never deleted.
- **Dependency added for a one-liner.**
- **Commit-message honesty:** the message claims more than the diff does.
- **Per-project learned rules:** nudges you accept again and again become project rules.
- **Score per run in Usage:** how often claims were proven.
- **Silent-failure guard:** errors swallowed, empty `catch`, results ignored.
- **Copy-paste detector:** the same block written twice in one run.
- **Over-commenting and over-logging:** comments or log lines that add nothing.
- **API misuse:** calls to functions that don't exist in the project (checked against the symbol index).
- **Secret leak check:** a key or token written into code or a log.
- **Flaky-proof check:** a test passed once after failing, with no change in between.
- **Revert suggestion:** when a run made things worse, point to the checkpoint to go back to.
- **Watch report:** at the end of a run, a short card listing the claims proven, the nudges given, and the nudges ignored.

## Suggested extra features (add later, same seams)
- **Scope drift:** files changed that have nothing to do with the request.
- **Ask-first detector:** the agent guesses where it should have asked.
- **Dead code left behind:** a function that was replaced but never deleted.
- **Dependency added for a one-liner.**
- **Commit-message honesty:** the message claims more than the diff does.
- **Per-project learned rules:** nudges you accept again and again become project rules.
- **Score per run in Usage:** how often claims were proven.

## Beehive: hundreds of subagents without losing context
**Today** (`runtime/src/orchestration/`):
- The `task` tool starts subagents: Vivianne's own, or ACP coding agents.
- The registry allows 6 live by default (at most 16) and keeps 50 finished.
- The team board is off by default, with at most 256 tasks.
- Thread messages stop after 4 hops and 3 levels.
- A subagent's result comes back as plain text cut at 30,000 characters (`subagents.rs`, `MAX_OUTPUT_CHARS`). That cut, plus the limit of 16, is where context is lost.

**Roles** (new `runtime/src/hive/`, built on the registry, the board and the spawner):
- **Queen:** the conversation's own agent. It holds the goal, splits it into a plan, and merges results. It never reads raw worker output, only digests with pointers.
- **Foremen:** subagents that each own one area of the plan and run a squad of at most 16 workers. They resolve their squad's conflicts and report one digest to the queen.
- **Workers:** short, scoped tasks with a write scope from the board. Hundreds can be queued; a global live limit (a setting, larger than 16, still bounded by cost) runs them in waves.

**The comb (lossless context, `hive/comb.rs`):**
- One append-only store per hive under `~/.viv/agent/hives/<id>/` (SQLite plus zstd).
- It holds every transcript in full, plus each agent's findings, decisions, files touched, diffs, open questions and verification results.
- Nothing is cut. Digests point at the full records, and a `comb_read` tool lets any agent fetch the original.
- A new agent's brief is built from the comb: the goal, its task, the decisions so far, the files others are touching, and what has already been tried and failed.
- Write scopes on the board stop two workers from editing the same file. A conflict goes to the foreman.

**Keeper (cheap LLM; drift and memory, `hive/keeper.rs`):**
- Every N steps of each agent, it compares what the agent is doing with its brief and the queen's goal. On drift it nudges that agent, or tells its foreman.
- It writes digests (a running summary per agent, per squad and for the hive), so the queen's context stays small and nothing is lost.
- It refreshes a long-running agent's brief when the comb changes: a decision made elsewhere, or a file now owned by another worker.
- It finds duplicate work across agents and merges it, and spots contradictions between findings.
- It also applies to the single working agent outside a hive: a drift check against the person's request, done by the same keeper.

**System One in the hive:**
- Route each task to a worker kind and model tier (cheap, normal or strong).
- Decide whether a task needs splitting.
- Decide whether a worker is done, stuck or drifting.
- Decide whether two results conflict.
- Decide whether a digest is enough or the queen needs the full record.
- Decide whether to raise a wave or hold back for cost.

**The watch and System One at every layer (one shared view, `hive/sight.rs`):**
- **Shared sight:**
  - Every agent's events (tool calls, results, replies, edits, verification) stream into the comb.
  - The watch checks and System One questions subscribe to that one stream.
  - So they see each worker, each foreman, the queen and the hive as a whole. No layer is hidden from them.
- **Per layer:**
  - The same checks run on each worker: prove it, slop, stuck, drift.
  - On each foreman: are its squad's results consistent, is it covering its whole area, is it waiting on a stuck worker.
  - On the queen: is the plan still covering the goal, is it accepting unproven results, should it re-plan.
- **Across layers:**
  - Watch findings move up and down. A worker's repeated failure becomes a note to its foreman. A pattern across squads becomes a note to the queen. A decision made at the top becomes an updated brief for the workers it affects.
- **Coordination:**
  - System One can act on the hive, not only advise. It can pause, re-route or re-queue a task, move a worker to a stronger model, merge duplicate tasks, and wake the keeper.
  - Every such action is a typed decision with its confidence, logged to the ledger. Actions above a set risk (stopping a squad, dropping work) go to the foreman or queen to confirm.
- **One coordinator loop** (`hive/coordinator.rs`) runs these on a clock and on events, with a per-layer nudge budget, so the agents aren't flooded.

**Guards:** a cost and token budget per hive with a live meter; a kill switch; every hive judgement goes to the watch ledger for training; and results are checked through "prove it" before the queen accepts them.

**App:** a Hive view showing the queen, the foremen, workers grouped by squad and state, the comb's latest digests, drift notes and spend. A thread can be started as a hive.

## Build order
1. The watch: signals, judges, the ledger, and the "prove it", slop and stuck checks. Then the System One questions and the helper-LLM tasks.
2. The comb, and a lossless return path for today's subagents: replace the 30,000-character cut with a digest plus `comb_read`.
3. The keeper: drift for single agents, then for the hive.
4. Hive roles, waves beyond 16, the System One router, budgets.
5. Hive view and settings.

## Critical files
- New: `crates/runtime/src/watch/{mod,signals,judge,ledger}.rs`, `watch/checks/*.rs`, `watch/README.md`.
- `crates/runtime/src/agent.rs`: call the watch at the tool-result and finish seams; remove the fixed "unchecked" reminder in favour of the claim gate.
- `crates/ai/src/ai/{jev,laya}.rs`: no new behaviour, just thin calls from the judge adapters. The `runtime` → `ai` edge already exists; checked by `scripts/check-boundaries.sh`.
- Host, addon, bridge and settings page for the switch; `docs/cli-shape.md`.

## Verification
- **Unit tests per check with scripted histories:** claim with no test, a failing test followed by "fixed", a deleted assertion, a loop of failures, and a padded diff. Each one either fires or stays quiet.
- **Judge fallback:** with Jev and Laya absent, every check still works on heuristics.
- **Agent tests with the `Scripted` provider:**
  - "done" without verifying gets one nudge;
  - "done" after a passing test gets none;
  - the budget caps nudges.
- **Ledger:** lines are written and redacted, and none are written when the log is off.
- `cargo test --workspace`, clippy on the changed crates, `bun scripts/test.ts` for the settings page. Then a real run in the app, where a deliberately unverified "fixed" shows the Watch note.
