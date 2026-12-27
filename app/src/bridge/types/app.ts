// What the app around the conversations says. Kept by hand beside `crates/host/src/app`.

/** `opened` is a thread started behind what the person is looking at; `show` one they are to be taken to. */
export type AppUpdate = { kind: 'lists' } | { kind: 'opened' | 'show'; value: string }

export interface ThreadRow {
  id: string
  title: string
  running: boolean
  /** Open now; otherwise it is only on disk. */
  open: boolean
  /** Who started it. Missing from what was saved before this was kept: the person. */
  by?: 'you' | 'superbot' | 'automation'
  /** `needsYou`: it waits for an answer, or failed and nobody has looked. `settled`: its pull request is merged. */
  standing?: 'working' | 'needsYou' | 'settled' | 'idle'
  /** The pull request it made or worked on. */
  pull?: { number: number; state: 'open' | 'merged' | 'closed' } | null
}

export interface Folder {
  path: string
  name: string
  current: boolean
  working: boolean
}

export interface Sidebar {
  /** The latest work sent from the phone, in any folder. */
  phone?: ThreadRow[]
  name: string
  workspace: string
  /** The colour of a banner with no picture, from 0 to 1. */
  hue: number
  banner: string | null
  open: ThreadRow[]
  moreOpen: string | null
  saved: ThreadRow[]
  folders: Folder[]
}

export interface ExportTarget {
  folder: string
  name: string
}
