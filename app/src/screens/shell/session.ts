// The app Rust holds, and who is told when it changes.
import { openApp, type AppUpdate } from '../../bridge'

export function createSession(workspace: string) {
  const listeners = new Set<(update: AppUpdate) => void>()
  const app = openApp(workspace, batch => {
    for (const update of batch) for (const listener of listeners) listener(update)
  })
  return {
    app,
    /** Returns how to stop listening. */
    onUpdate(listener: (update: AppUpdate) => void): () => void {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
  }
}

export type Session = ReturnType<typeof createSession>
