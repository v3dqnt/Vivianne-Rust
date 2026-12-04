// Settings, Automations. Kept by hand beside `crates/host/src/settings` (`automations.rs`, `tasks/`).

export interface AutomationRow {
  id: string
  name: string
  prompt: string
  enabled: boolean
  folder: string | null
  glob: string | null
  cron: string
  nextRun: number | null
  lastRun: number | null
}

export type TaskState = 'enabled' | 'paused' | 'ended'

export interface TaskList {
  rows: {
    id: string
    title: string
    prompt: string
    state: TaskState
    nextAt: number
    queued: boolean
    updatedAt: number
    deliveries: { occurrenceAt: number; deliveredAt: number; thread: string; kept: boolean }[]
  }[]
  total: number
  hasEnded: boolean
}

export interface TaskFields {
  title: string
  prompt: string
  repeat: string
  date: string
  time: string
  every: string
  weekdays: number[]
  monthDay: string
  cron: string
  zone: string
  destination: string
}

export interface TaskForm {
  id: string | null
  seen: number
  fields: TaskFields
  filled: TaskFields
  filledIn: string
}

export interface TaskChoices {
  repeats: { id: string; label: string }[]
  destinations: { id: string; label: string }[]
}
