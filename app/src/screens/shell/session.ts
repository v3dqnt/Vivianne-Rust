// The app Rust holds, and who is told when it changes.
import { copyText, openApp, type AppUpdate } from '../../bridge'
import { createThreadStore, type ThreadStore } from '../chat/store'
import type { Page } from './page'
import { createKeys } from './keys'

export function createSession(workspace: string) {
  const listeners = new Set<(update: AppUpdate) => void>()
  const app = openApp(workspace, batch => {
    for (const update of batch) for (const listener of listeners) listener(update)
  })
  const threads = new Map<string, ThreadStore>()
  const fronts = new Set<(id: string) => void>()
  return {
    app,
    /** Keys pressed in the window. */
    keys: createKeys(),
    /** An open thread's state, followed from the first time it is asked for. `null` if it is not open. */
    thread(id: string): ThreadStore | null {
      const known = threads.get(id)
      if (known) return known
      const chat = app.thread(id)
      if (!chat) return null
      const store = createThreadStore(chat, copyText, () => {
        for (const front of fronts) front(id)
      })
      app.listen(id, store.apply)
      threads.set(id, store)
      return store
    },
    /** What the app starts with: a thread to type in (the unsent one left last time, else a new one), and behind it the runs the last close cut off. Home if no
     * thread can be started. */
    begin(): Page {
      try {
        const id = app.firstThread()
        app.offerResumable()
        return { name: 'thread', id }
      } catch {
        return { name: 'home', tab: 'library' }
      }
    },
    close(id: string) {
      app.close(id)
      threads.delete(id)
    },
    /** Told of a thread that asks to be looked at. Returns how to stop listening. */
    onFront(listener: (id: string) => void): () => void {
      fronts.add(listener)
      return () => void fronts.delete(listener)
    },
    /** Returns how to stop listening. */
    onUpdate(listener: (update: AppUpdate) => void): () => void {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
  }
}

export type Session = ReturnType<typeof createSession>
