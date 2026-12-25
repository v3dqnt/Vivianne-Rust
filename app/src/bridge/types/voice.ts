// Written by hand to match `vivianne-host` (`voice.rs`). Change them together.

export type VoiceKind = 'dictation' | 'live'

/** What a voice session reports. Dictation says text, then final; live says the rest. */
export type VoiceEvent =
  /** The words so far (they grow and may be corrected). */
  | { kind: 'text'; text: string }
  /** The person stopped and the words are final. */
  | { kind: 'final'; text: string }
  | { kind: 'started' }
  /** What the person said, in pieces. */
  | { kind: 'you'; text: string }
  /** What the voice is saying, in pieces. */
  | { kind: 'said'; text: string }
  /** The voice used a tool: do it, then answer with the same `callId`. */
  | { kind: 'call'; callId: string; name: string; args: Record<string, unknown> }
  /** The service refused one thing; the call goes on. */
  | { kind: 'warned'; message: string }
  | { kind: 'usage'; seconds: number }
  /** How loud the call is, 0 to 100: the voice's speech while it plays (`voice`), the microphone otherwise. */
  | { kind: 'level'; level: number; voice: boolean }
  /** The recording of the call was kept (in the inbox); tell the thread with `saveCall`. Comes before `closed`. */
  | { kind: 'recorded'; id: string; seconds: number }
  | { kind: 'closed'; reason: string }
  | { kind: 'failed'; message: string }
