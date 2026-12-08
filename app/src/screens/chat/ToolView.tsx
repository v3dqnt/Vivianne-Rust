// What is under a tool call's row, one view per shape the host reads the result into. Every view sits in a `Well` (`ui/well.tsx`):
// one frame, one set of offsets, and a long list shows its first rows and offers the rest.
import { useState, type ReactNode } from 'react'
import type { ReviewBody, ToolBody } from '../../bridge'
import { PressButton } from '../../ui/button'
import { CodeCard, CodeLines } from '../../ui/code'
import { Icon } from '../../ui/icon'
import { guess } from '../../ui/lang'
import { useLook } from '../../ui/theme'
import { LEADING, TYPE } from '../../ui/typeset'
import { Capped, Well } from '../../ui/well'

/** Rows a view shows before the rest are behind a button (`ui/well.tsx`). */
const SHOWN = 12
const GUTTER = 44

/** The program a call ran, when it ran one: a command line, or code the agent wrote and executed. */
function program(name: string, args: unknown): { code: string; lang: string | undefined } | null {
  const given = (args ?? {}) as { command?: unknown; code?: unknown }
  if ((name === 'shell' || name === 'bash') && typeof given.command === 'string' && given.command.trim()) {
    // A command is shell by nature: a guess only tells PowerShell from the rest.
    return { code: given.command, lang: guess(given.command) === 'powershell' ? 'powershell' : 'bash' }
  }
  if (name === 'run_code' && typeof given.code === 'string' && given.code.trim()) return { code: given.code, lang: 'javascript' }
  return null
}

/** What a program printed, in a well under the program, so the two read as one thing that was run and what came of it. */
function Printed({ output, failed }: { output: string; failed: boolean }) {
  const { colors } = useLook()
  return (
    <Well label={failed ? 'Error' : 'Output'} tone={failed ? 'danger' : 'plain'}>
      {output.trim() === '' ? <Line mono={false} color={colors.inkMuted}>No output</Line> : <CodeLines code={output} color={failed ? colors.danger : colors.ink} limit={SHOWN} />}
    </Well>
  )
}

/** The notes the host put under a view: how much there was, what was left out. */
function notesOf(body: ToolBody): string[] {
  switch (body.kind) {
    case 'read': case 'ls': case 'grep': case 'search': return body.value.notes
    case 'glob': return body.value.note ? [body.value.note] : []
    default: return []
  }
}

/** What the well around a view is called. */
function labelOf(body: ToolBody): string {
  switch (body.kind) {
    case 'ls': return 'Folder'
    case 'grep': return 'Matches'
    case 'glob': return 'Files'
    case 'search': return 'Results'
    case 'facts': return 'Details'
    case 'review': return body.value.council ? 'Council' : 'Advisor'
    case 'diff': return 'Changes'
    case 'problems': return 'Problems'
    case 'remembered': return 'Memory'
    case 'clean': return 'Checked'
    case 'unchecked': return 'Not checked'
    case 'failed': return 'Error'
    case 'read': return 'Lines'
    default: return 'Output'
  }
}

export function ToolView({ id, name, args, body, output, onForget }: { id: string; name?: string; args?: unknown; body: ToolBody; output: string; onForget?: (memory: string) => Promise<string> }) {
  const ran = name && (body.kind === 'plain' || body.kind === 'failed') ? program(name, args) : null
  if (ran) {
    return (
      <div testId={`tool-body-${id}`} style={{ display: 'flex', flexDirection: 'column', gap: 8, minWidth: 0 }}>
        <CodeCard code={ran.code} lang={ran.lang} caption={name === 'run_code' ? 'run' : undefined} />
        <Printed output={output} failed={body.kind === 'failed'} />
      </div>
    )
  }
  const path = (args as { path?: unknown } | undefined)?.path
  // A file read from its first line is source: it is coloured by its language, numbers down the side.
  if (body.kind === 'read' && body.value.rows[0]?.[0] === 1 && typeof path === 'string') {
    return (
      <div testId={`tool-body-${id}`} style={{ display: 'flex', flexDirection: 'column', gap: 8, minWidth: 0 }}>
        <CodeCard code={body.value.rows.map(([, text]) => text).join('\n')} path={path} caption={path} numbers limit={SHOWN + 2} notes={body.value.notes} />
      </div>
    )
  }
  return (
    <Well testId={`tool-body-${id}`} label={labelOf(body)} tone={body.kind === 'failed' ? 'danger' : 'plain'} notes={notesOf(body)}>
      <Inside body={body} output={output} onForget={onForget} />
    </Well>
  )
}

