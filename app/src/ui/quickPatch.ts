// A file's diff made ready for the renderer's own diff element, which draws a line in one piece: five times quicker to
// scroll than a line of words, but its lines never wrap and all of it is coloured before it is first drawn.
import type { DiffLine } from './diffLines'

/** A line longer than this is cut: the box is as wide as its longest line. */
const CUT = 2000
/** With more lines than this it is not coloured. Colouring takes about a tenth of a millisecond a line, all at once. */
export const COLOURED = 2000

export interface QuickPatch {
  patch: string
  /** The longest line, in characters. */
  columns: number
  added: number
  removed: number
  coloured: boolean
}

const cut = (text: string) => {
  if (text.length <= CUT) return text
  // Not between the two halves of one character.
  const end = /[\ud800-\udbff]/.test(text[CUT - 1]!) ? CUT - 1 : CUT
  return `${text.slice(0, end)} … ${(text.length - end).toLocaleString('en')} more characters`
}

/** How many columns `text` takes: a tab four, and what is not Latin two at the most. */
function columnsOf(text: string) {
  let columns = 0
  for (let at = 0; at < text.length; at++) {
    const code = text.charCodeAt(at)
    columns += code === 9 ? 4 : code > 0x2e80 ? 2 : 1
  }
  return columns
}

/** `lines` of the one file at `path`, written out as a patch again. */
export function quickPatch(lines: DiffLine[], path: string): QuickPatch {
  const coloured = lines.length <= COLOURED
  // Only the language is read from the name. The header it is written in is kept out of sight.
  const name = path.slice(path.lastIndexOf('/') + 1).replace(/[^\w.-]/g, '_')
  const file = coloured ? name : 'plain'
  const out = [`diff --git a/${file} b/${file}`, `--- a/${file}`, `+++ b/${file}`]
  let columns = 0
  let added = 0
  let removed = 0
  let inHunk = false
  for (const line of lines) {
    if (line.kind === 'file') continue
    if (line.kind === 'hunk') {
      inHunk = true
      out.push(line.text)
      continue
    }
    // What git says over the lines (a new file, a rename) is said beside the file's name already.
    if (!inHunk) continue
    if (line.kind === 'note') {
      out.push(`\\ ${line.text}`)
      continue
    }
    if (line.kind === 'added') added++
    if (line.kind === 'removed') removed++
    const text = cut(line.text)
    columns = Math.max(columns, columnsOf(text))
    out.push((line.kind === 'added' ? '+' : line.kind === 'removed' ? '-' : ' ') + text)
  }
  return { patch: `${out.join('\n')}\n`, columns, added, removed, coloured }
}
