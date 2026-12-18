# vivianne-voice-io

The sockets and devices under `vivianne-voice`. One WebSocket per voice session (`src/socket.rs`, tested against a local server) and the speaker mix (`src/mix.rs`, pure). The microphone and speaker devices (`cpal`) are not wired yet.

- **May depend on** (R1.1): `voice`.
- **Check it:** `cargo test -p vivianne-voice-io`.
