# providers/src/acp

Coding agents (Claude Code, Codex, Gemini CLI and others) run as child processes over the Agent Client Protocol on stdio: finding and installing them, the connection, sessions, turns, permissions, and serving Vivianne's own tools back to them over MCP.

`ask.rs` puts one question to an agent on a chosen model and puts the person's saved model back.

`limits.rs` keeps what an agent says is left of the person's plan (Claude only, for now), and `accounts.rs` the account each says it is signed in with.

`auth.rs` (tests in `auth_tests.rs`) signs agents in and remembers it: a turn that answers proves the sign-in, one that fails for want of it forgets it, and a quick check of a remembered agent starts nothing.

`binary.rs` is Cursor and Google Antigravity, which ship as programs: Cursor runs from the PATH if it is there; otherwise each is downloaded on request, from its maker's address only, and Antigravity only if it matches the registry's checksum.

`gates.rs` lets one start at a time through for each thread's agent.

`local.rs` finds what of an npm agent is already here (installed, or in npx's cache), so a turn downloads nothing.

`startup.rs` opens the session and starts the turn, so Stop works while the agent is still starting.
`history.rs` lists an agent's earlier sessions and replays one, for importing it as a thread.

`modes.rs` (tests in `modes_tests.rs`) puts the agent in the thread's mode (Plan, Ask or Auto) before each prompt, and sends nothing if a known agent will not take it.

`diffs.rs` reads a tool call's text and file change, and `reply.rs` puts the streamed reply together; `rows_tests.rs` checks what the tool rows say.

`pipes.rs` runs one turn over given pipes, for an agent inside the process (the server's tests).

`child_env.rs` is the environment an agent starts with: no credentials but its own maker's, and what `agentEnv` names. `lines.rs` reads what it writes, a line at a time, whatever the bytes, up to 64 MB a line.

An agent unused for 20 minutes is ended, and at most four unused ones are kept (`mod.rs`, `retire`); the next message starts it again in the same session. Packages are installed without running their install scripts. A change to a file that decides what runs next (`vivianne_core::guarded`) is asked about even in Auto. What another session of the agent says (a subagent's) is not this turn's; its tool calls are shown.
