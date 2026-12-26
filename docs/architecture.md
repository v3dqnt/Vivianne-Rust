# Vivianne architecture

## Crates

| Crate | Role |
|---|---|
| `core` | Domain types: threads, messages, plans, memory, attachment references. No I/O. |
| `context` | What is added to a conversation beside the person's words: workspace instruction files, the clock, the tmux pane, mentioned sessions, `@file` completion. |
| `attachments` | Durable images and files attached to messages: content-addressed store, image normalization, request-sized versions. |
| `plugins` | Context, typed services and events, reversible registrations. |
| `providers` | One trait, adapters for OpenAI-compatible, Anthropic, Google, local. |
| `tools` | Shell, browser, desktop control, and the working directory the file and shell tools start from (`workdir`). Background jobs and persistent terminals. |
| `runtime` | The single agent loop for chats and 24/7 agents, saved threads (an append-only log per thread), checkpoints, and the views folded from a thread's history. `orchestration`: subagents (its own and coding agents over ACP) and their shared task board. |
| `projects` | Shared projects: roles and the one permission check, membership and join-request rules, agent-run permissions, audit events. Pure, with storage behind a trait (`docs/plans/projects.md`). |
| `hub` (in `cloud/`, not `crates/`) | `viv-hub`, the hosted service for shared projects: `projects` over SQLite, bearer sessions and an HTTP API. Nothing else depends on it. |
| `swarm` | Many people's agents on one project: the message envelope, presence, claims and leases, conflict prediction and proposals, shared-memory entry checks, the joiner brief, the webhook signature check. Pure (`docs/plans/shared-agents.md`). |
| `realtime` | The Supabase Realtime client: Phoenix frames, the session state machine, the WebSocket driver, the `swarm_*` REST calls, the outbox. Depends on `swarm` only. |
| `bots` | Always-on bots: persona, pacing, limits and what waits for the person. Depends on `core`. |
| `metering` | Prices, money and the budget ledger for cloud model calls: pure rules, no dependencies. |
| `voice` | Speech: audio in the services' format, dictation and live-voice protocol, barge-in. Pure. |
| `voice-io` | The sockets and devices under `voice`: one WebSocket per voice session, the microphone and speaker (`cpal`), the dictation and live sessions. |
| `pointer-win` | The Windows mouse, keyboard and screen behind `pointer`: the only `unsafe` of the two. |
| `pointer` | Acting on the screen by position: the steps a model may ask for, their checks and costs (a port of the design of Opensky). Pure. |
| `facts` | The memory itself (facts, recall, questions, links), with no model, network or app in it, so a computer and the hub run the same code. |
| `hub-client` | A person's side of `viv-hub`: the calls, the saved address and the token in the keychain. |
| `sandbox` | Starting, owning and confining other programs. The only crate besides `addon`'s window glue that uses `unsafe`. |
| `git` | The Git client's engine: commits with their graph, one commit, its diffs, branches and tags, read by running `git` with a deadline, a size limit and nothing the repository names. Parts ported from GitHalo (Apache-2.0, `crates/git/NOTICE`). |
| `lab` | The harness as one value: every number the agent loop works by, grouped by mechanism and seam, and its version, stamped on each reply. Phase 0 of `docs/plans/harness-evolution.md`. No dependencies. |
| `interaction` | Asking the person a question while the agent works: the `ask` tool, questions and answers with options and small diagrams, their checks, and the broker that holds a question open until it is answered. No drawing. |
| `remote` | The machine-to-machine server and client, and `viv acp`, the Agent Client Protocol server. |
| `app-api` | Local versioned API for micro-app processes. |
| `addon` | The `napi-rs` add-on the TypeScript interface (`app/`) loads: bindings over `host`, no logic. |
| `host` | The app's logic with no drawing code: services opened at start, and what the interface stands on. |

Dependency direction: `app/` -> `addon` -> `host` -> `runtime` -> `providers`, `tools` -> `core`.

## Conversation storage and views

A thread is `~/.viv/agent/threads/<id>.jsonl` (see `crates/runtime/src/log.rs`): a header line, then one line per message and per settings change. A save that only adds messages appends; one that shortened the history first keeps the old file as `<id>.g<N>.jsonl.gz`. The format is a chain of versions (`formats.rs`): an older file is carried forward (its source kept as `<id>.v<N>.bak`), a newer one is refused and never written over. One writer per thread holds an OS lock on `<id>.lock` (`lease.rs`).

The agent loop saves before every model request and before a step's tools run, and stops with an error if the save fails (`Agent::set_checkpoint`, fail-closed). Each assistant message carries the time it was added and how long its reply took (`Message::at`, `Message::timing`).

Views are folds over the history, run by a registry and cached beside the thread in `<id>.proj.json` with a digest of the messages they cover (`projection.rs`, `session_stats.rs`). A session log can be exported with secrets removed (`export.rs`, `viv thread export`); quoting a message is plain Markdown (`quotes.rs`). The `working_directory` tool moves where relative paths start, inside the project only, and a resumed run replays the moves from the saved calls. What the original `session` package group has that Vivianne does not is in `session-package-gaps.md`.

## Phases

0. Crate split and event bus; Tauri events/commands become plain calls; new provider adapters; agent merge. Old app still runs on the same backend.
1. GPUI shell: window, title bar, thread tabs, theme. Spike: (a) streaming markdown transcript at 60fps with code, diff, selection; (b) transparent always-on-top click-through overlays on Windows; (c) terminal via `alacritty_terminal`.
2. Chat transcript and composer. **Go/no-go gate.** If chat feels bad in GPUI, stop.
3. Rail: files, preview, terminal, plan view.
4. Home and Settings.
5. 24/7 agents and debugger.
6. Micro-apps: app API, panels schema, permission UI, mermaid and formulas.
7. Cutover: delete Tauri and the web frontend, MSI, updater.

Each phase is gated by `cargo fmt --check`, `cargo clippy -D warnings`, `cargo test --workspace`.

## The crate graph (R8.1)

This is the graph `scripts/check-boundaries.sh` enforces. An arrow means "may depend on".

```mermaid
graph TD
  cli --> hub-client & host & remote & runtime & providers & tools & core & ai & attachments & interaction & app-api & lab
  remote --> runtime & providers & tools & core & ai & memory & app-api
  memory --> tools & facts & core & ai
  multiplayer --> tools & core & ai
  tools --> pointer & pointer-win & sandbox & git
  git --> sandbox
  pointer-win --> pointer
  runtime --> providers & tools & core & ai & attachments & context & interaction & lab
  interaction --> tools
  attachments --> core
  projects --> core
  hub --> projects & facts
  swarm --> projects
  realtime --> swarm
  hub-client --> projects & ai
  addon --> host & core
  host --> core & ai & providers & tools & runtime & memory & multiplayer & remote & telemetry & attachments & projects & hub-client & interaction & realtime & swarm & git & bots
  tools --> sandbox
  context --> core
  providers --> core & ai
  telemetry --> ai
  tools
  ai --> lab
  core
  lab
```

Known gaps between this graph and the documented layering above: `ai` is the real foundation of nine crates though it is not in the original table; `runtime` reads `ai` directly (paths, settings, failure kinds); `core` holds the tool-name lists that decide approvals although `tools` does not depend on `core`; `plugins` and `hub` have no dependents yet; `app-api` is used by `remote` (the runner) and `cli` (`viv apps`); `projects` is used by `hub`, `hub-client` and `host`.
