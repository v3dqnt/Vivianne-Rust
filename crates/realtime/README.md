# vivianne-realtime

The Supabase Realtime client for a shared project. It depends only on `vivianne-swarm`.

| File | What it is |
| --- | --- |
| `src/phoenix.rs` | The Phoenix v2 frame: encoder and decoder. The decoder reads network bytes, so it is tested with hostile input. |
| `src/session.rs` | Pure state machine: join, heartbeat, token refresh, reconnect with backoff. No sockets, no clock. |
| `src/link.rs` | The driver: one WebSocket run by the session, and the `Tokens` trait that supplies the sign-in token. |
| `src/rest.rs` | The `swarm_*` functions over PostgREST, called with the person's own token. |
| `src/outbox.rs` | Notes waiting to be sent, kept on disk, replay-safe by id. |

Tests use a local WebSocket server and a local HTTP server; none touches the network (R7.3).

The token comes from the hub: `POST /v1/realtime-token` (the hub signs a 15-minute ES256 token with `role: authenticated` for the signed-in person), asked through `vivianne_hub_client::realtime::RealtimeTokens`. The host forwards that to the `Tokens` trait in `link.rs`.
