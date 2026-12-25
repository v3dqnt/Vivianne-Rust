// A unified diff, made to be read: each file under a header with its path and counts, each hunk under the lines it
// covers, two gutters (the old line's number and the new one's), the source coloured by its language, and inside a line
// that was replaced by another the words that changed. A long line wraps under itself. The element around it carries the
// whole text, for a screen reader.
import { memo, useMemo, useState, type ReactNode } from 'react'
import { Button } from '@gpuix/react'
import { copyText } from '../bridge/panels'
import { IconButton, PressButton } from './button'
import { diffLines, type DiffLine } from './diffLines'
import { changedSpan, marked, paint } from './diffTokens'
import { Icon } from './icon'
import { ofPath } from './lang'
import { fill } from './layout'
import { Nothing } from './panes'
import { QuickDiff } from './quickDiff'
import { quickPatch } from './quickPatch'
import { radius, useLook } from './theme'
import { codeType, syntaxFor } from './typeset'

/** A line longer than this is cut, with a button for the rest; one longer than `PLAIN` is not coloured. Both keep a
 * minified file from becoming thousands of words. */
const CUT = 2000
const PLAIN = 600

interface Stats { added: number; removed: number }

/** The two lines' changed spans: nothing when they share too little to say what changed inside them. */
function spans(before: string, after: string): { before?: [number, number]; after?: [number, number] } {
  const [start, end] = changedSpan(before, after)
  const tail = after.length - end
  const gone = before.length - tail
  if (end <= start || gone <= start) return {}
  if (end - start > 0.8 * after.length && gone - start > 0.8 * before.length) return {}
  return { before: [start, gone], after: [start, end] }
}

/** What each line is drawn with: its language and, for a replaced line, the span of words that changed. */
function annotate(lines: DiffLine[]) {
  const notes: { lang?: string; span?: [number, number]; stats?: Stats }[] = lines.map(() => ({}))
  let lang: string | undefined
  let header = -1
  lines.forEach((line, at) => {
    if (line.kind === 'file') {
      lang = ofPath(line.text)
      header = at
      notes[at] = { lang, stats: { added: 0, removed: 0 } }
      return
    }
    notes[at]!.lang = lang
    const stats = notes[header]?.stats
    if (stats && line.kind === 'added') stats.added++
    if (stats && line.kind === 'removed') stats.removed++
  })
  // A run of lines taken out followed by a run of lines added: the first of each, the second of each, and so on.
  for (let at = 0; at < lines.length; ) {
    if (lines[at]!.kind !== 'removed') {
      at++
      continue
    }
    const gone: number[] = []
    while (lines[at]?.kind === 'removed') gone.push(at++)
    const came: number[] = []
    while (lines[at]?.kind === 'added') came.push(at++)
    for (let i = 0; i < Math.min(gone.length, came.length); i++) {
      const found = spans(lines[gone[i]!]!.text, lines[came[i]!]!.text)
      if (found.before) notes[gone[i]!]!.span = found.before
      if (found.after) notes[came[i]!]!.span = found.after
    }
  }
  return notes
}

