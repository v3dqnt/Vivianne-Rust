// Runs of tool calls and reasoning, gathered so a long run of work is one line in the transcript, not a card for each.
import type { Item, ToolSymbol } from '../../bridge'

export type Block = { kind: 'one'; index: number } | { kind: 'cluster'; indices: number[] }

/** A plan presented stands alone: it is what the person is to read, not work to fold away. */
const worked = (item: Item) => (item.kind === 'tool' && item.value.name !== 'present_plan') || item.kind === 'thought'

/** Two or more tool calls and thoughts in a row make a cluster; anything else stands alone. */
export function blocks(items: Item[]): Block[] {
  const out: Block[] = []
  for (let at = 0; at < items.length; ) {
    if (!worked(items[at]!)) {
      out.push({ kind: 'one', index: at++ })
      continue
    }
    const start = at
    while (at < items.length && worked(items[at]!)) at++
    if (at - start === 1) out.push({ kind: 'one', index: start })
    else out.push({ kind: 'cluster', indices: Array.from({ length: at - start }, (_, n) => start + n) })
  }
  return out
}

const NOUN: Record<ToolSymbol, [string, string]> = {
  bot: ['agent', 'agents'], dashboard: ['view', 'views'], file: ['file', 'files'], file_text: ['file', 'files'], folder_open: ['folder', 'folders'],
  github: ['GitHub call', 'GitHub calls'], network: ['request', 'requests'], replace: ['edit', 'edits'], search: ['search', 'searches'],
  terminal: ['command', 'commands'], warning: ['check', 'checks'],
}

/** What a cluster did, in a line: "Thought 2 times · Ran 5 commands", and how many calls failed. */
export function summary(items: Item[]): { text: string; failed: number } {
  const thoughts = items.filter(item => item.kind === 'thought').length
  const groups = new Map<string, { verb: string; symbol: ToolSymbol; count: number }>()
  let failed = 0
  for (const item of items) {
    if (item.kind !== 'tool') continue
    const { verb, symbol } = item.value.header
    const group = groups.get(`${symbol}|${verb}`) ?? { verb, symbol, count: 0 }
    group.count++
    groups.set(`${symbol}|${verb}`, group)
    if (item.value.is_error) failed++
  }
  const parts = [thoughts === 0 ? '' : thoughts === 1 ? 'Thought' : `Thought ${thoughts} times`]
  for (const { verb, symbol, count } of groups.values()) parts.push(`${verb} ${count} ${NOUN[symbol][count === 1 ? 0 : 1]}`)
  return { text: parts.filter(Boolean).join(' · '), failed }
}
