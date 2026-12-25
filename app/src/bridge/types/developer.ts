/** What the Changes, Reviews and Issues pages ask beyond a repository's own reads. Text from GitHub, Linear or a model is plain text. */
import type { Found } from './repository'

/** The review of the uncommitted changes, and which files' findings are out of date. */
export interface WorkingPane {
  reviewerChosen: boolean
  running: boolean
  found: Found | null
  /** Files whose diff changed since the reviewer read them. */
  outOfDate: string[]
  /** Files the reviewer was shown. */
  files: string[]
  /** Each of them by the fingerprint of its diff as the reviewer saw it. */
  reviewed?: Record<string, string>
}

export interface Spot {
  path: string
  line: number
  /** What it looks like, in words. Never the line's text. */
  kind: string
}

export interface Inspect {
  /** A fingerprint of each changed file's diff, by path. */
  marks: Record<string, string>
  scan: { debug: Spot[]; secrets: Spot[]; more: boolean }
}

export interface FindingItem {
  severity: string
  location: string
  text: string
}

/** What a page asks to have put in a thread. */
export type Ask =
  | { kind: 'findings'; subject: string; reviewer: string; items: FindingItem[] }
  | { kind: 'check'; number: number; id: number; name: string; conclusion: string; url: string }
  | { kind: 'issue'; number: number; title: string; body: string; labels: string[]; url: string; plan: boolean }
  | { kind: 'linear'; identifier: string; title: string; url: string; state: string; priority: string; plan: boolean }
  | { kind: 'line'; path: string; line: number; code: string; note: string }
  | { kind: 'said'; place: string; who: string; text: string }

export interface Message {
  text: string
  said: string
  /** A new thread for it starts in plan mode. */
  plan?: boolean
}

export interface Submission {
  event: 'comment' | 'approve' | 'requestChanges'
  body: string
  /** The commit the person was looking at. */
  head: string
  comments: { path: string; line: number; body: string }[]
}

export interface NewIssue {
  title: string
  body: string
  labels: string[]
  assignees: string[]
}

export interface IssueEdit {
  title?: string
  body?: string
  labels?: string[]
  assignees?: string[]
}
