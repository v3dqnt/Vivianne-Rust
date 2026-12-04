// A screen's state outside React: read with `useSyncExternalStore`, changed a part at a time.
export function createState<S extends object>(first: S) {
  let state = first
  const listeners = new Set<() => void>()
  return {
    get: () => state,
    snapshot: () => state,
    change(next: Partial<S>) {
      state = { ...state, ...next }
      for (const listener of listeners) listener()
    },
    subscribe(listener: () => void) {
      listeners.add(listener)
      return () => void listeners.delete(listener)
    },
  }
}
