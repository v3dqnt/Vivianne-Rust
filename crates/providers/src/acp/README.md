# providers/src/acp

Coding agents (Claude Code, Codex, Gemini CLI and others) run as child processes over the Agent Client Protocol on stdio: finding and installing them, the connection, sessions, turns, permissions, and serving Vivianne's own tools back to them over MCP.

`limits.rs` keeps what an agent says is left of the person's plan (Claude only, for now).

`binary.rs` is Cursor, which ships as a program: run from the PATH, or downloaded on request.

`pipes.rs` runs one turn over given pipes, for an agent inside the process (the server's tests).
