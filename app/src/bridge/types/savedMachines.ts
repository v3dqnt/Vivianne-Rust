// Settings, Machines. Kept by hand beside `crates/host/src/settings/machines.rs`.

export interface SavedMachine {
  id: string
  label: string
  target: string
  session: string
  enabled: boolean
  badge: string
  status: string
  summary: string
  cached: boolean
}

/** A `Host` from `~/.ssh/config`. */
export interface ConfigHost {
  name: string
  user: string | null
  hostname: string | null
}

/** Where connecting to a machine stands. */
export type MachineCheck =
  | { step: 'ready'; version: string }
  | { step: 'noViv' }
  | { step: 'newHostKey'; fingerprints: string[] }
  | { step: 'changedHostKey' }
  | { step: 'signIn' }
  | { step: 'unreachable'; said: string }

/** What installing viv on a machine would do, shown before anything is changed. */
export interface InstallPlan {
  question: string
  already: string[]
  sha256: string
  source: string
}
