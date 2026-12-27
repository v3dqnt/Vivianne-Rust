// The Superbot page: the same bot as on the phone, with this computer's projects and models to hand work to.
// Kept by hand beside `crates/host/src/superbot`.

export interface SuperbotPage {
  /** What stands in the way of the whole page, worst first. `null` when nothing does. */
  blocked: null | 'signedOut' | 'syncOff'
  /** The account could not be reached just now: what is shown is what was last read. */
  problem: string | null
  /** Whether the bot has a key to think with, and if not, what to do about it in words. */
  key: { ready: true } | { ready: false; why: string }
  conversations: Talk[]
  works: Work[]
  places: Place[]
  projects: Project[]
  models: HandModel[]
}

/** A conversation with the bot, on whichever device it began. */
export interface Talk {
  id: string
  title: string
  at: number
  from: 'phone' | 'here'
  running: boolean
}

/** Somewhere work can be done. */
export interface Place {
  /** `here` for this computer, else the worker's id; `cloud` for a cloud machine, also while none is running. */
  id: string
  name: string
  kind: 'here' | 'computer' | 'cloud'
  /** Why it cannot take work now, in a few words; `null` when it can. */
  why: string | null
}

export interface Project {
  id: string
  name: string
  /** The places that have it. */
  places: string[]
  threads: { id: string; title: string }[]
}

export interface HandModel {
  /** The provider or coding agent it runs on, and what that is called. */
  seat: string
  seatName: string
  id: string
  name: string
  /** Its thinking levels, least first; empty when it has none. */
  thinking: string[]
  /** The places that can run it. */
  places: string[]
}

/** What the person has settled about where and how work is done. What is left out, the bot picks. */
export interface Hand {
  place?: string
  project?: string
  thread?: string
  model?: { seat: string; id: string }
  thinking?: string
}

/** Something the bot handed over. */
export interface Work {
  id: string
  title: string
  at: number
  state: 'queued' | 'running' | 'needsYou' | 'done' | 'failed' | 'stopped'
  from: 'phone' | 'here'
  /** Names, for reading. `project` is `null` for work that belongs to none. */
  place: string
  project: string | null
  model: string | null
  thinking: string | null
  /** The thread of this computer's it runs in, to open. */
  thread: string | null
  /** How it ended or what it does now, in a line. */
  said: string | null
  pull: { number: number; state: 'open' | 'merged' | 'closed' } | null
  ask: WorkAsk | null
  /** It ended, and nobody has looked at that yet. */
  fresh: boolean
}

export interface WorkAsk {
  id: string
  title: string
  /** The whole command, or whatever else the title is too short for. */
  detail: string
  /** What "always for this job" would allow; empty when it may not be offered. */
  always: string
}

export interface KnownFact {
  id: string
  about: string
  text: string
  at: number
  from: 'said' | 'seen' | 'learned'
}

export interface BotApps {
  /** Why there are none to show, in words. */
  problem: string | null
  /** Whether it can search the web, and why not. */
  web: { ready: boolean; why: string | null }
  apps: BotApp[]
}

export interface BotApp {
  id: string
  name: string
  connected: boolean
  /** Whose account, when the service says. */
  account: string | null
}
