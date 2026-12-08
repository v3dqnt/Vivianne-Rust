// Code, drawn two ways. `CodeLines` wraps: a long line goes on under itself, never off to the side; it is for what is
// output and not source (a command's text, an error), and it is not coloured. `CodeCard` is source: coloured by its
// language, which comes from its fence, its file or how it reads, under a label that says which, with a copy button.
// The library's own code block cannot wrap, so a long line of source scrolls across inside its card.
import { useState } from 'react'
import { useWindowSize } from '@gpuix/react'
import { copyText } from '../bridge/panels'
import { IconButton, PressButton } from './button'
import { languageOf } from './lang'
import { useLook } from './theme'
import { codeType, NARROW, syntaxFor, type Fit } from './typeset'
import { Capped, Well } from './well'

/** The window and the look, as the sizes of type want them. */
export function useFit(): Fit {
  const { scale, density } = useLook()
  const { width } = useWindowSize()
  return { narrow: width < NARROW, scale, compact: density === 'compact' }
}

/** The lines of a piece of text, without the line break that ends it. */
const linesOf = (code: string) => code.replace(/\r?\n$/, '').split('\n')

export function CodeLine({ text, color, wash }: { text: string; color?: string; wash?: string }) {
  const { colors, scale } = useLook()
  const { fontSize, lineHeight } = codeType(scale)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', width: '100%', minWidth: 0, flexShrink: 0, ...(wash ? { backgroundColor: wash } : {}) }}>
      <text style={{ color: color ?? colors.ink, fontFamily: 'Consolas', fontSize, lineHeight }}>{text || ' '}</text>
    </div>
  )
}

/** `limit` lines show, and the rest are behind a button. */
export function CodeLines({ code, color, limit }: { code: string; color?: string; limit?: number }) {
  const drawn = linesOf(code).map((line, at) => <CodeLine key={at} text={line.replace(/\r$/, '')} color={color} />)
  if (limit) return <Capped items={drawn} limit={limit} noun="lines" />
  return <div style={{ display: 'flex', flexDirection: 'column', width: '100%', minWidth: 0, flexShrink: 0 }}>{drawn}</div>
}

/** Source in a card: the language over it (and the file, when it came from one), then the lines, coloured. `lang` is what
 * a fence said, `path` the file it came from; either, or the code itself, tells which language to colour it in. `limit`
 * is how many lines show before the rest is behind a button: the card never scrolls inside the page. */
export function CodeCard({ code, lang, path, caption, numbers, limit, notes, testId }: {
  code: string
  lang?: string
  path?: string
  /** Words beside the language: what the code is for. */
  caption?: string
  numbers?: boolean
  limit?: number
  /** Words under the code, from the host. */
  notes?: string[]
  testId?: string
}) {
  const { colors, dark, scale } = useLook()
  const [all, setAll] = useState(false)
  const { id, label } = languageOf(code, lang, path)
  const { fontSize, lineHeight } = codeType(scale)
  const lines = linesOf(code)
  const more = limit !== undefined && lines.length - limit > 2
  const body = (more && !all ? lines.slice(0, limit) : lines).join('\n')
  return (
    <Well
      testId={testId}
      label={label}
      caption={caption}
      notes={notes}
      aside={<IconButton icon="copy" label="Copy the code" box={24} glyph={13} color={colors.inkSubtle} onPress={() => void copyText(code)} />}
    >
      <code
        code={body}
        {...(id ? { language: id } : {})}
        {...(!id && path ? { path } : {})}
        showLineNumbers={numbers ?? false}
        theme={{ appearance: dark ? 'dark' : 'light', codeText: colors.ink, bg: colors.recess, fontMono: 'Consolas', syntax: syntaxFor(dark) }}
        style={{ width: '100%', minWidth: 0, fontFamily: 'Consolas', fontSize, lineHeight, color: colors.ink }}
      />
      {more && (
        <div style={{ display: 'flex', flexDirection: 'row', paddingTop: 6 }}>
          <PressButton kind="quiet" onPress={() => setAll(!all)}>{all ? 'Show fewer lines' : `Show all ${lines.length} lines`}</PressButton>
        </div>
      )}
    </Well>
  )
}
