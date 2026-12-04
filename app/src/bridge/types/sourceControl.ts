// Settings, Source control. Kept by hand beside `crates/host/src/settings/source_control`.

export interface ModelPick {
  provider: string
  model: string
}

export interface SourceControlPage {
  projects: { key: string; name: string }[]
  overrides: boolean
  removeAgentCredits: boolean
  writing: 'conventions' | 'plain'
  followTemplates: boolean
  writer: ModelPick | null
  reviewer: ModelPick | null
  automaticReview: boolean
  reviewThread: 'author' | 'new'
  github: boolean
  reviewGuides: boolean
}

export type SourceControlSwitch = 'removeAgentCredits' | 'followTemplates' | 'automaticReview' | 'github' | 'reviewGuides'

export interface SourceControlTool {
  name: string
  version: string | null
  said: string
  about: string
  install: { command: string; terms: string } | null
}

export interface SourceControlTools {
  versionControl: SourceControlTool[]
  hosts: SourceControlTool[]
}
