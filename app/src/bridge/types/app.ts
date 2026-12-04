// What the app around the conversations says. Kept by hand beside `crates/host/src/app`.

export type AppUpdate = { kind: 'lists' } | { kind: 'opened'; value: string }

export interface ThreadRow {
  id: string
  title: string
  running: boolean
  /** Open now; otherwise it is only on disk. */
  open: boolean
}

export interface Folder {
  path: string
  name: string
  current: boolean
  working: boolean
}

export interface Sidebar {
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
