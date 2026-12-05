// Written by hand to match `vivianne-host` (`chat/items.rs`, `chat/controller.rs` and `controller/`). Change them
// together.

export type NoticeKind = 'error' | 'warning' | 'info'
export type Mode = 'ask' | 'auto' | 'plan'
export type Thinking = 'off' | 'low' | 'medium' | 'high'

export type ToolSymbol =
  | 'bot' | 'dashboard' | 'file' | 'file_text' | 'folder_open' | 'github' | 'network' | 'replace' | 'search'
  | 'terminal' | 'warning'

export interface ToolHeader {
  symbol: ToolSymbol
  verb: string
  target: string
  chip: [string, 'plain' | 'good' | 'bad'] | null
}

export interface ToolItem {
  id: string
  name: string
  args: unknown
  output: string | null
  is_error: boolean
  details: unknown
  header: ToolHeader
  /** What is under the row; null while the call runs. */
  body: ToolBody | null
}

type Noted<T> = T & { notes: string[] }

export type ToolBody =
  | { kind: 'plain' | 'failed' }
  | { kind: 'read'; value: Noted<{ rows: [number, string][] }> }
  | { kind: 'ls'; value: Noted<{ rows: { depth: number; name: string; is_dir: boolean }[] }> }
  | { kind: 'grep'; value: Noted<{ files: [string, [number, string][]][] }> }
  | { kind: 'glob'; value: { paths: string[]; note: string | null } }
  | { kind: 'search'; value: Noted<{ header: string; hits: { location: string; score: string | null; preview: string[] }[] }> }
  | { kind: 'facts'; value: { facts: [string, string][]; structure: string[] } }
  | { kind: 'clean' | 'unchecked'; value: string }
  | { kind: 'problems'; value: { text: string; error: boolean }[] }
  | { kind: 'diff'; value: { removed: string[]; added: string[] } }

export type Item =
  | { kind: 'user' | 'assistant' | 'thought' | 'notice'; value: string }
  | { kind: 'tool'; value: ToolItem }
  | { kind: 'alert'; value: [NoticeKind, string] }
  | { kind: 'approval'; value: { id: string; title: string; answer: boolean | null } }

export interface Choice {
  value: string
  label: string
  hint: string
  /** This machine cannot hold the limit: commands under it are refused. */
  refused: boolean
}

/** An attached file as the message box shows it. */
export interface AttachedFile {
  path: string
  name: string
  size: string
}

/** How much of a sent message the thread took; the rest stays in the box. */
export type Taken = 'all' | 'words' | 'nothing'

/** A coding agent's own models, and what its button says. */
export interface AgentModels {
  label: string
  current: string | null
  models: { id: string; name: string }[]
}

export interface Choices {
  modes: Choice[]
  access: Choice[]
}

export interface Controls {
  mode: Mode
  sandbox: string | null
  team: boolean | null
}

export interface Figures {
  branch: string | null
  usage: string | null
  plan: string | null
  contextWindow: number | null
}

export interface ModelChoice {
  provider: string
  id: string
  name: string
  contextWindow: number | null
  tools: boolean | null
}

export interface Note {
  tag: string
  title: string
  body: string
  quick: 'nothing' | 'approve_reject' | 'reply'
}

export type ChatUpdate =
  | { kind: 'reset'; value: Item[] }
  | { kind: 'appended'; value: Item }
  | { kind: 'updated'; value: { index: number; item: Item } }
  | { kind: 'running'; value: boolean }
  /** The model is being asked again: which try, of how many. */
  | { kind: 'retry'; value: [number, number] | null }
  | { kind: 'title'; value: string }
  | { kind: 'draft' | 'copy'; value: string }
  | { kind: 'controls'; value: Controls }
  | { kind: 'model'; value: { provider: string; model: string } }
  /** Run `command` in a terminal, ask the agent every few seconds whether it is signed in, then call `signedIn`. */
  | { kind: 'sign_in'; value: { agent: string; name: string; command: string } }
  | { kind: 'figures'; value: Figures }
  | { kind: 'changes'; value: { undoable: boolean; summary: unknown } }
  | { kind: 'notify'; value: Note }
  | { kind: 'front' }

/** A message as it is to be drawn (`chat/shown.rs`). */
export interface Shown {
  voice: 'you' | 'review' | 'app'
  heading: string | null
  quotes: string[]
  body: string
  /** It holds something that is masked until asked for. */
  secret: boolean
  /** What a copy or a quote of it holds. */
  copy: string
}

/** The cards a reply can hold (`chat/cards/`). */
export interface Passages {
  title: string
  chunks: { title: string; body: string; source: string }[]
}

export interface Recommendation {
  question: string
  /** The first is the recommended one. `confidence` is 0 to 3. */
  options: { short: string; body: string; confidence: number }[]
}

export interface Chart {
  kind: 'bar' | 'line' | 'pie'
  title: string
  labels: string[]
  values: number[]
  unit: string
}

export type ReplyPart =
  | { kind: 'text'; value: string }
  | { kind: 'context'; value: Passages }
  | { kind: 'recommendation'; value: Recommendation }
  | { kind: 'chart'; value: Chart }

export interface Sent {
  text: string
  quotes: string[]
  attachments: string[]
  thinking: Thinking
}

export interface Step {
  prompt: string
  askFirst: boolean
}

export interface Suggestion {
  group: string
  label: string
  detail: string
  text: string
  cursor: number
  command: string | null
}

export type Asked =
  | { kind: 'thinking'; value: Thinking }
  | { kind: 'confirm_full_access' | 'pick_files' | 'export' | 'new_thread' }
