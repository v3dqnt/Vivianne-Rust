# providers/src/acp

Coding agents (Claude Code, Codex, Gemini CLI and others) run as child processes over the Agent Client Protocol on stdio: finding and installing them, the connection, sessions, turns, permissions, and serving Vivianne's own tools back to them over MCP.

`limits.rs` keeps what an agent says is left of the person's plan (Claude only, for now), and `accounts.rs` the account each says it is signed in with.

`auth.rs` (tests in `auth_tests.rs`) signs agents in and remembers it: a turn that answers proves the sign-in, one that fails for want of it forgets it, and a quick check of a remembered agent starts nothing.

`binary.rs` is Cursor, which ships as a program: run from the PATH, or downloaded on request.

`gates.rs` lets one start at a time through for each thread's agent.

`local.rs` finds what of an npm agent is already here (installed, or in npx's cache), so a turn downloads nothing.

`startup.rs` opens the session and starts the turn, so Stop works while the agent is still starting.

`modes.rs` (tests in `modes_tests.rs`) puts the agent in the thread's mode (Plan, Ask or Auto) before each prompt, and sends nothing if a known agent will not take it.

`diffs.rs` reads a tool call's text and file change, and `reply.rs` puts the streamed reply together; `rows_tests.rs` checks what the tool rows say.

`pipes.rs` runs one turn over given pipes, for an agent inside the process (the server's tests).
