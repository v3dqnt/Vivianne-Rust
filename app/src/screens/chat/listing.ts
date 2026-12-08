// Lists and tables read out of the markdown a reply holds, to be drawn by hand (`Lists.tsx`, `Tables.tsx`).

export interface Item {
  /** How far in it is: 0 for the list's own, 1 for one under an item, and so on. */
  depth: number
  /** The number it was written with, for an ordered list; null for a bullet. */
  number: number | null
  /** A task's box, ticked or not; null when it is not a task. */
  done: boolean | null
  text: string
}

const MARK = /^(\s*)([-*+]|\d{1,9}[.)])\s+(.*)$/
const TASK = /^\[([ xX])\]\s+(.*)$/

/** Whether a line starts an item of a list. */
export const isItem = (line: string) => MARK.test(line.replace(/\r$/, ''))

/** The items of a list, in order: nesting from how far each line is indented, a task's box from its `[ ]`, and a line
 * indented under an item that is not itself an item carried on into that item's words. */
export function listOf(source: string): Item[] {
  const items: Item[] = []
  /** The indents of the levels open, so a nested item is one level in however many spaces it was written with. */
  const levels: number[] = []
  for (const raw of source.split('\n')) {
    const line = raw.replace(/\r$/, '').replace(/\t/g, '    ')
    if (!line.trim()) continue
    const mark = MARK.exec(line)
    if (!mark) {
      const last = items[items.length - 1]
      if (last) last.text += ` ${line.trim()}`
      continue
    }
    const indent = mark[1]!.length
    while (levels.length > 0 && indent < levels[levels.length - 1]!) levels.pop()
    if (levels.length === 0 || indent > levels[levels.length - 1]!) levels.push(indent)
    const ordered = /^\d/.test(mark[2]!)
    const task = TASK.exec(mark[3]!)
    items.push({
      depth: levels.length - 1,
      number: ordered ? Number.parseInt(mark[2]!, 10) : null,
      done: task ? task[1] !== ' ' : null,
      text: task ? task[2]! : mark[3]!,
    })
  }
  return items
}

export type Align = 'left' | 'center' | 'right'

export interface Table {
  head: string[]
  align: Align[]
  rows: string[][]
}

/** The cells of one table line, without the pipes at its ends; a `\|` is a pipe in the text. */
function cells(line: string): string[] {
  const text = line.trim().replace(/^\|/, '').replace(/\|$/, '')
  return text.split(/(?<!\\)\|/).map(cell => cell.trim().replace(/\\\|/g, '|'))
}

/** A GFM table, or null when it is not one (no delimiter row under the header). */
export function tableOf(source: string): Table | null {
  const lines = source.split('\n').map(line => line.replace(/\r$/, '')).filter(line => line.trim())
  if (lines.length < 2) return null
  const rule = cells(lines[1]!)
  if (!rule.every(cell => /^:?-{1,}:?$/.test(cell))) return null
  const head = cells(lines[0]!)
  const align = head.map((_, at): Align => {
    const mark = rule[at] ?? ''
    return mark.startsWith(':') && mark.endsWith(':') ? 'center' : mark.endsWith(':') ? 'right' : 'left'
  })
  const rows = lines.slice(2).map(line => {
    const row = cells(line)
    return head.map((_, at) => row[at] ?? '')
  })
  return { head, align, rows }
}
