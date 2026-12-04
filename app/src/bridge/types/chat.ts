// Written by hand to match `vivianne-host` (`chat/items.rs`, `chat/controller.rs`). Change them together.

export type NoticeKind = 'error' | 'warning' | 'info'

export interface ToolItem {
  id: string
  name: string
  args: unknown
  output: string | null
  is_error: boolean
  details: unknown
}

export type Item =
  | { kind: 'user' | 'assistant' | 'thought' | 'notice'; value: string }
  | { kind: 'tool'; value: ToolItem }
  | { kind: 'alert'; value: [NoticeKind, string] }
  | { kind: 'approval'; value: { id: string; title: string; answer: boolean | null } }

export type ChatUpdate =
  | { kind: 'reset'; value: Item[] }
  | { kind: 'appended'; value: Item }
  | { kind: 'updated'; value: { index: number; item: Item } }
  | { kind: 'running'; value: boolean }
  | { kind: 'title'; value: string }

export interface Sent {
  text: string
  quotes: string[]
  attachments: string[]
  thinking: 'off' | 'low' | 'medium' | 'high'
}
