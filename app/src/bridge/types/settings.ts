// What the Settings pages show. Kept by hand beside `crates/host/src/settings`.
import type { Mode } from './chat'

/** The code GitHub's device sign-in has the person enter. */
export interface GithubDevice {
  user_code: string
  verification_uri: string
}

export interface UpdateStatus {
  state: 'idle' | 'checking' | 'current' | 'available' | 'downloading' | 'ready' | 'failed'
  current: string
  latest: string
  notes: string
  date: string
  downloaded: number
  total: number
  file: string
  message: string
}

export type ToolProfile = 'lean' | 'standard' | 'full'

export interface Reliability {
  /** What to do about each kind of failure: tries, waits, and where to go after. */
  rules: {
    id: string
    label: string
    hint: string
    retries: number
    wait: number
    then: string
    models: { provider: string; id: string }[]
    maxRetries: number
    minWait: number
    maxWait: number
  }[]
  toolTuning: boolean
  watch: boolean
  watchLedger: boolean
  profiler: boolean
  hivemind: boolean
  hivemindModel: string
  hivemindRecords: number
  hivemindBytes: number
  reflectOnUse: boolean
  economyTools: boolean
  toolProfile: ToolProfile
  /** How a conversation the person or Superbot starts here asks. Older ones keep theirs. */
  startMode?: Mode
  archiveOldThreads: boolean
  archived: { id: string; title: string; daysLeft: number }[]
  tuningModel: string
  tuned: { tool: string; version: number }[]
  fallbacks: { provider: string; id: string }[]
  limits: {
    id: string
    label: string
    unit: string
    min: number
    max: number
    default: number
    value: number
    hint: string
  }[]
}

export interface FileAccess {
  current: string
  overridden: boolean
  modes: { id: string; label: string; hint: string; needsOk: boolean }[]
}

export interface Appearance {
  mode: 'dark' | 'light' | 'system'
  scale: number
  density: 'comfortable' | 'compact'
  width: 'narrow' | 'normal' | 'wide'
  visuals: 'helps' | 'always' | 'never'
}

export interface LayoutPage {
  sidebarSide: 'left' | 'right'
  shortcuts: { id: string; label: string; group: string; default: string; keys: string }[]
}
