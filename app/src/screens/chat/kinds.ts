// What kind of thing a tool call is, and so how its row is marked: one table for the whole conversation. Four kinds,
// each with an icon and a hue, so a run of calls reads at a glance: looking (muted), changing (accent), running
// (amber), reaching out (green). A tool is placed by its name; one the table does not know takes the mark the host
// gave it, in the muted hue.
import type { ToolSymbol } from '../../bridge'
import type { IconName } from '../../ui/icon'

export type Kind = 'look' | 'change' | 'run' | 'reach'

export interface Mark {
  kind: Kind
  icon: IconName
}

/** The host's own symbol, for a tool the table does not know. */
const SYMBOLS: Record<ToolSymbol, IconName> = {
  bot: 'bot', dashboard: 'dashboard', file: 'page', file_text: 'file', folder_open: 'folderOpen', github: 'git',
  network: 'network', replace: 'replace', search: 'search', terminal: 'terminal', warning: 'warning',
}

/** Rules in order; the first whose pattern fits the tool's name wins. */
const RULES: [RegExp, Mark][] = [
  [/memory|remember|recall|forget/, { kind: 'reach', icon: 'bookOpen' }],
  [/edit|write|patch|create|delete|rename|move|replace|apply/, { kind: 'change', icon: 'pencil' }],
  [/shell|bash|exec|run|terminal|test|debug|build/, { kind: 'run', icon: 'terminal' }],
  [/web|fetch|browse|http|url|computer|desktop|mcp/, { kind: 'reach', icon: 'explore' }],
  [/agent|task|subagent|council|advisor|plan/, { kind: 'reach', icon: 'bot' }],
  [/git|diff|commit|branch|pull/, { kind: 'look', icon: 'git' }],
  [/grep|search|find|glob|symbol|lsp|references|definition/, { kind: 'look', icon: 'search' }],
  [/^ls$|list|tree|dir/, { kind: 'look', icon: 'folderOpen' }],
  [/read|view|open|cat/, { kind: 'look', icon: 'file' }],
]

export function markOf(name: string, symbol: ToolSymbol): Mark {
  const lower = name.toLowerCase()
  for (const [pattern, mark] of RULES) if (pattern.test(lower)) return mark
  return { kind: 'look', icon: SYMBOLS[symbol] }
}
