// The Memory page. Kept by hand beside `crates/host/src/settings/memory`.

export interface MemoryPage {
  name: string
  question: string
}

export interface MemoryFacts {
  remember: boolean
  tidy: boolean
  extract: boolean
  refuseSecrets: boolean
  entries: number
  tokens: number
  megabytes: number
  pages: MemoryPage[]
}

export interface MemoryHit {
  text: string
  date: string
}

/** The key is never part of it: `hasKey` says only whether one is stored. */
export interface Hindsight {
  enabled: boolean
  url: string
  bank: string
  retain: boolean
  hasKey: boolean
}

export interface Engine {
  prefer: 'local' | 'cloud'
  provider: string
  model: string
  providers: string[]
}
