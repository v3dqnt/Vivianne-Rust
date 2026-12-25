// The Memory page. Kept by hand beside `crates/host/src/settings/memory`.

/** How much one memory holds. */
export interface MemoryAmount {
  facts: number
  notes: number
  megabytes: number
}

export interface MemoryFacts {
  remember: boolean
  extract: boolean
  /** What is known of the person, in every project. */
  you: MemoryAmount
  project: MemoryAmount
}

export interface MemoryHit {
  id: string
  text: string
  date: string
  from: 'said' | 'read' | 'guessed' | 'conversation'
}
