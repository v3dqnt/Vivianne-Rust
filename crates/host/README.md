# host

The app's logic with no drawing in it, so every interface stands on the same tested Rust. It depends on no UI
toolkit and on nothing that binds it to JavaScript.

- `src/services.rs`: the services opened once at start (keys, coding agents, MCP, multiplayer, usage) and closed at quit.
- `src/chat/`: a conversation and its transcript.
- `src/app/`: the projects and threads around the conversations. `src/machines.rs`: other machines.
- `src/settings/`: what the Settings pages show and change.
- `src/saved/`: what the app remembers between launches.
- `src/theme/`: the colours, size and typefaces an interface draws with.
- `src/text.rs`: small words every interface says the same way. `tests/`: whole conversations.
- `src/pairing.rs`: which projects are paired, as multiplayer asks.
