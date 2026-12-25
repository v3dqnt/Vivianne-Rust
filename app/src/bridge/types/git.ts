// The Git client's history: what the engine (`crates/git`) hands out.

export type GitScope = { of: 'all' } | { of: 'current' } | { of: 'ref'; name: string }

/** How much there is to show. The rows themselves stay in Rust. */
export interface GitExtent {
  /** Goes up when rows already drawn may no longer be right. */
  version: number
  /** Rows to show: every commit read, or the ones a search found. */
  shown: number
  loaded: number
  /** The oldest commit has been read. */
  ended: boolean
}

export interface GitRef {
  /** `head` is what is checked out. */
  kind: 'head' | 'branch' | 'remote' | 'tag'
  name: string
}

/** A lane of the graph, and which of the eight colours it is drawn in. */
export type GitLine = [lane: number, colour: number]

export interface GitCell {
  node: number
  colour: number
  /** A line comes into the commit from the row above. */
  joined: boolean
  through: GitLine[]
  parents: GitLine[]
}

export interface GitRow {
  oid: string
  parents: string[]
  author: string
  /** `2026-01-31`. */
  day: string
  at: number
  refs: GitRef[]
  subject: string
  cell: GitCell
}

export interface GitListed extends GitRef {
  /** The whole name, for a scope. */
  full: string
}

export interface GitFile {
  path: string
  from: string | null
  mark: string
  added: number | null
  removed: number | null
}

export interface GitDetails {
  oid: string
  parents: string[]
  author: string
  email: string
  at: number
  /** Who made the commit, when that is someone else. */
  committer: string | null
  committedAt: number
  subject: string
  body: string
  files: GitFile[]
  /** All changed files, listed or not. */
  count: number
}

export interface GitPatchAsk {
  oid: string
  path: string
  from?: string | null
  /** The parent to compare with; the first when none is given. */
  parent?: string | null
  whole?: boolean
  ignoreSpace?: boolean
}

export interface GitPatch {
  text: string
  /** The diff goes on past what is shown. */
  cut: boolean
}
