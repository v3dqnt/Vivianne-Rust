# The ACP layer and usage tracking

Asked 2026-12-03: make the ACP layer faster; make every function of the other coding agents (Claude plugins and commands among them) available and invocable from Vivianne; support at least Claude Code, Codex and Cursor; track usage in real time for coding agents and Vivianne's own models, with input, output and cached tokens, cache savings and the plan limits left.

## What was found

- Claude plugins, skills, commands and hooks **already load**: the Claude adapter (read in the installed 0.100.0) sets `settingSources: ["user", "project", "local"]`. Vivianne stores `available_commands_update` (`providers/src/acp/info.rs`) and nothing reads it, so nothing can be picked or invoked.
- The adapter forwards Claude's rate-limit events as `usage_update` with `_meta["_claude/rateLimit"]`. Vivianne ignores that. How much is used is reported only near a limit ([issue](https://github.com/anthropics/claude-code/issues/50518)); the reset time and status are the dependable parts.
- **Cursor never appears**: its [registry](https://cdn.agentclientprotocol.com/registry/v1/latest/registry.json) entry ships binaries only, and `from_registry` runs only `npx` and `uvx`. 21 of the 46 entries are binary only. Cursor's entry gives `cursor-agent acp` and no checksum for Windows.
- Versions behind the registry: Claude adapter 0.99.1 pinned in the fallback (0.100.0 installed, 0.114.0 listed), Codex 2.5.0 (2.13.0 listed).
- Codex plan limits do not cross ACP ([issue](https://github.com/agentclientprotocol/codex-acp/issues/227)); check the 2.13.0 release notes before saying more.
- Per-turn tokens come in the prompt answer, from a [draft](https://agentclientprotocol.com/rfds/end-turn-token-usage) proposal; mid-turn there is only context fill and cumulative cost ([usage_update](https://agentclientprotocol.com/rfds/session-usage)). Cursor is reported to send neither ([forum](https://forum.cursor.com/t/cursor-acp-doesn-t-seem-to-return-token-usage-in-promptresponse-usage/160395)).
- Not verified: Cursor's own ACP documentation (its address redirected elsewhere when fetched).

## Slices, in order

1. **No quota spent by a sign-in check** (S). The quick check can send a real question when an agent is picked (`auth.rs`). Skip it when the agent already reported it is signed in.
2. **Commands** (M). A `/` menu in the composer from the agent's commands (also read them from the `session/new` and `resume` answers); choosing one sends `/name args`. That covers Claude commands, skills, plugin commands and `/plugin`.
3. **Cursor** (S then M). Run an installed `cursor-agent acp`; then install the registry's binary on the person's yes: only `downloads.cursor.com`, size capped (the registry gives no checksum for it), and the whole process tree ended on Windows.
4. **Speed** (M). Keep the agent list in memory and refresh it in the background; start the agent when it is picked; reuse a process for delegated jobs; scan the `npx` cache once.
5. **Usage** (M). Tell the UI of each record as it is written; show input, output, cache read and write, and savings = read x (input price - read price) - write x (write price - input price), unknown when a price is unknown; Claude's limit status and reset time; agents' cost labelled as the API equivalent, not money charged.
6. **The rest of each agent** (M to L). Every config option in the picker (mode, effort), thoughts, live terminal output, subagent transcripts, sign-in forms for MCP servers (`elicitation/create` is declined today).
7. **Versions**: move the fallback pins after reading the changelogs.

Tests use a fake ACP agent; running a real one spends the person's plan.
