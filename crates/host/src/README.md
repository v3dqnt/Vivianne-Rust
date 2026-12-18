# host/src

See `../README.md`.
- `voice.rs`: dictation and live conversation: microphone, speaker and the socket to OpenAI, with events as JSON for the interface. The key comes from the keystore and is never put in an event. One session at a time.
