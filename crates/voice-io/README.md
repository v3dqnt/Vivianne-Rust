# vivianne-voice-io

The sockets and devices under `vivianne-voice`. One WebSocket per voice session (`src/socket.rs`, tested against a local server) the speaker mix (`src/mix.rs`, pure), the microphone and speaker (`src/devices.rs`, `cpal`), the dictation session over them (`src/session.rs`), and the live conversation (`src/talk.rs`: the echo gate, a duck then a flush when the person talks over the voice, speech kept from before the service is ready, and each moment handed to a recorder). The recorder (`src/recorder.rs`) mixes the person and the voice into one mono track and encodes it as an MP3 on its own thread behind `catch_unwind`, so a fault in the encoder ends the recording and never the call. Its one dependency, `rusty_mp3` (pure Rust, no C, no runtime dependencies, Apache-2.0, pinned), is the reason R6.1 asks for. A live session also says how loud the call is, about thirty times a second: the speaker while the voice plays, the microphone otherwise.

- **May depend on** (R1.1): `voice`.
- **Check it:** `cargo test -p vivianne-voice-io`.
