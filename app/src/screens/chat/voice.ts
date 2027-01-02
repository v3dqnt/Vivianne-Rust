// Speaking in the message box. Dictation puts words in the draft while the person speaks; live is a spoken conversation
// whose voice hands work to the agent (as an ordinary message in this thread) and speaks what comes back.
import type { VoiceEvent, VoiceKind } from '../../bridge'
import { createState } from '../../ui/state'
import type { ThreadStore } from './store'
import { createCallLog } from './callLog'
import { createTools, type Helpers } from './voiceTools'

export type VoiceMode = 'off' | 'dictating' | 'stopping' | 'live'

export interface VoiceState {
  mode: VoiceMode
  /** The live service has started: until then the call is connecting. */
  ready: boolean
  /** What the person has said in the live conversation so far, this turn. */
  heard: string
  /** What the voice is saying. */
  said: string
}

/** How loud the call is, 0 to 1, and whether it is the voice that is heard and not the person. */
export interface Loud {
  level: number
  voice: boolean
}

export interface VoiceCalls {
  start(kind: VoiceKind, onEvent: (event: VoiceEvent) => void): void
  stop(): void
  answer(callId: string, text: string): void
  report(text: string): void
}

export function createVoice(store: ThreadStore, calls: VoiceCalls, helpers: Helpers | null = null) {
  const log = createCallLog()
  const tools = createTools(store, helpers, text => calls.report(text), log)
  /** The recording of the call, once the host has kept it. */
  let recorded: { id: string; seconds: number } | null = null
  const keepCall = () => {
    if (recorded || !log.empty()) store.saveCall(log.record(recorded?.id ?? null, recorded?.seconds ?? 0))
    recorded = null
  }
  const state = createState<VoiceState>({ mode: 'off', ready: false, heard: '', said: '' })
  const { get, change } = state
  /** How loud the call is, 0 to 1. Kept apart so its many small changes redraw only the waveform, not the message box. */
  const loudness = createState<Loud>({ level: 0, voice: false })
  /** What was in the box when dictation began: the words follow it. */
  let before = ''

  const begin = (kind: VoiceKind, mode: VoiceMode, on: (event: VoiceEvent) => void) => {
    log.reset()
    recorded = null
    try {
      calls.start(kind, on)
      change({ mode, ready: false, heard: '', said: '' })
    } catch (error) {
      store.fail(error instanceof Error ? error.message : String(error))
    }
  }

  const dictated = (event: VoiceEvent) => {
    if (event.kind === 'text' || event.kind === 'final') {
      store.setDraft(before && event.text ? `${before} ${event.text}` : before || event.text)
      if (event.kind === 'final') change({ mode: 'off' })
    } else if (event.kind === 'failed') {
      store.fail(event.message)
      change({ mode: 'off' })
    }
  }

  const spoken = (event: VoiceEvent) => {
    if (event.kind === 'started') change({ mode: 'live', ready: true })
    else if (event.kind === 'recorded') recorded = { id: event.id, seconds: event.seconds }
    else if (event.kind === 'you') {
      log.said('you', event.text)
      change({ heard: get().said ? event.text.trimStart() : get().heard + event.text, said: '' })
    } else if (event.kind === 'said') {
      log.said('vivianne', event.text)
      change({ said: get().said + event.text })
    } else if (event.kind === 'level') loudness.change({ level: Math.min(1, Math.max(0, event.level / 100)), voice: event.voice })
    else if (event.kind === 'call') {
      change({ heard: '' })
      void tools.run(event.name, event.args).then(
        text => calls.answer(event.callId, text),
        error => calls.answer(event.callId, `Failed: ${error instanceof Error ? error.message : String(error)}`),
      )
    } else if (event.kind === 'warned') {
      store.fail(event.message)
    } else if (event.kind === 'closed' || event.kind === 'failed') {
      if (event.kind === 'failed') store.fail(event.message)
      change({ mode: 'off', ready: false })
      loudness.change({ level: 0, voice: false })
      keepCall()
    }
  }

  return {
    snapshot: state.snapshot,
    subscribe: state.subscribe,
    loudness: { snapshot: loudness.snapshot, subscribe: loudness.subscribe },
    /** The mic button: start dictating, or stop and let the last words arrive. */
    toggleDictation() {
      const { mode } = get()
      if (mode === 'dictating') {
        calls.stop()
        change({ mode: 'stopping' })
      } else if (mode === 'off') {
        before = store.snapshot().draft.trim()
        begin('dictation', 'dictating', dictated)
      }
    },
    /** The live button: start a spoken conversation, or end it. */
    toggleLive() {
      const { mode } = get()
      if (mode === 'live') calls.stop()
      else if (mode === 'off') begin('live', 'live', spoken)
    },
  }
}

export type ThreadVoice = ReturnType<typeof createVoice>
