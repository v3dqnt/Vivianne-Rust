// Settings, Phone & devices. Kept by hand beside `crates/host/src/settings/devices.rs`.

export interface DevicesPage {
  /** Who is signed in, or null. With nobody, only `computer.name` says anything. */
  account: string | null
  computer: {
    name: string
    /** Whether it does what a phone sends. */
    works: boolean
    /** `online`: the service heard from it just now. `connecting`: signed in, not heard yet. `away`: the service does not answer. */
    state: 'online' | 'connecting' | 'away'
    /** The job from a phone it is on now, by its conversation's title. */
    doing: string | null
  }
  sync: {
    on: boolean
    /** When conversations were last compared, in milliseconds. Null before the first time. */
    last: number | null
    /** Why the last try failed. */
    problem: string | null
  }
  /** Newest first. */
  phones: { id: string; name: string; since: number }[]
  /** The person's others, not this one; the ones that are on come first. `seen` is in milliseconds. */
  others: { id: string; name: string; cloud: boolean; live: boolean; seen: number }[]
}