/** A line of the box: plain words, or code. A long one wraps. */
function Line({ children, color, mono = true, wide, wash }: { children: string; color?: string; mono?: boolean; wide?: number; wash?: string }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, ...(wide ? { width: wide, flexShrink: 0 } : { flexShrink: 1 }), ...(wash ? { backgroundColor: wash, paddingLeft: 6, paddingRight: 6, borderRadius: 2 } : {}) }}>
      <text style={{ color: color ?? colors.ink, fontSize: (mono ? TYPE.code : TYPE.small) * scale, lineHeight: Math.round((mono ? TYPE.code * LEADING.code : TYPE.small * LEADING.small) * scale), ...(mono ? { fontFamily: 'Consolas' } : {}) }}>{children}</text>
    </div>
  )
}

const Across = ({ gap = 12, indent = 0, centered, children }: { gap?: number; indent?: number; centered?: boolean; children: ReactNode }) => (
  <div style={{ display: 'flex', flexDirection: 'row', alignItems: centered ? 'center' : 'start', flexShrink: 0, width: '100%', minWidth: 0, gap, paddingLeft: indent }}>{children}</div>
)

const Down = ({ gap = 0, children }: { gap?: number; children: ReactNode }) => (
  <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', minWidth: 0, gap }}>{children}</div>
)

function Numbered({ number, text }: { number: number; text: string }) {
  const { colors } = useLook()
  return (
    <Across>
      <Line wide={GUTTER} color={colors.inkSubtle}>{String(number)}</Line>
      <Line>{text || ' '}</Line>
    </Across>
  )
}

const CALLS: Record<string, string> = { approve: 'Approved', revise: 'Changes suggested', reject: 'Rejected', need_facts: 'Needs facts', no_progress: 'Closed without a verdict' }

/** What the advisor or the council said: the call first, then what was asked, then the points under whoever made them. */
function Review({ review }: { review: ReviewBody }) {
  const { colors } = useLook()
  const tone = review.verdict === 'approve' ? colors.success : review.verdict === 'revise' || review.verdict === 'reject' ? colors.danger : colors.inkMuted
  // A council's points are grouped under each member in the order they first spoke; an advisor's have no one to name.
  const groups: [string | null, string[]][] = []
  for (const [who, text] of review.points) {
    const group = groups.find(([name]) => name === who)
    if (group) group[1].push(text)
    else groups.push([who, [text]])
  }
  return (
    <Down gap={8}>
      <Across gap={8} centered>
        <Line mono={false} color={tone}>{CALLS[review.verdict] ?? review.verdict}</Line>
        {review.facts > 0 && <Line mono={false} color={colors.inkMuted}>{`${review.facts} ${review.facts === 1 ? 'fact' : 'facts'} considered`}</Line>}
      </Across>
      {review.question && <Line mono={false} color={colors.inkMuted}>{review.question}</Line>}
      {groups.map(([who, lines]) => (
        <Down key={who ?? ''} gap={3}>
          {who && <Line mono={false} color={colors.accentText}>{who}</Line>}
          {lines.map((text, at) => <Line key={at} mono={false}>{`• ${text}`}</Line>)}
        </Down>
      ))}
      {review.points.length === 0 && review.needs.length === 0 && review.verdict === 'approve' && <Line mono={false} color={colors.inkMuted}>No points raised.</Line>}
      {review.needs.length > 0 && (
        <Down gap={3}>
          <Line mono={false} color={colors.accentText}>Needs these facts</Line>
          {review.needs.map((text, at) => <Line key={at} mono={false}>{`• ${text}`}</Line>)}
        </Down>
      )}
    </Down>
  )
}

