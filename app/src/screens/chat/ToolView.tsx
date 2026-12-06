// What is under a tool call's row, one view per shape the host reads the result into. Every view sits in a box that
// holds itself to a modest height and scrolls.
import type { ReactNode } from 'react'
import type { ToolBody } from '../../bridge'
import { CodeLines } from '../../ui/code'
import { Icon } from '../../ui/icon'
import { radius, useLook } from '../../ui/theme'

/** Tallest a view gets before it scrolls. */
const TALL = 260
const GUTTER = 44

export function ToolView({ id, body, output }: { id: string; body: ToolBody; output: string }) {
  const { colors } = useLook()
  return (
    <div testId={`tool-body-${id}`} style={{ display: 'flex', flexDirection: 'column', maxHeight: TALL, overflowY: 'scroll', minWidth: 0, padding: 12, borderRadius: radius.surface, backgroundColor: colors.recess }}>
      <Inside body={body} output={output} />
    </div>
  )
}

/** A line of the box: plain words, or code. A long one wraps. */
function Line({ children, color, mono = true, wide, wash }: { children: string; color?: string; mono?: boolean; wide?: number; wash?: string }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, ...(wide ? { width: wide, flexShrink: 0 } : { flexShrink: 1 }), ...(wash ? { backgroundColor: wash, paddingLeft: 6, paddingRight: 6, borderRadius: 2 } : {}) }}>
      <text style={{ color: color ?? colors.ink, fontSize: 12 * scale, ...(mono ? { fontFamily: 'Consolas' } : {}) }}>{children}</text>
    </div>
  )
}

const Across = ({ gap = 12, indent = 0, children }: { gap?: number; indent?: number; children: ReactNode }) => (
  <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', flexShrink: 0, width: '100%', minWidth: 0, gap, paddingLeft: indent }}>{children}</div>
)

const Down = ({ gap = 0, children }: { gap?: number; children: ReactNode }) => (
  <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', minWidth: 0, gap }}>{children}</div>
)

function Notes({ notes }: { notes: string[] }) {
  const { colors } = useLook()
  return notes.map((note, at) => (
    <div key={at} style={{ display: 'flex', flexShrink: 0, paddingTop: 6 }}>
      <Line mono={false} color={colors.inkMuted}>{note}</Line>
    </div>
  ))
}

function Numbered({ number, text }: { number: number; text: string }) {
  const { colors } = useLook()
  return (
    <Across>
      <Line wide={GUTTER} color={colors.inkSubtle}>{String(number)}</Line>
      <Line>{text || ' '}</Line>
    </Across>
  )
}

function Inside({ body, output }: { body: ToolBody; output: string }) {
  const { colors } = useLook()
  const muted = colors.inkMuted
  switch (body.kind) {
    case 'plain':
    case 'failed':
      return (
        <div role="document" aria-label={output} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
          <CodeLines code={output} color={body.kind === 'failed' ? colors.danger : colors.ink} tall={TALL - 20} />
        </div>
      )
    case 'read':
      return (
        <Down>
          {body.value.rows.map(([number, text]) => <Numbered key={number} number={number} text={text} />)}
          <Notes notes={body.value.notes} />
        </Down>
      )
    case 'ls':
      return (
        <Down gap={2}>
          {body.value.rows.map((row, at) => (
            <Across key={at} gap={6} indent={row.depth * 16}>
              <Icon name={row.is_dir ? 'home' : 'page'} color={muted} size={14} />
              <Line mono={false}>{row.name}</Line>
            </Across>
          ))}
          <Notes notes={body.value.notes} />
        </Down>
      )
    case 'grep':
      return (
        <Down gap={10}>
          {body.value.files.map(([path, hits], at) => (
            <Down key={at} gap={2}>
              <Across gap={8}>
                <Line>{path}</Line>
                <Line mono={false} color={muted}>{String(hits.length)}</Line>
              </Across>
              {hits.map(([number, text], line) => <Numbered key={line} number={number} text={text.trimEnd()} />)}
            </Down>
          ))}
          <Notes notes={body.value.notes} />
        </Down>
      )
    case 'glob':
      if (body.value.paths.length === 0) return <Line mono={false} color={muted}>No files found</Line>
      return (
        <Down gap={2}>
          {body.value.paths.map((path, at) => (
            <Across key={at} gap={6}>
              <Icon name="page" color={muted} size={14} />
              <Line>{path}</Line>
            </Across>
          ))}
          <Notes notes={body.value.note ? [body.value.note] : []} />
        </Down>
      )
    case 'search':
      return (
        <Down gap={12}>
          {body.value.hits.map((hit, at) => (
            <Down key={at} gap={3}>
              <Across gap={8}>
                <Line>{hit.location}</Line>
                {hit.score !== null && <Line mono={false} color={muted}>{`score ${hit.score}`}</Line>}
              </Across>
              {hit.preview.map((line, n) => <Line key={n} color={muted}>{line}</Line>)}
            </Down>
          ))}
          <Notes notes={body.value.notes} />
        </Down>
      )
    case 'facts':
      return (
        <Down gap={4}>
          {body.value.facts.map(([label, value], at) => (
            <Across key={at}>
              <Line mono={false} wide={110} color={muted}>{label}</Line>
              <Line>{value}</Line>
            </Across>
          ))}
          {body.value.structure.length > 0 && <div style={{ display: 'flex', height: 6, flexShrink: 0 }} />}
          {body.value.structure.map((line, at) => <Line key={at}>{line}</Line>)}
        </Down>
      )
    case 'clean':
      return (
        <Across gap={8}>
          <Icon name="ok" color={colors.success} size={16} />
          <Line mono={false}>{body.value}</Line>
        </Across>
      )
    case 'unchecked':
      return <Line mono={false} color={muted}>{body.value}</Line>
    case 'problems':
      return (
        <Down gap={3}>
          {body.value.map((problem, at) => <Line key={at} color={problem.error ? colors.danger : colors.ink}>{problem.text}</Line>)}
        </Down>
      )
    case 'diff':
      return (
        <Down>
          {body.value.removed.map((line, at) => <Line key={`-${at}`} color={colors.danger} wash={colors.diffRemoved}>{`- ${line}`}</Line>)}
          {body.value.added.map((line, at) => <Line key={`+${at}`} color={colors.success} wash={colors.diffAdded}>{`+ ${line}`}</Line>)}
        </Down>
      )
  }
}
