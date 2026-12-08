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

export interface Routing {
  enabled: boolean
  auto: boolean
  slots: { id: string; label: string; value: string | null }[]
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