function FileHead({ path, stats, patch, open, onToggle, split, onSplit, end }: {
  /** Beside the counts: what a page puts in every file's header. */
  end?: ReactNode
  path: string
  stats?: Stats
  patch: string
  open: boolean
  onToggle: () => void
  /** The side-by-side switch is for the whole patch, so only the first file's header carries it. */
  split?: boolean
  onSplit?: () => void
}) {
  const { colors, scale } = useLook()
  const slash = path.lastIndexOf('/')
  const folder = slash >= 0 ? path.slice(0, slash + 1) : ''
  const name = path.slice(slash + 1)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, width: '100%', flexShrink: 0, height: 36 * scale, paddingLeft: 4, paddingRight: 6, backgroundColor: colors.surface2 }}>
      <Button
        testId="diff-file"
        aria-label={`${path}, ${open ? 'shown' : 'hidden'}`}
        aria-expanded={open}
        onClick={onToggle}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexGrow: 1, flexBasis: 0, minWidth: 0, height: 28 * scale, paddingLeft: 6, paddingRight: 6, borderRadius: radius.row, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkSubtle} size={14} />
        <Icon name="file" color={colors.inkSubtle} />
        <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
          {folder && <text style={{ color: colors.inkSubtle, fontFamily: 'Consolas', fontSize: 12 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{folder}</text>}
          <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 12 * scale, fontWeight: 600, whiteSpace: 'nowrap', flexShrink: 0 }}>{name}</text>
        </div>
      </Button>
      {stats && (
        <div style={{ display: 'flex', flexDirection: 'row', gap: 8, flexShrink: 0, paddingRight: 4 }}>
          <text style={{ color: colors.success, fontFamily: 'Consolas', fontSize: 12 * scale }}>{`+${stats.added}`}</text>
          <text style={{ color: colors.danger, fontFamily: 'Consolas', fontSize: 12 * scale }}>{`−${stats.removed}`}</text>
        </div>
      )}
      {end}
      {onSplit && <IconButton testId="diff-split" icon="panel" label={split ? 'Show one column' : 'Show side by side'} selected={split} box={24} glyph={13} color={colors.inkSubtle} onPress={onSplit} />}
      <IconButton testId="diff-copy" icon="copy" label="Copy the patch" box={24} glyph={13} color={colors.inkSubtle} onPress={() => void copyText(patch)} />
    </div>
  )
}

/** `@@ -4,2 +4,3 @@ fn main` as the lines it covers and what is above them. */
function HunkHead({ text }: { text: string }) {
  const { colors, scale } = useLook()
  const m = /^@@ -\d+(?:,\d+)? \+(\d+)(?:,(\d+))? @@ ?(.*)$/.exec(text)
  const start = Number(m?.[1] ?? 0)
  const count = m?.[2] === undefined ? 1 : Number(m[2])
  const covers = !m ? text : count === 0 ? `Before line ${start + 1}` : count === 1 ? `Line ${start}` : `Lines ${start}–${start + count - 1}`
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, width: '100%', flexShrink: 0, height: 26 * scale, marginTop: 6, paddingLeft: 12, paddingRight: 12, backgroundColor: colors.surface1 }}>
      <text style={{ color: colors.inkMuted, fontFamily: 'Consolas', fontSize: 11.5 * scale, fontWeight: 600 }}>{covers}</text>
      {!!m?.[3] && <text style={{ color: colors.inkSubtle, fontFamily: 'Consolas', fontSize: 11.5 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{m[3]}</text>}
    </div>
  )
}

type Note = { lang?: string; span?: [number, number] }

/** The words of a line, wrapping between them. */
function Words({ line, note }: { line: DiffLine; note: Note }) {
  const { colors, dark, scale } = useLook()
  const { fontSize, lineHeight } = codeType(scale)
  const [all, setAll] = useState(false)
  const tone = line.kind === 'added' ? colors.success : line.kind === 'removed' ? colors.danger : undefined
  const strong = tone ? `${tone}40` : undefined
  const syntax = syntaxFor(dark)
  const indent = /^\s*/.exec(line.text)?.[0] ?? ''
  const columns = indent.replace(/\t/g, '    ').length
  const rest = line.text.slice(indent.length)
  const cut = rest.length > CUT && !all
  const shown = cut ? rest.slice(0, CUT) : rest
  const lang = shown.length > PLAIN ? undefined : note.lang
  const span = note.span && !cut ? ([Math.max(0, note.span[0] - indent.length), Math.max(0, note.span[1] - indent.length)] as [number, number]) : undefined
  const body = marked(shown, lang, span)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'flex-start', alignContent: 'flex-start', flexGrow: 1, flexBasis: 0, minWidth: 0, marginLeft: columns * fontSize * 0.55 }}>
      {body.length === 0 && <text style={{ fontFamily: 'Consolas', fontSize, lineHeight }}> </text>}
      {body.map((word, at) => {
        const text = <text key={at} style={{ color: paint(word.kind, syntax, colors.ink), fontFamily: 'Consolas', fontSize, lineHeight }}>{word.text}</text>
        return word.changed && strong ? <div key={at} style={{ display: 'flex', backgroundColor: strong, borderRadius: 2 }}>{text}</div> : text
      })}
      {cut && <PressButton kind="quiet" onPress={() => setAll(true)}>{`Show ${rest.length - CUT} more characters`}</PressButton>}
    </div>
  )
}

