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

/** What a list row says of a pull request's standing, read for every row in one request. Absent when GraphQL was out of reach. */
export interface PullExtra {
  added: number
  removed: number
  files: number
  checks: 'passing' | 'failing' | 'running' | 'none'
  decision: 'approved' | 'changes' | 'required' | 'none'
  /** `no` means conflicts. */
  mergeable: 'yes' | 'no' | 'unknown'
  /** The person was asked to review it. */
  requested: boolean
  /** The person opened it. */
  mine: boolean
}

export interface PullRow {
  number: number
  title: string
  state: PullState
  author: string
  updated: string
  branch: string
  extra?: PullExtra | null
}

/** The pull request list, and who is asking. */
export interface PullsPage extends Listing<PullRow> {
  viewer?: string | null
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
    /** GitHub's word: `clean`, `dirty` (conflicts), `blocked`, `behind`, `unstable`, `unknown`; may be empty. */
    mergeState?: string
  }
  verdict?: { approved: string[]; changes: string[] }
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

export interface IssueLinked {
  pulls: { number: number; title: string; state: 'open' | 'draft' | 'merged' | 'closed' }[]
  branches: string[]
}

export interface IssueRow {
  number: number
  title: string
  open: boolean
  author: string
  comments: number
  updated: string
  labels: { name: string; color: string }[]
  assignees?: string[]
  /** As GitHub wrote them, for sorting. */
  createdAt?: string
  updatedAt?: string
  /** `null` when GitHub could not say what the issue is linked to. */
  linked?: IssueLinked | null
}

/** The issue list, and who is asking. */
export interface IssuesPage extends Listing<IssueRow> {
  viewer?: string | null
}

export interface IssueDetail {
  row: IssueRow
  url: string
  opened: string
  body: string
  comments: Said[]
  problem: string | null
  linked?: IssueLinked | null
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
  found: Found | null
}

export interface ReviewFinding {
  severity: string
  location: string
  text: string
  /** The file the location names, when it names one inside the project. */
  path?: string | null
  /** The line of that file's new side. */
  line?: number | null
}

export interface Found {
  /** The model that reviewed. */
  reviewer?: string
  /** The pull request has newer commits than the ones reviewed. */
  stale?: boolean
  standing: string
  findings: ReviewFinding[]
  failed: string | null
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
