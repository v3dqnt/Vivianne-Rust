// What the Settings pages show. Kept by hand beside `crates/host/src/settings`.

export interface Reliability {
  autoRetry: boolean
  fallbacks: { provider: string; id: string }[]
  limits: {
    id: string
    label: string
    unit: string
    min: number
    max: number
    default: number
    value: number
    hint: string
  }[]
}

export interface FileAccess {
  current: string
  overridden: boolean
  modes: { id: string; label: string; hint: string; needsOk: boolean }[]
}

export interface Appearance {
  mode: 'dark' | 'light' | 'system'
  scale: number
  density: 'comfortable' | 'compact'
  width: 'narrow' | 'normal' | 'wide'
  visuals: 'helps' | 'always' | 'never'
}

export interface LayoutPage {
  sidebarSide: 'left' | 'right'
  shortcuts: { id: string; label: string; group: string; default: string; keys: string }[]
}
