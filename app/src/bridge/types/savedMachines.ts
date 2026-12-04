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
