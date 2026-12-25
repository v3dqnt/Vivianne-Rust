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

## Built (2026-12-03)

- A quick sign-in check of an agent that answered before asks it nothing; a turn that fails for sign-in forgets that.
- Cursor: an installed `cursor-agent` is run; otherwise Set up downloads the registry's archive from `downloads.cursor.com` only, size capped (the registry gives no checksum), unpacked under `~/.viv/agents/cursor`.
- Reasoning from Vivianne's models and from agents streams into the thread; a line above the message box says what a run is doing and for how long. Reasoning is not saved.
- `/` lists the agent's own commands (Claude's commands, skills and plugin commands among them), remembered between sessions.
- The agent list is kept for half a minute and an old registry is refreshed in the background; picking an agent starts its process.
- Usage: the thread line shows input, output, cache read and written, cost and cache savings, and moves while a run works; the account page shows the same per model and follows new records; Claude's plan limits (state, reset time, share left when it says) show under the composer and on that page.

## Built (2026-12-23)

- Reliability: a byte that is not UTF-8 no longer ends an agent or its log; a line has a longest length; a message the agent never reads ends it after 30 s instead of holding every later one; answers are written off the reading loop, so the two cannot wait on each other; unused agents are ended.
- Security: each agent gets only its own maker's credentials; install scripts do not run; the trace shown to a person has keys taken out; files that decide what runs next are asked about in Auto.
- Every agent is offered the `skill` tool, so it finds the skills and plugin commands of all the others.
- Usage: another session's cost and context are no longer counted as the turn's; a cost in another currency is not read as dollars; the agent's own context fill shows in the thread's line.

## Left, in order

1. **Nothing here has been tried against a real agent**: running one spends the person's plan, and downloading Cursor needs their yes.
2. Every config option of an agent in the picker (mode, effort), live terminal output, subagent transcripts, sign-in forms for MCP servers (`elicitation/create` is declined).
3. Reuse a process for delegated jobs; scan the `npx` cache once.
4. Codex plan limits do not cross ACP; tokens mid-turn aren't in the protocol, so an agent's tokens arrive as each turn ends.
5. Move the fallback version pins after reading the changelogs.

Tests use a fake ACP agent.
