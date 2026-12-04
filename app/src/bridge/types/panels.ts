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

export interface HistoryFile {
  path: string
  mark: string
  added: number | null
  removed: number | null
  found: boolean
}

export interface MomentRow {
  id: number
  title: string
  when: string
  thread: string | null
  files: HistoryFile[]
}

export interface CommitRow {
  hash: string
  subject: string
  author: string
  when: string
  files: number | null
  added: number | null
  removed: number | null
  merge: boolean
  pull: number | null
}

export type HistoryRow =
  | ({ kind: 'moment' } & MomentRow)
  | ({ kind: 'commit' } & CommitRow)
  | { kind: 'pull'; number: number; title: string; head: CommitRow; members: CommitRow[]; hidden: number; openByDefault: boolean }

export interface WorkFile {
  path: string
  oldPath: string | null
  mark: string
  staged: boolean
  unstaged: boolean
  added: number | null
  removed: number | null
}

export interface HistoryView {
  rows: HistoryRow[]
  work: WorkFile[]
  workError: string | null
  unreadable: string | null
  noMoments: boolean
  noCommits: boolean
  github: string | null
}

export type HistoryPick =
  | { of: 'moment'; moment: number; path: string }
  | { of: 'commit'; hash: string; path: string }
  | { of: 'work'; path: string }

export interface WorkLine {
  id: string
  title: string
  under: string
  stoppable: boolean
}

export interface LastRun {
  title: string
  files: { path: string; mark: string | null; added: number | null; removed: number | null; note: string | null }[]
  more: number
  total: number
  undoable: boolean
}

export interface BackgroundWork {
  said: string
  jobs: WorkLine[]
  subagents: WorkLine[]
  tasks: WorkLine[]
  problem: string | null
  lastRun: LastRun | null
}

/** A piece of a terminal line in one style. A null colour is the interface's own. */
export interface TerminalRun {
  text: string
  fg: string | null
  bg: string | null
  bold: boolean
  underline: boolean
}

export interface KeyPress {
  key: string
  text: string | null
  ctrl: boolean
  alt: boolean
  shift: boolean
}

export type TerminalUpdate = 'redraw' | 'exited'
