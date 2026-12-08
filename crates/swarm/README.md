# vivianne-swarm

The rules for many people's agents working on one project. The design is `docs/plans/shared-agents.md`. No network, no
disk: the clock and ids are passed in (R1.5), so every rule has a test (R7.2).

- `text.rs`: cleaning and fencing what another member's agent wrote. Text from a teammate is data, never authority (R4.4).
- `envelope.rs`: the one message frame, its decoder and its caps. Hostile input is tested (R3.2); unknown kinds are ignored (R5.3).
- `claims.rs`: claims and leases ("I am working on auth"), overlap, and the decision a database function repeats.
- `conflict.rs`: seeing a clash coming, and a proposed fix that only a person can approve.
- `presence.rs`: who is here, the send throttle and the token bucket that keep a project inside Supabase's limits.
- `memory.rs`: the shared project memory (append-only), its admission checks, and local-versus-shared recall.
- `brief.rs`: what a joining agent is told, capped at 600 tokens.
- `moved.rs`: the note an agent gets when main moves.
- `signature.rs`: checking a GitHub webhook's `X-Hub-Signature-256`.

- **May depend on** (R1.1): `projects` (the role table: `JoinTeam`, `RetractMemory`, `EditBrief`).
- **State it owns** (R1.6): none. Rules only.
- **Check it:** `cargo test -p vivianne-swarm` and `cargo clippy -p vivianne-swarm --all-targets`.
