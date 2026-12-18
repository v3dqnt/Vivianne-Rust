# voice/src

- `pcm.rs`: the one audio shape both services take (mono 16-bit, 24 kHz, 100 ms base64 frames); resampling and clipping.
- `dictation.rs`: the transcription session's wire shapes and the words-so-far state for the composer.
- `live.rs`: GPT-Live's wire shapes, the one tool (`ask_vivianne`) that hands work to the agent, and pending calls.
- `bargein.rs`: queued playback and the detector that hears the person talk over the model.
