/** A folder's repository, as the Git, Reviews and Issues pages draw it. Names and titles from GitHub are plain text. */

export type SyncMove = 'pull' | 'push' | 'sync'

export interface RepositoryOverview {
  local: {
    folder: string
    branch: string
    localBranches: number
    ahead: number
    behind: number
    changed: number
    remote: string | null
    githubName: string | null
    githubUrl: string | null
    sync: SyncMove | null
  }
  github: {
    repo: string | null
    pr: { number: number; state: 'open' | 'closed' | 'merged'; draft: boolean; url: string; checks: 'none' | 'running' | 'passing' | 'failing'; failing: string[] } | null
    openPrs: number | null
    openIssues: number | null
    failingRuns: number | null
  }
  attention: 'red' | 'amber' | null
  newPull: { branch: string; base: string; needsPush: boolean } | null
  fixChecks: string | null
}

export interface PullDraft {
  branch: string
  base: string
  needsPush: boolean
  title: string
  body: string
  draft: boolean
}

export interface Listing<T> {
  rows: T[]
  capped: boolean
}

export interface Part<T> {
  rows: T[]
  problem: string | null
}

export interface Said {
  id: number
  who: string
  when: string
  text: string
}

export type PullState = 'open' | 'draft' | 'merged' | 'closed'

export interface PullRow {
  number: number
  title: string
  state: PullState
  author: string
  updated: string
  branch: string
}

export interface PullDetail {
  pull: {
    number: number
    title: string
    state: PullState
    url: string
    author: string
    opened: string
    commits: number
    head: string
    sha: string
    base: string
    added: number
    removed: number
    body: string
  }
  reviews: Part<Said>
  files: Part<{ name: string; status: string; added: number; removed: number; diff: string | null }>
  checks: Part<{ id: number; name: string; status: string; conclusion: string; took: string; url: string }>
}

export interface MergeMessage {
  headline: string
  body: string
  removed: number
  leftAlone: string | null
}

export interface IssueRow {
  number: number
  title: string
  open: boolean
  author: string
  comments: number
  updated: string
  labels: { name: string; color: string }[]
}

export interface IssueDetail {
  row: IssueRow
  url: string
  opened: string
  body: string
  comments: Said[]
  problem: string | null
}

export type RunMove = 'cancel' | 'rerunFailed' | 'rerun'

export interface Stage {
  name: string
  status: string
  conclusion: string
  took: string
}

export interface ActionRun {
  id: number
  title: string
  workflow: string
  number: number
  branch: string
  event: string
  commit: string
  started: string
  url: string
  stage: Stage
  moves: RunMove[]
}

export interface RunDetail {
  run: ActionRun
  jobs: { id: number; url: string; stage: Stage; steps: Stage[] }[]
  problem: string | null
  failedJob: number | null
}

export interface Release {
  id: number
  name: string
  tag: string
  url: string
  published: string
  prerelease: boolean
  draft: boolean
  body: string
  assets: { name: string; url: string; megabytes: number; downloads: number }[]
}

export interface ReviewPane {
  automatic: boolean
  reviewerChosen: boolean
  running: boolean
  guides: boolean
  found: { standing: string; findings: { severity: string; location: string; text: string }[]; failed: string | null } | null
}

export interface Handover {
  thread: string
  text: string
  said: string
}

export interface LinearAssigned {
  issues: { identifier: string; title: string; url: string; state: string; priority: string }[]
  more: boolean
}
