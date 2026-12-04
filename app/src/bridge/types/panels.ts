// The panels beside a conversation. Kept by hand beside `crates/host/src/panels`.

export interface TreeRow {
  path: string
  name: string
  depth: number
  dir: boolean
  expanded: boolean
  icon: string
  color: number
  letters: string | null
  mark: string | null
}

export interface OpenedFile {
  kind: 'text' | 'markdown' | 'image' | 'unavailable'
  text: string
  facts: string
}

export interface FileDiff {
  patch: string
  added: number
  removed: number
}

export interface FileStanding {
  said: string
  tone: 'subtle' | 'warning' | 'accent' | 'success'
  changes: FileDiff | null
  branch: FileDiff | null
}

export interface OpenApp {
  id: string
  label: string
}
