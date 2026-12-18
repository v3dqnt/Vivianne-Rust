// The agent's browser and computer use. Kept by hand beside `crates/host/src/settings/operate`.

export interface FoundRelease {
  version: string
  size: string
  sha256: string
}

export interface BrowserPage {
  enabled: boolean
  auto: boolean
  headed: boolean
  allowedDomains: string
  program: string | null
  browser: string | null
  release: FoundRelease | null
}

export interface ComputerPage {
  enabled: boolean
  auto: boolean
  shortcut: string
  program: string | null
  release: FoundRelease | null
}