function Gutter({ value, tone, onPress, label }: { value?: number; tone?: string; /** Makes the number a button, to pick the line. */ onPress?: () => void; label?: string }) {
  const { colors, scale } = useLook()
  const { fontSize, lineHeight } = codeType(scale)
  const number = <text style={{ color: tone ? `${tone}b3` : colors.inkSubtle, fontFamily: 'Consolas', fontSize, lineHeight }}>{value === undefined ? ' ' : String(value)}</text>
  if (onPress && value !== undefined) {
    return (
      <Button testId={`pick-line-${value}`} aria-label={label} onClick={onPress} style={{ display: 'flex', justifyContent: 'end', width: 38 * scale, flexShrink: 0, borderRadius: radius.row, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}>
        {number}
      </Button>
    )
  }
  return <div style={{ display: 'flex', justifyContent: 'end', width: 38 * scale, flexShrink: 0 }}>{number}</div>
}

function Sign({ kind }: { kind: DiffLine['kind'] }) {
  const { colors, scale } = useLook()
  const { fontSize, lineHeight } = codeType(scale)
  const tone = kind === 'added' ? colors.success : kind === 'removed' ? colors.danger : colors.inkSubtle
  return (
    <div style={{ display: 'flex', justifyContent: 'center', width: 12 * scale, flexShrink: 0 }}>
      <text style={{ color: tone, fontFamily: 'Consolas', fontSize, lineHeight, fontWeight: 600 }}>{kind === 'added' ? '+' : kind === 'removed' ? '−' : ' '}</text>
    </div>
  )
}

const toneOf = (kind: DiffLine['kind'], colors: ReturnType<typeof useLook>['colors']) => (kind === 'added' ? colors.success : kind === 'removed' ? colors.danger : undefined)

/** One line in one column: the old number then the new, the sign and the words. */
const Line = memo(function Line({ line, note, onPick }: { line: DiffLine; note: Note; onPick?: () => void }) {
  const { colors } = useLook()
  if (line.kind === 'note') return <Remark text={line.text} />
  const tone = toneOf(line.kind, colors)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', width: '100%', flexShrink: 0, gap: 6, paddingRight: 12, ...(tone ? { backgroundColor: `${tone}1a` } : {}) }}>
      <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, paddingLeft: 6, gap: 4, ...(tone ? { backgroundColor: `${tone}14` } : {}) }}>
        <Gutter value={line.old} tone={tone} />
        <Gutter value={line.now} tone={tone} onPress={onPick} label={`Comment on line ${line.now ?? ''}`} />
      </div>
      <Sign kind={line.kind} />
      <Words line={line} note={note} />
    </div>
  )
})

/** What git says about a file that has no lines to show: a binary file, a rename, a deletion. */
function Remark({ text }: { text: string }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', width: '100%', flexShrink: 0, paddingLeft: 12, paddingRight: 12, paddingTop: 6, paddingBottom: 6 }}>
      <text style={{ color: colors.inkMuted, fontFamily: 'Consolas', fontSize: 12 * scale }}>{text}</text>
    </div>
  )
}

/** One half of a side-by-side row: a line with its own number, or the blank beside a line that has no partner. */
function Half({ line, note, side, onPick }: { line?: DiffLine; note?: Note; side: 'old' | 'now'; onPick?: () => void }) {
  const { colors } = useLook()
  const tone = line ? toneOf(line.kind, colors) : undefined
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, flexBasis: 0, minWidth: 0, alignSelf: 'stretch', alignItems: 'stretch', gap: 6, paddingRight: 8, ...(tone ? { backgroundColor: `${tone}1a` } : line ? {} : { backgroundColor: colors.surface1 }) }}>
      <div style={{ display: 'flex', alignItems: 'flex-start', paddingLeft: 6, flexShrink: 0, ...(tone ? { backgroundColor: `${tone}14` } : {}) }}>
        <Gutter value={line ? line[side] : undefined} tone={tone} onPress={side === 'now' ? onPick : undefined} label={`Comment on line ${line?.now ?? ''}`} />
      </div>
      {line ? <Sign kind={line.kind} /> : <div style={{ width: 12 }} />}
      {line && note ? <Words line={line} note={note} /> : <div style={{ flexGrow: 1 }} />}
    </div>
  )
}

