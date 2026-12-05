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
| `hub` | `viv-hub`, the hosted service for shared projects: `projects` over SQLite, bearer sessions and an HTTP API. Nothing else depends on it. |
| `hub-client` | A person's side of `viv-hub`: the calls, the saved address and the token in the keychain. |
| `sandbox` | Starting, owning and confining other programs. The only crate besides the shell's window glue that uses `unsafe`. |
| `remote` | The machine-to-machine server and client, and `viv acp`, the Agent Client Protocol server. |
| `app-api` | Local versioned API for micro-app processes. |
| `addon` | The `napi-rs` add-on the TypeScript interface (`app/`) loads: bindings over `host`, no logic. |
| `host` | The app's logic with no drawing code: services opened at start, and what both interfaces stand on. |
| `ui-base` | What every screen stands on: the theme, the compiled-in icons, logos and fonts, the shared background runtime, saved interface state and notifications. No screen of its own. |
| `ui-git` | The Git tab: pull requests, Actions, issues and releases on GitHub. (The working tree and the commits are on the Changes page, in `ui-panels`.) |
| `ui-home` | The Home page: projects with their threads, and 24/7 agents. |
| `ui-panels` | The panels beside and under the chat: files, changes, history, the terminal, the browser, the debugger and the trace. |
| `ui-signin` | The sign-in window for a coding agent: it runs the agent's own login in a terminal. |
| `ui-characters` | The 3D mini characters. |
| `ui-settings` | Settings: providers, models, agents, tasks, connections, memory, diagnostics and the rest of the app's preferences. |
| `ui-explore` | Explore: shared projects, to find, join, publish and manage. |
| `ui-usage` | The Usage page: tokens, cache and estimated cost in tables and graphs, and each coding agent's account and limits. |
| `ui-chat` | The chat: the conversation, the message box, the tool calls and the agent set-up behind them. |
| `shell` | GPUI app: window and the other screens. With `ui-base`, the only crates that touch GPUI. |

Dependency direction: `shell` -> `ui-base` -> `runtime` -> `providers`, `tools`, `plugins` -> `core`.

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
  shell --> memory & multiplayer & remote & runtime & providers & tools & telemetry & core & ai & attachments
  cli --> remote & runtime & providers & tools & core & ai & attachments
  remote --> runtime & providers & tools & core & ai & memory
  memory --> tools & core & ai
  multiplayer --> tools & core & ai
  runtime --> providers & tools & core & ai & attachments & context
  attachments --> core
  projects --> core
  hub --> projects
  hub-client --> projects & ai
  shell --> host & hub-client & projects & ui-base & ui-git & ui-home & ui-panels & ui-signin & ui-characters & ui-settings & ui-explore & ui-chat & ui-usage
  addon --> host & core
  host --> core & ai & providers & tools & runtime & memory & multiplayer & remote & telemetry & attachments & projects & hub-client
  ui-base --> host
  ui-git --> ui-base & ai & tools & providers & runtime
  ui-chat --> host & ui-base & ai & core & memory & multiplayer & providers & runtime & telemetry & tools & ui-settings & ui-signin
  ui-explore --> ui-base & hub-client & projects
  ui-usage --> ui-base & ai & providers
  ui-settings --> ui-base & ai & core & providers & remote & runtime & telemetry & tools & ui-panels & ui-signin & ui-characters
  ui-signin --> ui-base & providers & ui-panels
  ui-characters --> ui-base
  ui-panels --> ui-base & tools & runtime & core
  ui-home --> ui-base & core & providers & remote & runtime
  ui-base --> memory & multiplayer & remote & runtime & providers & tools & telemetry & core & ai
  tools --> sandbox
  context --> core
  providers --> core & ai
  telemetry --> ai
  tools
  core
  ai
```

Known gaps between this graph and the documented layering above: `ai` is the real foundation of eight crates though it is not in the original table; `runtime` reads `ai` directly (paths, settings, failure kinds); `core` holds the tool-name lists that decide approvals although `tools` does not depend on `core`; `plugins`, `app-api` and `hub` have no dependents yet; only `hub` depends on `projects`.
