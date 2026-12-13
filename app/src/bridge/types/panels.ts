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
  /** For a subagent in a hive: it leads a squad. Absent on older lines. */
  foreman?: boolean
  /** For a subagent in a hive: the id of the foreman whose squad it is in. */
  squad?: string | null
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

export type TraceKind = 'user' | 'context' | 'assistant' | 'tool' | 'checkpoint'

export type TraceRow =
  | { row: 'turn'; turn: number; title: string; records: number; folded: boolean }
  | { row: 'record'; index: number; kind: TraceKind; name: string; summary: string; outcome: string; failed: boolean }

export interface TraceBar {
  record: number
  kind: TraceKind
  failed: boolean
  start: number
  width: number
  waited: number
  label: string
}

export interface TraceAsk {
  folded: number[]
  calls: boolean
  search: string
  selected: number | null
}

export interface TracePage {
  rows: TraceRow[]
  turns: number[]
  stripTurn: number
  bars: TraceBar[]
  records: number
  problem: string | null
}

export interface TraceDetail {
  name: string
  facts: string[]
  input: string
  output: string
}

export interface FrameSummary {
  fps: number
  averageMs: number
  p99Ms: number
  worstMs: number
  within120: number
  within144: number
  within60: number
}

export interface LogLine {
  time: string
  category: string
  text: string
}

export type DevServer = { command: string } & (
  | { state: 'stopped' }
  | { state: 'starting' }
  | { state: 'running'; url: string }
  | { state: 'crashed'; error: string }
)
