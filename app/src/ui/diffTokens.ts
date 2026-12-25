// A line of source read into coloured words, and the words that changed inside a pair of lines. The library's code
// element cannot wrap, so a diff draws each word itself (a row of words that wraps between them) and colours it here.
// One line at a time: a string or comment that runs over several lines is coloured only where it starts.
import type { SyntaxTheme } from '@gpuix/react'

export type Kind = 'plain' | 'comment' | 'string' | 'number' | 'keyword' | 'type' | 'function' | 'property' | 'punct'

export interface Word {
  text: string
  kind: Kind
  /** Part of what changed inside a line that was replaced by another. */
  changed: boolean
}

const SLASH = new Set(['rust', 'typescript', 'tsx', 'javascript', 'go', 'java', 'kotlin', 'csharp', 'c', 'cpp', 'swift', 'php', 'css', 'json'])
const HASH = new Set(['bash', 'python', 'yaml', 'toml', 'ruby', 'powershell'])

const KEYWORDS = new Set(
  ('as async await break case catch class const continue crate default defer do else enum export extends false fn for from func function ' +
    'if impl import in interface let loop match mod mut new null nil none of pub return self static struct super switch this throw trait ' +
    'true try type typeof undefined use var void where while with yield def elif except finally lambda pass raise is not and or None True False ' +
    'fi then done esac local echo set unset readonly package namespace public private protected final override').split(' '),
)

const comment = (lang: string) => (SLASH.has(lang) && lang !== 'json' ? '//.*|/\\*.*?\\*/' : HASH.has(lang) ? '#.*' : '(?!)')

/** The words of one line, coloured by `lang` (a name from `lang.ts`); with no language every word is plain. */
export function words(text: string, lang: string | undefined): { text: string; kind: Kind }[] {
  if (!lang || lang === 'text') return [{ text, kind: 'plain' }]
  const pattern = new RegExp(
    `(${comment(lang)})|("(?:[^"\\\\]|\\\\.)*"?|'(?:[^'\\\\]|\\\\.)*'?|\`(?:[^\`\\\\]|\\\\.)*\`?)|(\\b0x[0-9a-f]+\\b|\\b\\d[\\d_.]*\\b)|([A-Za-z_$][\\w$]*)|(\\s+)|([^\\sA-Za-z_$\\d])`,
    'gi',
  )
  const out: { text: string; kind: Kind }[] = []
  for (const m of text.matchAll(pattern)) {
    const [whole, note, string, number, name, , mark] = m
    if (note) out.push({ text: whole, kind: 'comment' })
    else if (string) out.push({ text: whole, kind: /^\s*:/.test(text.slice((m.index ?? 0) + whole.length)) ? 'property' : 'string' })
    else if (number) out.push({ text: whole, kind: 'number' })
    else if (name) {
      const next = text[(m.index ?? 0) + whole.length]
      out.push({ text: whole, kind: KEYWORDS.has(name) ? 'keyword' : next === '(' ? 'function' : /^[A-Z]/.test(name) ? 'type' : 'plain' })
    } else if (mark) out.push({ text: whole, kind: 'punct' })
    else out.push({ text: whole, kind: 'plain' })
  }
  return out
}

/** The span of `after` that differs from `before`: what is left once the same start and the same end are set aside. */
export function changedSpan(before: string, after: string): [number, number] {
  let start = 0
  while (start < before.length && start < after.length && before[start] === after[start]) start++
  let tail = 0
  while (tail < before.length - start && tail < after.length - start && before[before.length - 1 - tail] === after[after.length - 1 - tail]) tail++
  return [start, after.length - tail]
}

/** The words of a line with the span `[from, to)` marked as changed; each word that straddles it is cut at its edges, and
 * a space joins the word before it so the row can break only between words. */
export function marked(text: string, lang: string | undefined, span?: [number, number]): Word[] {
  const out: Word[] = []
  let at = 0
  for (const word of words(text, lang)) {
    const edges = span ? [span[0], span[1]].filter(edge => edge > at && edge < at + word.text.length) : []
    let from = 0
    for (const edge of [...edges.map(edge => edge - at), word.text.length]) {
      const piece = word.text.slice(from, edge)
      const changed = !!span && at + from >= span[0] && at + from < span[1]
      const last = out[out.length - 1]
      // Whitespace is carried on the end of the word before it, so a wrapped row never starts with a gap.
      if (/^\s+$/.test(piece) && last && last.changed === changed) last.text += piece
      // Neighbours of one colour read as one word, so the row breaks only after a space.
      else if (last && last.kind === word.kind && last.changed === changed && !/\s$/.test(last.text)) last.text += piece
      else out.push({ text: piece, kind: word.kind, changed })
      from = edge
    }
    at += word.text.length
  }
  return out
}

/** What each kind of word is drawn in. */
export function paint(kind: Kind, syntax: SyntaxTheme, ink: string): string {
  switch (kind) {
    case 'comment': return syntax.comment ?? ink
    case 'string': return syntax.string ?? ink
    case 'number': return syntax.number ?? ink
    case 'keyword': return syntax.keyword ?? ink
    case 'type': return syntax.typeName ?? ink
    case 'function': return syntax.function ?? ink
    case 'property': return syntax.property ?? ink
    case 'punct': return syntax.punctuation ?? ink
    default: return ink
  }
}
