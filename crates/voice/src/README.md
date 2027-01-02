# voice/src

- `pcm.rs`: the one audio shape both services take (mono 16-bit, 24 kHz, 100 ms base64 frames); resampling and clipping.
- `dictation.rs`: the transcription session's wire shapes and the words-so-far state for the composer.
- `live.rs`: GPT-Live's wire shapes, pending tool calls, and the report of work that finished later.
- `tools.rs`: the tools the voice has, the check on each call, and what needs the person's own words (auto mode, approving a plan).
- `bargein.rs`: queued playback, and the gate that tells the person from the speakers' echo: what to send, when to lower the voice, when the turn is theirs.
