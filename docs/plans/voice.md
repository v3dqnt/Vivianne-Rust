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
- A Windows loopback echo makes the microphone hear the speakers. The gate (`crates/voice/src/bargein.rs`) learns how
  loudly the speaker comes back through the microphone from what has been played, counts nothing as the person until
  400 ms of speech has played, and replaces what may be echo with silence, holding it for up to 320 ms and releasing it
  if it turns out to be the person. A short sound only lowers the voice; speech that goes on takes the turn and the
  old reply is dropped. Headphones pass everything. The old fixed bar cut the voice off at its own echo.
- What is said before the service is ready is kept (up to 150 blocks) and sent just before the first sound, then up to
  three times faster than real time, so the start of a sentence is not lost. The microphone channel holds about ten
  seconds, and the socket sends without batching small messages.
- The voice's tools are `crates/voice/src/tools.rs` (names, arguments, and the rule that auto mode and approving a plan
  need the person's own words since the agent last reported) and `app/src/screens/chat/voiceTools.ts` (doing it and
  answering from what the app shows afterwards). A task handed to the agent is answered as started at once; its result
  is told to the voice when it arrives. The result goes in as `session.thinking.append` and `session.instructions.append`
  with a null `delegation_id`, which the docs list as accepting that.
- A call is recorded: the microphone and the voice mixed into one mono track, encoded to MP3 on its own thread, kept
  under `~/.viv/agent/media/calls/<thread>/` with a JSON of the words and tasks, and shown as a card in the thread.

- The socket opens while the microphone and speaker are still being set up, so a call starts as soon as the slower of
  the two is ready.
- The mode, model and thinking level stay on screen during a call and apply to the agent's next task.
- The call is drawn as light out of the message box's top edge (`app/src/screens/chat/wave.ts`), painted as pixels and
  sent straight to an `<img>`. An `<svg>` is tinted with one colour and every new source is kept: redrawn at 20 frames a
  second it grew the app by about 9 MB a second. The loudness is taken from what the speaker is playing, since the
  service sends speech faster than it plays.

## Left to do
1. Run both against the real service once, with the person's say-so (it costs money). Expect to fix the "assumed"
   wire shapes above, and the transcription URL (`?intent=transcription`) and `session.update` shape.
2. A settings entry for the voice (and the transcription model); today the voice is `marin` and the model is fixed.
3. The echo gate's thresholds, the three-times catch-up and the instruction/thinking append for results are unmeasured
   against the real service; tune them from a real call.
4. A call made in a thread nothing has been typed in is not saved with it (empty threads are not saved).
