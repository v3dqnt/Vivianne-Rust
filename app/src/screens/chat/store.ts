// One open thread as the screen sees it. Rust sends what changed; this keeps it, so a thread that is not on screen
// misses nothing.
import type { openApp, ChatUpdate, Controls, Item } from '../../bridge'

type Calls = NonNullable<ReturnType<ReturnType<typeof openApp>['thread']>>

export interface ThreadState {
  items: Item[]
  running: boolean
  controls: Controls
  model: string | null
  /** What is in the message box. */
  draft: string
  problem: string | null
}

export function createThreadStore(chat: Calls) {
  let state: ThreadState = { items: chat.items(), running: false, controls: chat.controls(), model: null, draft: '', problem: null }
  const listeners = new Set<() => void>()
  const change = (next: Partial<ThreadState>) => {
    state = { ...state, ...next }
    for (const listener of listeners) listener()
  }
  const attempt = (work: () => void) => {
    try {
      change({ problem: null })
      work()
      return true
    } catch (error) {
      change({ problem: error instanceof Error ? error.message : String(error) })
      return false
    }
  }

  /** The stream starts at the thread's first update, so it rebuilds the transcript on top of nothing it repeats. */
  function apply(batch: ChatUpdate[]) {
    let items = state.items
    const next: Partial<ThreadState> = {}
    for (const update of batch) {
      if (update.kind === 'reset') items = update.value
      else if (update.kind === 'appended') items = [...items, update.value]
      else if (update.kind === 'updated') items = items.map((item, index) => (index === update.value.index ? update.value.item : item))
      else if (update.kind === 'running') next.running = update.value
      else if (update.kind === 'controls') next.controls = update.value
      else if (update.kind === 'model') next.model = update.value.model
      else if (update.kind === 'draft') next.draft = update.value
    }
    change({ ...next, items })
  }

  return {
    apply,
    snapshot: () => state,
    subscribe(listener: () => void) {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
    setDraft: (draft: string) => change({ draft }),
    /** Sends what is typed. It stays in the box if it is refused. */
    send() {
      const text = state.draft.trim()
      if (!text) return
      if (attempt(() => chat.send({ text, quotes: [], attachments: [], thinking: 'medium' }))) change({ draft: '' })
    },
    stop: () => attempt(() => chat.cancel()),
    answer: (id: string, allow: boolean) => attempt(() => void chat.answer(id, allow)),
    setMode: (mode: Controls['mode']) => attempt(() => chat.setMode(mode)),
  }
}

export type ThreadStore = ReturnType<typeof createThreadStore>