/** A memory the agent wrote, and the way to take it back. */
function Remembered({ id, text, onForget }: { id: string; text: string; onForget?: (memory: string) => Promise<string> }) {
  const { colors } = useLook()
  const [state, setState] = useState<'kept' | 'forgotten' | string>('kept')
  return (
    <Down gap={6}>
      <Line mono={false}>{text}</Line>
      {onForget && state === 'kept' && (
        <Across gap={8}>
          <PressButton testId={`forget-${id}`} kind="quiet" onPress={() => void onForget(id).then(() => setState('forgotten'), error => setState(error instanceof Error ? error.message : String(error)))}>Forget it</PressButton>
        </Across>
      )}
      {state === 'forgotten' && <Line mono={false} color={colors.inkMuted}>Forgotten.</Line>}
      {state !== 'kept' && state !== 'forgotten' && <Line mono={false} color={colors.danger}>{state}</Line>}
    </Down>
  )
}

function Inside({ body, output, onForget }: { body: ToolBody; output: string; onForget?: (memory: string) => Promise<string> }) {
  const { colors } = useLook()
  const muted = colors.inkMuted
  switch (body.kind) {
    case 'plain':
    case 'failed':
      return (
        <div role="document" aria-label={output} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
          <CodeLines code={output} color={body.kind === 'failed' ? colors.danger : colors.ink} limit={SHOWN} />
        </div>
      )
    case 'read':
      return (
        <Capped noun="lines" limit={SHOWN} items={body.value.rows.map(([number, text]) => <Numbered key={number} number={number} text={text} />)} />
      )
    case 'ls':
      return (
        <Capped noun="entries" limit={SHOWN} gap={2} items={body.value.rows.map((row, at) => (
          <Across key={at} gap={8} indent={row.depth * 18} centered>
            <Icon name={row.is_dir ? 'folderOpen' : 'page'} color={row.is_dir ? colors.accentText : muted} size={14} />
            <Line mono={false}>{row.name}</Line>
          </Across>
        ))} />
      )
    case 'grep':
      return (
        <Capped noun="files" limit={6} gap={10} items={body.value.files.map(([path, hits], at) => (
          <Down key={at} gap={2}>
            <Across gap={8} centered>
              <Line>{path}</Line>
              <Line mono={false} color={muted}>{`${hits.length} ${hits.length === 1 ? 'match' : 'matches'}`}</Line>
            </Across>
            {hits.slice(0, 5).map(([number, text], line) => <Numbered key={line} number={number} text={text.trimEnd()} />)}
          </Down>
        ))} />
      )
    case 'glob':
      if (body.value.paths.length === 0) return <Line mono={false} color={muted}>No files found</Line>
      return (
        <Capped noun="files" limit={SHOWN} gap={2} items={body.value.paths.map((path, at) => (
          <Across key={at} gap={8} centered>
            <Icon name="page" color={muted} size={14} />
            <Line>{path}</Line>
          </Across>
        ))} />
      )
    case 'search':
      return (
        <Capped noun="results" limit={6} gap={12} items={body.value.hits.map((hit, at) => (
          <Down key={at} gap={3}>
            <Across gap={8} centered>
              <Line>{hit.location}</Line>
              {hit.score !== null && <Line mono={false} color={muted}>{`score ${hit.score}`}</Line>}
            </Across>
            {hit.preview.map((line, n) => <Line key={n} color={muted}>{line}</Line>)}
          </Down>
        ))} />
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
    case 'review':
      return <Review review={body.value} />
    case 'remembered':
      return <Remembered id={body.value.id} text={body.value.text} onForget={onForget} />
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
        <Capped noun="problems" limit={SHOWN} gap={3} items={body.value.map((problem, at) => <Line key={at} color={problem.error ? colors.danger : colors.ink}>{problem.text}</Line>)} />
      )
    case 'diff':
      return (
        <Capped noun="lines" limit={20} items={[
          ...body.value.removed.map((line, at) => <Line key={`-${at}`} color={colors.danger} wash={colors.diffRemoved}>{`- ${line}`}</Line>),
          ...body.value.added.map((line, at) => <Line key={`+${at}`} color={colors.success} wash={colors.diffAdded}>{`+ ${line}`}</Line>),
        ]} />
      )
  }
}
