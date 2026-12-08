// A reply cut at its fenced code blocks, which are drawn apart so their lines wrap, and its running words cut at their
// headings, tables and lists: headings are set in the second typeface (General Sans reads, Quicksand labels), tables and
// lists are drawn by hand (`Tables.tsx`, `Lists.tsx`).
import { isItem } from './listing'

/** `lang` is what the fence named, if anything. */
export type Block = { kind: 'words' | 'heading' | 'table' | 'list' | 'code'; text: string; lang?: string }

/** Running words cut into the paragraphs, the headings, the tables and the lists in them, in order. */
function faces(lines: string[]): Block[] {
  const out: Block[] = []
  let run: string[] = []
  let kind: Block['kind'] = 'words'
  const close = () => {
    if (run.join('').trim()) out.push({ kind, text: run.join('\n') })
    run = []
  }
  for (const line of lines) {
    const next: Block['kind'] = /^ {0,3}#{1,6}\s/.test(line)
      ? 'heading'
      : /^\s*\|/.test(line)
        ? 'table'
        : isItem(line)
          ? 'list'
          : // A list goes on through blank lines and lines indented under an item.
            kind === 'list' && (!line.trim() || /^\s+\S/.test(line))
            ? 'list'
            : 'words'
    // Each heading stands alone; a table, a list and a paragraph run until another begins.
    if (next !== kind || next === 'heading') close()
    kind = next
    run.push(line)
  }
  close()
  return out
}

export function blocks(source: string): Block[] {
  const out: Block[] = []
  let words: string[] = []
  let code: string[] | null = null
  let fence = ''
  let lang = ''
  const said = () => {
    out.push(...faces(words))
    words = []
  }
  for (const line of source.split('\n')) {
    const mark = /^ {0,3}(`{3,}|~{3,})(.*)$/.exec(line.replace(/\r$/, ''))
    if (code === null) {
      if (mark) {
        said()
        fence = mark[1]!
        lang = mark[2]!.trim().split(/\s/)[0] ?? ''
        code = []
      } else words.push(line)
    } else if (mark && mark[1]!.startsWith(fence) && !mark[2]!.trim()) {
      out.push({ kind: 'code', text: code.join('\n'), ...(lang ? { lang } : {}) })
      code = null
    } else code.push(line)
  }
  // A block still being written runs to the end.
  if (code !== null) out.push({ kind: 'code', text: code.join('\n'), ...(lang ? { lang } : {}) })
  said()
  return out
}