/** The rows of a side-by-side view: what is kept on both sides, and a run taken out beside the run added in its place. */
function pairs(lines: DiffLine[], from: number, to: number): { left?: number; right?: number }[] {
  const out: { left?: number; right?: number }[] = []
  for (let at = from; at < to; ) {
    const kind = lines[at]!.kind
    if (kind === 'kept') {
      out.push({ left: at, right: at })
      at++
    } else if (kind === 'removed' || kind === 'added') {
      const gone: number[] = []
      while (lines[at]?.kind === 'removed') gone.push(at++)
      const came: number[] = []
      while (lines[at]?.kind === 'added') came.push(at++)
      for (let i = 0; i < Math.max(gone.length, came.length); i++) out.push({ left: gone[i], right: came[i] })
    } else at++
  }
  return out
}

/** What a page can add to a diff: things under a line, under a file's header, a button beside a file's name, a way to pick a line. */
export interface PatchExtras {
  /** Drawn right under the line of the new file, for a finding or a note. */
  under?: (path: string, line: DiffLine) => ReactNode
  /** Drawn under a file's header. */
  afterFile?: (path: string) => ReactNode
  /** Drawn in a file's header, before its counts: the viewed tick. */
  headerEnd?: (path: string) => ReactNode
  /** Makes the new file's line numbers buttons that pick the line. */
  onPick?: (path: string, line: DiffLine) => void
  /** Files that start folded. */
  folded?: (path: string) => boolean
  /** Folding held by the page: whether a file shows its lines, and what pressing its header does. Without them the diff holds it. */
  open?: (path: string) => boolean
  onToggle?: (path: string) => void
  /** What is drawn under a line or a file's header runs the whole width, with no inset round it. */
  flush?: boolean
  /** Side by side, held by the page (so the choice is remembered); else the diff holds it itself. */
  split?: boolean
  onSplit?: () => void
  /** False lets long lines run off to the side: one file in one column, with nothing drawn under its lines, then scrolls
   * five times quicker. */
  wrap?: boolean
}

const NONE: PatchExtras = {}

/** A diff with more rows than this makes only the ones near what is in sight; all of a long one held the window for
 * seconds. */
const LONG = 200
/** Rows made past the ones in sight, and the step the made part moves by. */
const NEAR = 40

function Rows({ rows }: { rows: ReactNode[] }) {
  const { colors } = useLook()
  const [near, setNear] = useState({ from: 0, to: 2 * NEAR })
  const style = { ...fill, width: '100%', scrollbarColor: colors.hairlineStrong } as const
  if (rows.length <= LONG) return <virtual-list estimatedItemHeight={20} style={style}>{rows}</virtual-list>
  // Another diff may be shorter than where the last one was left.
  const from = Math.min(near.from, rows.length - NEAR)
  return (
    <virtual-list
      itemCount={rows.length}
      estimatedItemHeight={20}
      windowStart={from}
      onVisibleRange={event => {
        const next = { from: Math.max(0, Math.floor((event.startIndex ?? 0) / NEAR) * NEAR - NEAR), to: Math.ceil((event.endIndex ?? 0) / NEAR) * NEAR + NEAR }
        if (next.from !== near.from || next.to !== near.to) setNear(next)
      }}
      style={style}
    >
      {rows.slice(from, near.to)}
    </virtual-list>
  )
}

