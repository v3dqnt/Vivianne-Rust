// Speaking in the message box. Dictation puts words in the draft while the person speaks; live is a spoken conversation
// whose voice hands work to the agent (as an ordinary message in this thread) and speaks what comes back.
import type { VoiceEvent, VoiceKind } from '../../bridge'
import { createState } from '../../ui/state'
import type { ThreadStore } from './store'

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

export interface VoiceCalls {
  start(kind: VoiceKind, onEvent: (event: VoiceEvent) => void): void
  stop(): void
  answer(callId: string, text: string): void
}

export function createVoice(store: Pick<ThreadStore, 'snapshot' | 'setDraft' | 'fail' | 'ask'>, calls: VoiceCalls) {
  const state = createState<VoiceState>({ mode: 'off', ready: false, heard: '', said: '' })
  const { get, change } = state
  /** What was in the box when dictation began: the words follow it. */
  let before = ''

  const begin = (kind: VoiceKind, mode: VoiceMode, on: (event: VoiceEvent) => void) => {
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
    else if (event.kind === 'you') change({ heard: get().heard + event.text, said: '' })
    else if (event.kind === 'said') change({ said: get().said + event.text })
    else if (event.kind === 'task') {
      change({ heard: '' })
      void store.ask(event.task).then(reply => calls.answer(event.callId, reply))
    } else if (event.kind === 'closed') change({ mode: 'off', ready: false })
    else if (event.kind === 'failed') {
      store.fail(event.message)
      change({ mode: 'off', ready: false })
    }
  }

  return {
    snapshot: state.snapshot,
    subscribe: state.subscribe,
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
