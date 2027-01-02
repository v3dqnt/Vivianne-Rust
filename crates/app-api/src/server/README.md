# server

The app API server, split by job:

- `mod.rs`: binding 127.0.0.1, the endpoint and host token files, the handshake check (no browser `Origin`, only a loopback `Host`), each connection's loop, and the kill switch's watcher.
- `calls.rs`: the message handler: app answers to tool calls, `hello`, the grant check, the audit line written before a call acts, and agent sessions.
- `more.rs`: models, project memory, the tools an app registers, and the host side `viv apps mcp` uses. These run as tasks of their own, so a connection keeps reading while they wait.
- `tests.rs`, `tests_more.rs`: end to end over a real socket, with fake runners and a temporary home.
