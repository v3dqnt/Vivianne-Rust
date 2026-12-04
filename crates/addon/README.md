# addon

The `napi-rs` add-on the TypeScript interface loads. No logic of its own. Build and test it from `app/`:
`bun run test`.

- `src/lib.rs`: the add-on's runtime, start and shutdown. `src/chat.rs`: a conversation.
