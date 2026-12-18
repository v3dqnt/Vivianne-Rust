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
  /** The voice handed work over: run it, then answer with the same `callId`. */
  | { kind: 'task'; callId: string; task: string }
  | { kind: 'usage'; seconds: number }
  | { kind: 'closed'; reason: string }
  | { kind: 'failed'; message: string }
