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
  /** It works in the person's own browser, through the extension. */
  yours: boolean
  chosen: string
  browsers: string[]
  connected: string[]
  extension: string
}

export interface ComputerPage {
  enabled: boolean
  auto: boolean
  shortcut: string
  program: string | null
  release: FoundRelease | null
}
