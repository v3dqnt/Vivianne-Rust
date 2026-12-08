// Settings, Diagnostics and the profile. Kept by hand beside `crates/host/src/settings/diagnostics.rs` and
// `crates/host/src/saved/profile.rs`.

export interface Sharing {
  share: boolean
  endpoint: string
}

export interface Recorded {
  events: number
  since: string
  kinds: { name: string; count: number }[]
  crashes: { time: string; message: string; trace: string[] }[]
}

export interface Profile {
  name: string
  initials: string
  bio: string
  avatar: string | null
  banner: string | null
}

export type PictureKind = 'avatar' | 'banner'

export interface Picture {
  width: number
  height: number
  shape: { aspect: number; outWidth: number; round: boolean }
}