export function Patch({ patch, scroll, testId, extras = NONE }: { patch: string; scroll?: boolean; testId?: string; extras?: PatchExtras }) {
  const { colors } = useLook()
  const size = scroll ? fill : ({ width: '100%' } as const)
  const [own, setOwn] = useState(false)
  const split = extras.split ?? own
  const setSplit = extras.onSplit ?? (() => setOwn(prev => !prev))
  const [hidden, setHidden] = useState<Set<string>>(() => (extras.folded ? new Set(diffLines(patch).filter(line => line.kind === 'file' && extras.folded!(line.text)).map(line => line.text)) : new Set()))
  const lines = useMemo(() => diffLines(patch), [patch])
  const quick = useMemo(() => {
    const plain = scroll && extras.wrap === false && !split && !extras.under && !extras.afterFile && !extras.headerEnd && !extras.onPick
    const files = plain ? lines.filter(line => line.kind === 'file') : []
    return files.length === 1 && lines.some(line => line.kind === 'hunk') ? { path: files[0]!.text, ...quickPatch(lines, files[0]!.text) } : null
  }, [lines, scroll, split, extras])
  const notes = useMemo(() => (quick ? [] : annotate(lines)), [lines, quick])
  const drawn = useMemo(() => {
    const out: ReactNode[] = []
    if (quick) return out
    const beside = extras.flush ? { paddingTop: 4, paddingBottom: 4 } : { padding: 8 }
    // Each hunk or run of lines is drawn under the file it belongs to; a hidden file shows only its header.
    let shut = false
    let path = ''
    for (let at = 0; at < lines.length; ) {
      const line = lines[at]!
      if (line.kind === 'file') {
        shut = extras.open ? !extras.open(line.text) : hidden.has(line.text)
        path = line.text
        out.push(<FileHead key={at} path={line.text} stats={notes[at]?.stats} patch={patch} open={!shut} end={extras.headerEnd?.(line.text)} onToggle={() => extras.onToggle ? extras.onToggle(line.text) : setHidden(prev => { const next = new Set(prev); if (!next.delete(line.text)) next.add(line.text); return next })} split={split} onSplit={out.length === 0 ? setSplit : undefined} />)
        const after = extras.afterFile?.(line.text)
        if (after) out.push(<div key={`${at}-after`} style={{ display: 'flex', flexDirection: 'column', width: '100%', flexShrink: 0, gap: 6, ...beside }}>{after}</div>)
        at++
      } else if (shut) at++
      else if (line.kind === 'hunk') {
        out.push(<HunkHead key={at} text={line.text} />)
        at++
      } else if (split && line.kind !== 'note') {
        let end = at
        while (end < lines.length && lines[end]!.kind !== 'file' && lines[end]!.kind !== 'hunk' && lines[end]!.kind !== 'note') end++
        const here = path
        pairs(lines, at, end).forEach((row, i) => {
          const right = row.right === undefined ? undefined : lines[row.right]
          out.push(
            <div key={`${at}-${i}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'stretch', width: '100%', flexShrink: 0, gap: 2 }}>
              <Half line={row.left === undefined ? undefined : lines[row.left]} note={row.left === undefined ? undefined : notes[row.left]} side="old" />
              <Half line={right} note={row.right === undefined ? undefined : notes[row.right]} side="now" onPick={right && extras.onPick ? () => extras.onPick?.(here, right) : undefined} />
            </div>,
          )
          const extra = right && right.now !== undefined ? extras.under?.(here, right) : null
          if (extra) out.push(<div key={`${at}-${i}-under`} style={{ display: 'flex', flexDirection: 'column', width: '100%', flexShrink: 0, ...beside }}>{extra}</div>)
        })
        at = end
      } else {
        const here = path
        out.push(<Line key={at} line={line} note={notes[at]!} onPick={extras.onPick && line.now !== undefined ? () => extras.onPick?.(here, line) : undefined} />)
        const extra = line.now !== undefined ? extras.under?.(here, line) : null
        if (extra) out.push(<div key={`${at}-under`} style={{ display: 'flex', flexDirection: 'column', width: '100%', flexShrink: 0, ...beside }}>{extra}</div>)
        at++
      }
    }
    return out
  }, [lines, notes, hidden, split, patch, extras, quick])
  if (quick) {
    const open = !hidden.has(quick.path)
    return (
      <div testId={testId} role="document" aria-label={patch.slice(0, 20_000)} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, ...size }}>
        <FileHead path={quick.path} stats={quick} patch={patch} open={open} onToggle={() => setHidden(open ? new Set([quick.path]) : new Set())} split={split} onSplit={setSplit} />
        {open && <QuickDiff made={quick} />}
      </div>
    )
  }
  if (lines.length === 0) return <div testId={testId}><Nothing title="No changes to show" /></div>
  return (
    <div testId={testId} role="document" aria-label={patch.slice(0, 20_000)} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, ...size }}>
      {scroll ? <Rows rows={drawn} /> : drawn}
    </div>
  )
}
