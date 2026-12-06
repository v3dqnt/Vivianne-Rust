// Other machines, as Home shows them. Kept by hand beside `crates/host/src/machines.rs`.

export interface Machine {
  id: string
  label: string
  /** `! auth`, `! error`, or nothing. */
  badge: string
  status: string
  /** What is shown is what it last said: dim it, and take no input. */
  cached: boolean
  threads: { id: string; title: string; state: string }[]
  runs: { threadId: string; text: string; waiting: { id: string; title: string } | null }[]
  panes: { id: string; agent: string; state: string; screen: string }[]
}
