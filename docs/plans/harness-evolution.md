# Plan: evolve the harness

Goal: one self-improving layer around whatever model the person plugs in. It finds where runs fail, changes the
harness (never the model), and keeps a change only when a measurement says it helped. It joins the pieces that
already improve themselves on their own (tool tuning, the watch, memory's sleep pass, hivemind) under one loop, one
scorecard and one budget.

Status: phase 0 built (`crates/lab`: the numbers of repeats, attempts, masking and compaction as one `Harness` value, its version stamped on every reply as `Timing::harness`; no behaviour change). The mechanism trait waits for phase 2, when the first new mechanism needs one. Phase 1 built: `viv lab eval|compare`, the scorecard in `crates/lab/src/score.rs`, and a 12-task seed suite in `lab/` split by seed (2 search, 3 dev, 7 test, far short of the 30 dev and 60 test planned). Built since, all off or inert by default and none measured yet: candidate harnesses as JSON files naming only what they change (`viv lab eval --harness`, `--parent`, repeat refusal), a run record (`meta.json`), the archive's Pareto front and parent pick (`crates/lab/src/archive.rs`, `viv lab next`), the held-out leakage audit (`audit.rs`, `viv lab audit`), per-model profiles with rollback (`viv lab profile`), and two mechanisms behind flags: tool-call JSON repair (`repair.tool_call_json`, chat-completions path only) and a repeatable unchecked-edits reminder (`stop_gate.max_nudges`). Not built: the proposer loop itself (a frontier agent that reads the archive and writes candidates), loop B's live proxies, and the larger suite. The fix and regression slices wait for loop A, which makes the candidates they slice for; the weights are not settings yet. Written 2026-12-16, after reading the paper and every source it cites (list at the end). It
builds on `self-improvement.md` (2026-11-21, not built) and replaces its proposer and validation steps.

## What the sources say

**The paper** (Niklaus, Hugging Face, July 2026). DeepSeek-V4-Pro was held fixed and a loop rewrote only its
harness. On a held-out split of Harvey's Legal Agent Benchmark, criterion pass rate went from 63.4% to 80.1% and
whole-task success from 0% to 5%. With the same model and judge, other open agent harnesses scored 3.5% to 45%.
The kept mechanisms, in the order they stacked on dev: a prompt playbook (69.0%), tool-call JSON repair (70.8%),
redrafting about the right matter (72.8%), a deterministic step that lands the deliverable where the judge reads it
(79.2%), a finish guard that checks the draft is about the right matter (80.6%), a repetition loop guard (82.7%),
and a best-of-N audit of drafts (83.3%).

**Meta-Harness** (Lee et al., 2026), the method the paper used:
- The proposer is a full coding agent working over a file system of every earlier candidate's code, scores and
  **raw traces**. In one setting it read a median of 82 files per iteration.
- Giving it summaries instead of raw traces lost badly: on text classification, 34.9% with scores and LLM summaries
  against 50.0% with full raw access. This is the most important design fact in this plan.
- The proposer never sees test results.

**The paper's code** (`JoelNiklaus/harness-optimization`, `legal_agent_bench`):
- Each candidate is a copy of the current best plus one mechanism.
- The proposer must check its idea on a fix slice (at least 5 dev tasks it should fix) and a regression slice (at
  least 5 it could break), against cached scores of the current best, before the full gate. It writes
  `pending_eval.json` (hypothesis, changes, fix tasks, regression tasks, evidence) and cites any research it used.
- The full gate is all 24 dev tasks, 3 trials each.
- After each proposer session, a leakage audit scans every tool input and file read for the test split. One hit
  discards the iteration.
- Commit `826f382` made the promotion rule recompute the current best from raw components under the current
  weights. That fixed the stale-score bug.
- Measured noise: the pooled rate's standard deviation is 1.36 points over 3 trials. Single tasks swing by up to 84
  points, mostly when one trial collapses.

**Harvey.**
- Its own harness loop (Artificial Lawyer, April 2026) was a judge with written feedback, then a coding agent that
  clusters failures and edits the harness. On 12 tasks it went from 40.8% to 87.7%. It produced review playbooks,
  stop hooks that validate deliverables before a run ends, structured fact sheets for drafting, and file-conversion
  steps.
- Across models, LAB traces show these correlations (not controlled effects) with all-pass: validate after drafting
  +0.8, verify then revise +1.5, draft with no review -1.2, five or more parallel tool calls in one turn -0.5.
- In the Baseten work, compaction into a written memo every few reads raised criterion pass by 5 to 7 points for
  strong models and barely helped a small one.

**Evolution systems.**
- GEPA (prompts only, frozen weights): a reflector reads traces and rich textual feedback and rewrites one
  instruction. A child is kept only if it improves on a minibatch, and is then scored on held-out validation.
  Parents are chosen by **per-task Pareto**: a candidate is kept if it is best on any task. Greedy best-only
  selection stalled. It used up to 35x fewer rollouts than RL. Merging two candidates sometimes hurt, by up to 10
  points.
- Darwin Gödel Machine (coding agent edits itself): an archive of every working agent, parents sampled by score and
  penalized by child count. Always branching from the latest agent did worse, so old stepping stones matter.
  SWE-bench Verified went from 20% to 50%. It discovered a line-range viewer with string-replace edits, and multiple
  attempts with another model choosing the best. Evaluation was staged: 60 tasks first, 200 only for the top agents.
- AlphaEvolve: an evaluation cascade, where cheap checks drop broken candidates before expensive ones run, and
  edits as diffs inside marked regions.
- ShinkaEvolve: reject a candidate whose code embedding is more than 0.95 similar to one already tried. Every few
  generations, a scratchpad summarizes recent results into advice for the proposer.
- OpenEvolve: an open implementation of these ideas.
- Islands, MAP-Elites grids, model bandits and runs of 80 to 150 generations do not fit an evaluator that costs
  about $100 a run.

**Background ideas.**
- The mismanaged-geniuses hypothesis (Zhang, Li, Khattab): models look weak because of brittle, hand-built
  scaffolds. It is mainly a training thesis, but its rule carries over: do not hard-code one decomposition per model.
- Karpathy's autoresearch is the simplest working loop. The evaluator is read-only, the budget is fixed, one file
  is mutable, git is the ledger with a results table, and at equal scores the simpler change wins.
- The Hugging Face agent glossary separates the **harness** (the code that calls the model, runs tools and decides
  when to stop) from the **scaffolding** (prompt, tool descriptions, context rules). They need different processes:
  code for one, text evolution for the other.

**Lessons for Vivianne**, in order of weight:
1. Measurement first: a frozen dev split, a held-out test split nobody tunes on, three trials, and a margin from
   measured noise. Recompute the current best from raw components. A failed infrastructure call is invalid, not
   zero.
2. The proposer works over **raw traces**, not summaries.
3. Change one thing at a time, then check it in stages: fix and regression slices, then all of dev, then test.
4. Deterministic checks on what a run hands over gave the largest gains. Repair and loop breaking carry across
   model families. Prompt playbooks are model-specific and can hurt other models.
5. Keep an archive and pick parents by per-task Pareto (GEPA, DGM). One greedy line of best candidates stalls.

## What Vivianne has today (checked in the code)

| Piece | Where | Status against the lessons |
|---|---|---|
| Tool tuning | `tools/src/tuning`, `host/src/tuning.rs` | Already one problem and one patch at a time, with offline replay and a ledger so nothing is tuned twice. Judged on the tool's next calls, not on whole runs |
| The watch | `runtime/src/watch` | Nudges ("prove it" when `claims_done`, repeats, weakened tests). A nudge, **not a gate**: a run can still end without its check. Its ledger is off by default |
| Repeats, attempts | `runtime/src/repeats.rs`, `attempts.rs` | Loop breaking with fixed thresholds |
| History repair | `agent.rs` (`history::repair`) | Repairs unanswered calls in the history. **No repair of malformed tool-call JSON** from a provider |
| Resilience | `runtime/src/resilience` | Failure classes and retries: the basis for "infrastructure failure is invalid" |
| Deliverables | `runtime/src/deliverables.rs` (`present`) | Records what was handed over. **Nothing checks it** against what was asked |
| Compaction | `runtime/src/compact.rs` | One summary checkpoint when the window fills; no memo every few reads |
| Threads | `~/.viv/agent/threads/` | Full raw conversations with tool calls and results: the raw traces a proposer needs |
| Hivemind | `runtime/src/hivemind` | Scrubbed records of finished sessions, kept locally |
| Memory sleep | `memory/src/sleep.rs`, `evolve.rs` | Changes memory content, not the harness |

Nothing shares a scorecard, so no piece can tell whether its change made whole runs better.

## Design

Three parts: a **mechanism library** (what can change), a **scorecard** (what counts as better) and **two loops**
(who proposes changes and where they land).

### 1. The mechanism library: fixed seams

The paper's proposer wrote Python freely. Vivianne is compiled and runs on people's machines, so nothing writes
code at runtime. The harness gets fixed **seams**. Each **mechanism** is a small Rust module at one seam, with a
typed parameter schema, a cost in tokens, a version and a switch per model profile.

| Seam | When | Mechanisms (existing moved in; new in italics, with the source that backs it) |
|---|---|---|
| `before_turn` | Building context | Memory recall budget, instructions placement, *task-type playbook* (paper, per model only) |
| `repair_call` | A tool call arrives | Tool-tuning coercions, *malformed tool-call JSON repair* (paper: transferred across families) |
| `after_tool` | A result returns | Truncation and masking, attempts, repeats, *at most N parallel calls per turn* (Harvey: 5+ correlates with failure) |
| `compact` | The window fills, or every N reads | Today's checkpoint, *memo every few reads* (Baseten: +5 to 7 points for strong models; per model) |
| `stop_gate` | The model says it is done | Watch "prove it" turned into a gate, *deliverable check: what was asked for exists, under the asked name and place* (paper, Harvey stop hooks), *verify then revise once* (Harvey traces) |
| `after_run` | The run has ended | *Deterministic landing: move or rename a declared deliverable to where it was asked, no model call* (paper's largest gain), *best-of-N with a chooser* (paper's final mechanism, DGM; off by default for cost) |

The library grows only through review (loop A). The runtime loop (loop B) may only switch mechanisms and set
parameters inside their schema. Permissions, approvals, the sandbox, secrets and limits are outside every seam.

The **harness version** is a hash of switches, parameters, scaffolding text and tool overlays, stamped on every
run.

### 2. The scorecard

**Suites.** The same shape for both:

- **Repo suite** (loop A): folders in `lab/` with a starting workspace, the request and a check. The check is a
  command wherever possible (tests pass, a file exists with the right content). A rubric judge from another model
  family is used only when no command can check the task.
  - Split once with a fixed seed into **search**, **dev** and **test**, three independent sets, as the paper's
    commit `fd3eee3` recommends for new datasets.
  - The proposer may read search and dev traces. Test is held out.
  - Start near 30 dev and 60 test tasks across coding, file work, research and computer use, seeded from tasks
    Vivianne has failed in this repository's history.
- **Personal suite** (loop B): built on the person's machine from their own past runs that ended with a replayable
  check (a failing test that later passed, a broken build that was fixed). It is tier 2 of `self-improvement.md`,
  kept locally.

**The score.**

```
score = check_pass_rate + 0.5 * all_pass_rate - c * million_tokens_per_task
```

- The weights are settings. The loop never changes them.
- Before every comparison, the current best is **recomputed from stored raw components** under the current weights
  (commit `826f382`).
- **Three trials per task.** The margin is the measured noise of three trials, measured once per suite and model
  and stored. The paper used 1 point against a 0.8-point noise.
- **Infrastructure failures are invalid.** A trial that ended in a resilience failure class is retried. If it still
  fails, the task drops out of both sides' average.
- **Ties go to the simpler candidate**: fewer tokens, then less code or text (autoresearch).

**Staged evaluation.** Cheapest first (AlphaEvolve, DGM, the paper's slices):

1. The candidate builds and its unit tests pass.
2. The fix slice and the regression slice, one trial each, against cached scores of the current best.
3. All of dev, three trials, with the promotion rule.
4. Before a merge: test, plus at least two model families.

**Live proxies** for loop B between suite runs: undo used, the request restated, approval denied, the step limit
hit, tests green after the last edit, the change committed and kept. They are never one number: a change that moves
one up and another down is held.

### 3. Loop A, in the repository: evolve mechanisms (code)

The paper's loop, run by maintainers with `viv lab`.

1. **Workspace.** `lab/runs/<candidate>/` holds the code diff, scores per task and trial, and the **raw traces**
   (the thread JSON as saved). The proposer is a coding agent (Vivianne in an isolated worktree, or Claude Code).
   It reads this tree with its own tools: no summaries in between.
2. **Digest.** A generated `lab/HISTORY.md` lists the lineage of kept candidates and the rejected ones with their
   deltas. Every few iterations a scratchpad note collects what has and has not worked (ShinkaEvolve).
3. **Parent.** It starts as the current best, as in the paper. Phase 6 adds the archive: the parent is sampled by
   per-task Pareto with a child-count penalty (GEPA, DGM).
4. **Proposal.** One mechanism or one change to one. Edits stay inside the mechanism modules and their registry
   (marked regions, as in AlphaEvolve). `lab/pending/<id>.json` holds the hypothesis, the change, fix tasks,
   regression tasks, evidence from traces, and research cited.
5. **Novelty.** A proposal whose diff embedding is more than 0.95 similar to one already tried is refused before
   any task runs (ShinkaEvolve).
6. **Gate.** Stages 1 to 3 above. A kept candidate is a commit on the `lab/<tag>` branch: git is the ledger, with
   `lab/results.tsv` as the table (autoresearch).
7. **Leakage audit.** After each proposer session, every tool input and file read is scanned for test paths and
   test task ids. One hit discards the iteration.
8. **Merge.** Stage 4, then an ordinary pull request with the evidence attached, reviewed like any change. A
   mechanism that hurts a family ships switched off for that family.

**Proposer rules**, compiled into its prompt (from the paper's `SKILL.md`): one mechanism per iteration aimed at a
failure seen in traces; copy then edit, never edit an earlier candidate or the evaluator; never read test; no task
names or ids in code; prefer deterministic code for anything a check can decide; prefer deleting prompt text to
adding it.

**Operational hardening** (from the paper's appendix): the proposer session resumes after recoverable interruptions
and stops cleanly on expired credentials. Rollout processes are killed as a group. A run that stops can be resumed
without repeating finished trials.

### 4. Loop B, on the person's machine: tune data per model

Runs while the app is idle, under the scheduler in `host/src/tuning.rs` (quiet time, a daily cap, a lock file, and
a starting run drops the call in flight).

1. **Label.** Rule detectors and the watch ledger flag runs. No summaries are fed onward: the proposer reads the
   flagged threads themselves.
2. **Propose**, one of three kinds:
   - **Switch or parameter**: turn a mechanism on for this model's profile, or change a parameter inside its schema.
   - **Scaffolding text**, GEPA-style. A reflector reads the failing runs' traces and their textual feedback (the
     check's output, the watch's reason) and rewrites one prompt section or tool description for **this model's
     profile only**. Candidates are kept in a per-task Pareto pool, not a single line. Merging candidates stays off
     until a check shows it helps.
   - **Tool overlay**: through today's tool-tuning path, unchanged.
3. **Check.** On a minibatch of the personal suite first, then the rest, three trials, with the same margin rule.
   Then watch live proxies, like the tool-tuning ledger's `Watching` state.
4. **Apply.** Default **Suggest**: a card with the change, its scores and links to the runs behind it. Accepting
   creates a new harness version. Rollback is one click, and an automatic rollback fires when live proxies fall
   below the previous version's.

A playbook or scaffolding change never moves to another model without its own check (the paper's Nemotron result).
GEPA saw one prompt carry over between models, so carrying one over is allowed as a proposal, but always checked.

### 5. How the existing pieces fold in

- **Tool tuning**: its ledger (`Open`, `Watching`, `Fixed`, `Rejected`, `Abandoned`) becomes the ledger for every
  proposal, keyed by signature. It becomes loop B's third proposal kind.
- **The watch**: its "prove it" becomes a `stop_gate` mechanism, so a run cannot end claiming done without a check
  having run (switchable per model). Its ledger supplies labels.
- **Repeats, attempts, compaction, truncation**: move behind seams with today's numbers as parameters, with no
  behaviour change in phase 0.
- **Threads and hivemind**: threads are the raw traces. Hivemind's scrub runs before any trace leaves a person's own
  loop.
- **Memory sleep**: stays separate (it changes content, not the harness), and shares the idle scheduler and budget.

## Where it lives

- `crates/lab` (new): seams and the mechanism trait, the registry, the harness version, the scorecard, suites, the
  staged evaluator, the proposal ledger (moved from `tools/src/tuning/ledger.rs`), and the leakage audit. No UI. Model
  calls come in as a function from the caller, as in `memory`. The new crate edge goes in
  `scripts/check-boundaries.sh` and `docs/architecture.md` (R1.1).
- `runtime`: calls the seams in the agent loop. A `Harness` value replaces the constants spread across `prompt.rs`,
  `compact.rs`, `history.rs`, `repeats.rs` and `attempts.rs`.
- `cli`: `viv lab eval`, `viv lab propose`, `viv lab report`, `viv lab rollback`, listed in `docs/cli-shape.md`
  (R5.1).
- `lab/` at the repository root: suites (`search/`, `dev/`, `test/`), the split seed, `HISTORY.md`, `results.tsv`
  and `pending/`. `test/` is outside the proposer's workspace and covered by the leakage audit.
- `app`: a Lab page with versions, scores, proposals with their evidence and runs, and rollback.

## Phases

| Phase | Ships | Changes behaviour |
|---|---|---|
| 0. Seams | `crates/lab`, the mechanism trait, existing mechanisms behind seams with today's numbers, the version stamped on runs | No |
| 1. Scorecard | Repo suite with three splits, `viv lab eval`, staged evaluation, three trials, measured noise, invalid infrastructure trials, raw-component rescoring | No |
| 2. First mechanisms | Tool-call JSON repair, the deliverable stop gate, deterministic landing, the watch as a gate. Each proven on dev and test on two families | Yes, through review |
| 3. Loop A | Run workspace with raw traces, `HISTORY.md`, `pending/<id>.json`, novelty check, leakage audit, resumable proposer | Through review |
| 4. Loop B, look | Labels, proposals shown but not applied; tool tuning moved onto the shared ledger | No |
| 5. Loop B, apply | Personal suite, per-model profiles, GEPA-style scaffolding proposals with a Pareto pool, Suggest cards, rollback | Opt in |
| 6. Archive | Loop A keeps every candidate and samples parents by per-task Pareto with a child-count penalty | Through review |

Phase 2 is likely the largest gain, as in the paper and in Harvey's loop: plain checks on what a run hands over.

## Costs

- **Loop A:** the paper spent $120 to $160 per 24-task dev run with three trials, using a judge. Command checks cost
  only the agent's rollouts, and staging means most candidates stop at the slices, at about a fifth of a full run
  (an estimate).
- **Loop B:** uses the person's own model under a monthly cap shown on the Lab page.

## Risks

- **Overfitting dev.** Three splits, the leakage audit, no task names in code, the test split and the two-family
  check before merge.
- **Reward hacking.** The evaluator and checks are outside the editable region and read-only to the proposer, and
  the audit catches reads of test.
- **Noise taken for a gain.** Three trials, a margin from measured noise, raw-component rescoring, and invalid
  infrastructure trials.
- **Prompt bloat.** The score charges for tokens, and ties go to the simpler candidate.
- **Self-modification.** At runtime only data inside a schema changes. Code changes go through review.
- **Privacy.** The personal suite and traces stay on the machine, scrubbed as hivemind does.

## Checked after the first reading (2026-12-16)

- **`legal_agent_bench/agents/`** exists, with 27 mechanism files. Five were read in full:
  - `toolcall_json_repair.py` mends unparsable tool-call arguments before each turn. It strips leaked tags, closes truncated strings and brackets, and leaves valid JSON alone.
  - `loop_circuit_breaker.py` adds a one-turn reminder after 16 identical calls in a row.
  - `deliverable_finish_guard.py` nudges up to 3 times when the model stops with no substantial file in `output/`, then lands a declared deliverable from a near-named file.
  - `output_completion_gate.py` nudges up to 2 times when `output/` is empty, then copies declared names.
  - `self_review_revise.py` runs a 16-turn QC pass that defaults to "make no changes".

  None of the five does compaction. The other 22 files and three subfolders were not opened.
- **Meta-Harness:**
  - A harness is a single Python file. Each evaluated candidate gets a directory holding its source, scores and traces.
  - The proposer reads them with `grep` and `cat`, a median of 82 files per iteration.
  - Table 3 (section 4.1) confirms the result: a median of 50.0 with raw traces, against 34.9 with scores and summaries and 34.6 with scores only.
- **physics-intern** loaded. It is a hand-designed nine-role scaffold with adversarial review, fresh context on every call, and a git-tracked state. It reaches 31.4% on CritPt with Gemini 3.1 Pro, against 17.7% one-shot. The gain depends on the model. It does no automated harness search, so its only design input here is "review costs about as much as the work".
- **LAB run artifacts:**
  - Each run is a folder `results/<area>/<task>/<model>/<timestamp>/` holding `config.json`, `transcript.jsonl`, `metrics.json`, `output/`, `scores*.json` and `report.html`.
  - `metrics.json` records the finish reason, finish metadata and tool counts.
  - The per-line fields of `transcript.jsonl` and the score keys are not documented, and no published runs were found.
- **Harvey's trace effects** are confirmed as observational. They are average differences between runs that did and did not show a behaviour, across model families, with no ablations and no sample sizes:
  - revising after a check: +1.5
  - drafting without review: −1.2
  - validating after a draft: +0.8
  - five or more tool calls in one turn: −0.5

  They stay candidates to test.

## Decisions (2026-12-16)

1. Loop A runs on demand on the maintainer's machine.
2. The proposer is a frontier coding agent, with any judge from another family.
3. The repo suite mixes three sources: the seed tasks, tasks Vivianne failed in this repository's history, and a slice of a public benchmark. All are split by the fixed seed.
4. Loop B observes at install and starts suggesting once the personal suite has enough tasks.

## Sources

| Source | Used for |
|---|---|
| Niklaus 2026, "Don't Train the Model, Evolve the Harness" (Hugging Face) | The whole approach, kept mechanisms, promotion rule, noise, hardening |
| Lee et al. 2026, Meta-Harness, arXiv 2603.28052 | Raw traces over summaries, file-system proposer |
| `JoelNiklaus/harness-optimization` (README, `SKILL.md`, `meta_harness.py`, commits 826f382, bd46bac, fd3eee3) | Proposer rules, slices, `pending_eval.json`, leakage audit, rescoring, three splits |
| Zhang, Li, Khattab 2026, The Mismanaged Geniuses Hypothesis | Why the harness is worth searching; no fixed decomposition |
| Agrawal et al. 2025, GEPA, arXiv 2507.19457 | Reflective text evolution, per-task Pareto, minibatch gate, merge caution |
| Karpathy 2026, autoresearch | Read-only evaluator, git ledger, results table, simplicity tie-break |
| Lange et al. 2025, ShinkaEvolve, arXiv 2509.19349 | Novelty rejection, scratchpad |
| Novikov et al. 2025, AlphaEvolve, arXiv 2506.13131 | Evaluation cascade, marked edit regions |
| Sharma 2025, OpenEvolve | Open implementation; islands judged too costly here |
| Zhang et al. 2025, Darwin Gödel Machine, arXiv 2505.22954 | Archive, child-count penalty, staged eval, discovered agent tools |
| Hugging Face 2025, Agent Glossary | Harness and scaffolding as separate targets |
| Artificial Lawyer 2026, Harvey harness engineering | Stop hooks, deliverable validation, failure clustering |
| Harvey 2025, LAB introduction, initial results, Baseten post-training | Rubric design, trace correlations, memo compaction |
| LEXam, PLawBench, CritPt, Humanity's Last Exam, physics-intern | Read; benchmarks only, no design input |
| Anthropic Fable 5 announcement | Read; no legal benchmark result in it |
| Anthropic and DeepSeek pricing pages; Pereyra's post on X | Not read; the paper's figures are used as given |
