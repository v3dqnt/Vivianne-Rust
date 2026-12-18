# Voice: dictation and live

Status: built end to end: the pure protocol (`crates/voice`), the socket, the sessions and the devices
(`crates/voice-io`, sessions tested against a fake service, devices tested on this PC), the host and napi wiring, and the
composer's mic and live buttons. Nothing has been run against the real OpenAI service yet (it costs money, and the
unverified wire shapes below are the first thing a real run will settle).

## What the person gets
- **Dictation**: the mic button in the composer streams words into the draft while they speak. A realtime
  *transcription* session (`gpt-4o-transcribe` by default) over `wss://api.openai.com/v1/realtime`.
- **Live**: a spoken, interruptible conversation over GPT-Live (`gpt-live-1.1`, `wss://api.openai.com/v1/live/sessions`).
  The voice model hands real work to Vivianne's own agent through one tool, `ask_vivianne`, and says the answer. The
  agent keeps the person's sandbox, approvals and memory, so the voice cannot do anything the chat could not.

## Wire facts and how sure we are
Read from OpenAI's pages on 2026-12-17 by fetch agents; the harness note says some were summaries, not verbatim.
- Verbatim: GPT-Live URL, `session.start` first then wait for `session.started`, `session.input_audio.append`,
  `session.close`, `session.input_transcript.delta`, the `response.event` envelope, `response.item.create` with a
  `function_call_output`, then `response.create`, `session.usage.updated`, the `error` shape. Realtime `session.update`
  for a speech session and the `error` event.
- Constructed from the schema, not an example: the transcription `session.update`, and the event names
  `conversation.item.input_audio_transcription.delta` / `.completed`, `input_audio_buffer.committed`.
- Not documented, so assumed: GPT-Live's function-call nesting is `event.item.{call_id,name,arguments}` inside
  `response.output_item.done`; GPT-Live needs no `OpenAI-Beta` header; `commit` on an empty buffer errors with a code
  containing `commit_empty`.
- Absent from GPT-Live: any speech-started, turn-done or cancel event. So barge-in is detected locally from the
  microphone (`bargein.rs`) and playback is flushed; the model "may keep speaking briefly" afterwards.
- Pricing: $0.05 per active minute, $0.02 standby (`gpt-live-1.1`), plus the backend model's own tokens.

## Decisions
- Both services take 24 kHz mono PCM16, so one capture path serves both (`pcm.rs`).
- The microphone is Rust-side: the UI is gpuix with no Web Audio.
- A Windows loopback echo makes the microphone hear the speakers; while speech plays the barge-in bar is higher.
  Headphones remove the problem.

## Left to do
1. Run both against the real service once, with the person's say-so (it costs money). Expect to fix the "assumed"
   wire shapes above, and the transcription URL (`?intent=transcription`) and `session.update` shape.
2. A settings entry for the voice (and the transcription model); today the voice is `marin` and the model is fixed.
3. A queued message while the agent already runs makes a live task resolve with the earlier run's reply (the store's
   `ask` resolves at the first run end it sees); fix by tagging the run.
