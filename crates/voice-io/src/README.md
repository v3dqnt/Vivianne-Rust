# voice-io/src

- `socket.rs`: one WebSocket, `Authorization: Bearer`, text events in and out; the key never appears in an error.
- `mix.rs`: speech at 24 kHz in, the device's rate and channels out; flushing for barge-in.
- `session.rs`: the two sessions over a `Link`: `dictate` (words for the composer) and `converse` (live: speech out through the mix, barge-in, the voice's tasks out and the agent's answers back). Tested against a fake service.
- `devices.rs`: the real microphone and speaker (`cpal`), each on its own thread. Only `#[ignore]` tests: they need hardware.
