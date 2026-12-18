// Speaking to Vivianne: dictation into the message box, and a live spoken conversation. One session at a time.
import { native } from './native'
import type { VoiceEvent, VoiceKind } from './types/voice'

export const voice = {
  /** Starts a session. Throws with the reason if it cannot (no OpenAI key, no microphone). */
  start: (kind: VoiceKind, onEvent: (event: VoiceEvent) => void): void => native.startVoice(kind, json => onEvent(JSON.parse(json))),
  /** Stops it. Dictation says its last words first. */
  stop: (): void => native.stopVoice(),
  /** News of work started earlier, for the voice to say. */
  report: (text: string): void => native.reportVoice(text),
  /** What a tool answered, for a `call` event. */
  answer: (callId: string, text: string): void => native.answerVoice(callId, text),
  running: (): boolean => native.voiceRunning(),
}

export type Voice = typeof voice
