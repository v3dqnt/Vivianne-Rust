# host/src

See `../README.md`.
- `voice.rs`: dictation and live conversation: microphone, speaker and the socket to OpenAI, with events as JSON for the interface. The key comes from the keystore and is never put in an event. One session at a time.
- `work/`: jobs from the phone, done on this computer (or a cloud machine). See its README.
- `sync.rs`: saved conversations and usage kept the same across devices, for `viv sync` and, by itself, for the app. Off until the user turns it on.
