# crates

Dependency direction: `host` -> `runtime` -> `providers`, `tools`, `plugins` -> `core`.

| Crate | Role |
|---|---|
| `core` | Domain types, no I/O |
| `plugins` | Context, services, events, reversible registrations |
| `providers` | Model provider trait and adapters |
| `tools` | Agent tools (shell, browser, desktop control) |
| `runtime` | The one agent loop |
| `lab` | The harness as one value (every number the loop works by) and its version |
| `facts` | What is remembered, the same code on a computer and in the hub |
| `projects` | Shared projects: roles, membership and permission rules |
| `hub` | `viv-hub`, the service that stores and serves them |
| `hub-client` | A person's side of that service |
| `bots` | How an always-on bot behaves and what keeps it safe (no I/O beyond its own files) |
| `metering` | What a model call costs and whether a plan can pay for it (no I/O) |
| `voice` | Speaking to Vivianne: audio frames, dictation, live voice (no I/O yet) |
| `voice-io` | Voice sockets and audio devices |
| `pointer-win` | The Windows driver for `pointer` (mouse, keyboard, screen) |
| `pointer` | Steps on the screen by position: checks and costs (no I/O yet) |
| `sandbox` | Starting and confining other programs; the only crate with OS-level `unsafe` |
| `git` | The Git client's engine: history, commits, diffs, branches (no interface) |
| `app-api` | API for micro-app processes |
| `cli` | `viv`, headless chat through `runtime` |
| `host` | The app's logic, with no drawing code |
| `addon` | Bindings over `host` for the TypeScript interface |

Layout of each crate: `Cargo.toml`, `README.md`, `src/` (with its own `README.md`).
