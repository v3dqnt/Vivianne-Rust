// What a page read, kept while the app runs so that coming back to the page shows it at once. A page reads again
// behind what is shown; nothing here is written to disk.

const kept = new Map<string, unknown>()

/** The thing kept under `key`, made by `make` the first time. */
export function keep<T>(key: string, make: () => T): T {
  if (!kept.has(key)) kept.set(key, make())
  return kept.get(key) as T
}

/** What is kept under `key`, if anything. */
export function seen<T>(key: string): T | undefined {
  return kept.get(key) as T | undefined
}

/** Keeps `value` under `key`. */
export function remember(key: string, value: unknown) {
  kept.set(key, value)
}
