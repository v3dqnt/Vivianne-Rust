// The Providers page. Kept by hand beside `crates/host/src/settings/providers`. No key is part of any of these.

export interface CustomProvider {
  id: string
  name: string
  baseUrl: string
  format: string
  formatLabel: string
  models: { id: string; contextWindow: number }[]
  connected: boolean
}

export interface Providers {
  cloud: { id: string; name: string; connected: boolean; saved: boolean; sourceLabel: string }[]
  custom: CustomProvider[]
}

export interface KeyPool {
  keys: { id: string; label: string; primary: boolean; status: string; cooling: boolean }[]
  strategy: string
  strategies: { id: string; label: string }[]
}

/** What the provider form holds. A blank key keeps the one there is. */
export interface ProviderForm {
  id?: string
  name: string
  baseUrl: string
  format?: string
  key?: string
  models?: { id: string; contextWindow?: number }[]
}

export type Sorter = 'rules' | 'laya' | 'jev'
export type Effort = 'off' | 'low' | 'medium' | 'high'

export interface Routing {
  enabled: boolean
  auto: boolean
  slots: { id: string; label: string; value: string | null }[]
  sorter: Sorter
  /** The person's own conditions, tried in order before the tiers. */
  conditions: { when: string; model: string; thinking: Effort | null }[]
  /** Each message's thinking set by how critical it is. */
  autoThinking: boolean
}

export interface Sorters {
  jevSaved: boolean
  /** A Jev key from TYPESAFE_API_KEY or an older setting. */
  jevElsewhere: boolean
  laya: { installed: boolean; enabled: boolean; running: boolean; installing: boolean; progress: string | null; failed: string | null }
}

export interface TriedRequest {
  level: 'easy' | 'medium' | 'hard'
  by: string
  condition: number | null
  slot: 'easy' | 'medium' | 'hard' | 'custom'
}

export interface AdvisorsPage {
  advisor: string | null
  advisors: { value: string; label: string; keyed: boolean }[]
  members: { kind: 'api' | 'acp'; value: string; name: string }[]
  /** Why the council as written is not in use. */
  problem: string | null
  agents: { id: string; name: string; ready: boolean }[]
  min: number
  max: number
}

export interface AgentSession {
  id: string
  title: string
  cwd: string
  updatedAt: string
}

export interface CodingAgent {
  id: string
  name: string
  description: string
  launcher: string
  available: boolean
  ready: boolean
  signedIn: boolean
  status: string
}

export type AgentAuth =
  | { state: 'signedIn' }
  | {
      state: 'needsSignIn'
      methods: { id: string; name: string; description: string; kind: 'agent' | 'terminal'; command: string | null }[]
    }
  | { state: 'failed'; why: string }

export interface AgentReport {
  steps: { name: string; ok: boolean; seconds: number; detail: string }[]
  reply: string
  trace: string[]
}

/** A media service (fal.ai, Higgsfield): makes images, video and sound for the agent; not a chat provider. */
export interface MediaService {
  id: 'fal' | 'higgsfield'
  name: string
  makes: string
  keyHint: string
  saved: boolean
  fromEnv: boolean
}

export type MediaKind = 'image' | 'video' | 'audio'
/** The model picked for a media kind; null means that kind is off (there are no defaults). */
export interface MediaPick { service: 'fal' | 'higgsfield'; model: string }
export type MediaPicks = Record<MediaKind, MediaPick | null>
