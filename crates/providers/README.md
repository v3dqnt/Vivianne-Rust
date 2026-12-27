# vivianne-providers

What the agent loop sees of a model provider.

- `lib.rs`: the `Provider` trait and the types it speaks (`ChatRequest`, `ChatEvent`, `ToolSpec`).
- `ai_provider.rs`: `AiProvider`, the old provider layer (`vivianne-ai`) as a `Provider`: Anthropic,
  OpenAI chat and responses, Google, and the Vercel AI Gateway. Streams text, hands back complete tool
  calls, and sends the thinking level to the provider.
- `env.rs`: picks a provider and model from environment variables, until Settings and the keychain do.
- `auto.rs`: the model used when nobody picked one, from what the providers listed.

## acp/

Other coding agents (Claude Code, Codex, Gemini CLI, the rest of the Agent Client Protocol registry), run as child
processes over stdio. Ported from the newer working layer on the old repo's `updated-threads` branch: protocol v2 with a
v1 fallback, starting an npx agent straight from npx's cache with `node` (the Windows "not recognized" failure), agents
installed under `~/.viv/agents`, signing in (`auth.rs`), resuming sessions, stop that cancels, closes and finally kills,
and stderr cleaned of secrets. See `acp/mod.rs` for the file map. Not ported: offering Vivianne's own tools to the agent
over MCP, delegating a job to an agent from the agent loop, and answering the agent's forms (they are declined).

Coding agents also get Vivianne's own tools over MCP (`src/acp/own_tools.rs`): a fixed list the app hands in per
turn (recall, remember, list_threads, read_thread, lsp), served either on the agent's own connection (`mcp/connect`,
`mcp/message`, ACP v2) or on a loopback HTTP endpoint behind a bearer token and a loopback `Host` check. A call to a
tool not on the list, or outside a running turn, is refused. The user's own MCP servers are handed over in
`session/new` too. The agent is told what it has (and whether plan mode is on) once, and again only when that changes.

## Boundary and checks

- **May depend on** (R1.1, `scripts/check-boundaries.sh`): `core`, `ai`.
- **State it owns** (R1.6): coding agents installed under `~/.viv/agents`, which agents are ready (`acp-ready.json`), saved agent sessions, and each agent's chosen model (`acp-models.json`).
- **Check it:** `cargo test -p vivianne-providers` and `cargo clippy -p vivianne-providers --all-targets`. Tests read no real `~/.viv` and need no network (R7.3).
