# vivianne-app-api

The local, versioned API that micro-app processes talk to (ADR 0012, 0013): JSON-RPC 2.0 over a WebSocket on 127.0.0.1. The full message list is in `docs/cli-shape.md` (App API).

- `src/lib.rs`: `API_VERSION`, the `Capability` set and the `Manifest` an app sends.
- `src/wire.rs`: the messages, events and error codes.
- `src/grants.rs`: pairing, approval, the kill switch and revoking, as pure rules over `apps/grants.json`, changed only under `apps/grants.lock` so an app's `hello` can never undo a `viv apps disable`. Only a token's SHA-256 is stored; a wider manifest is recorded and never granted by itself (R4.3); `network` and `write_outside_project` need their own grant.
- `src/audit.rs`: `apps/audit.jsonl`. A call is logged as `asked` before it acts and refused if that line cannot be written; its result (`ok` or the error code's number) follows. A tool run that cannot be logged stops its session.
- `src/broker.rs`: the tools apps offer, and calls in flight to them (timeout, size caps, a departed app fails its calls).
- `src/mcp.rs`: `viv apps mcp`, an MCP server that hands the agent the apps' tools.
- `src/server/`: the server (`mod.rs`), its calls (`calls.rs`), and models, memory and tools (`more.rs`).
- The server itself: It refuses browser handshakes (an `Origin` header) and other `Host`s, checks every call against the grants read fresh from disk, and a watcher stops a switched-off app's runs and connections within half a second. Agents run through a `Runner` it is handed (`vivianne_remote::apps::AppRunner`), always in Ask mode, and an approval is refused, never answered by the app.

How an app connects: read `~/.viv/apps/endpoint.json`, send `hello` with its manifest, keep the `token` the first answer returns, and wait for the person to run `viv apps approve <id> --project <dir>`.

**Not enforced yet:** `network` and `write_outside_project` are recorded and shown, but a session's read-only tools (reading files, web search and fetch) run under the person's own sandbox setting like any other session. Ask mode stops every tool that changes things, and those approvals are refused, so a session can only look.

Models: `model_routing` needs its own `--grant`, and a daily token allowance (100000 by default, `--daily-tokens`) stops an app spending more. Memory: an app's notes are kind `app`, so they never enter every prompt; the agent recalls them, marked as the app's. Approving a new app needs the pairing code it shows (`--code`), so a program that claimed the id first is not approved by mistake. The desktop app serves the API from the start; `viv apps serve` does the same from a terminal. Sessions need `model_routing` too, are charged per model call, may look only inside their folder, and are never learned into memory. Tools: the agent reaches them through `viv apps mcp`; they ask the person before every call.

Not built yet (phase 6 in `docs/architecture.md`): routing an approval to the person in the app instead of refusing it; offering an app's tools only in that app's folders; panels; the permission UI; a spend cap in money rather than tokens; starting the server with the desktop app. Sessions continue (`session_id`) only while the same server runs.

## Boundary and checks

- **May depend on** (R1.1, `scripts/check-boundaries.sh`): no other workspace crate. Used by `remote` (the runner) and `cli` (`viv apps`).
- **State it owns** (R1.6): `~/.viv/apps/` (`grants.json`, `audit.jsonl`, `endpoint.json`). It is handed the home folder, never reads `~/.viv` itself.
- **Check it:** `cargo test -p vivianne-app-api` and `cargo clippy -p vivianne-app-api --all-targets`. Tests use a temporary home and a fake runner, and need no network beyond 127.0.0.1 and no keys (R7.3).
