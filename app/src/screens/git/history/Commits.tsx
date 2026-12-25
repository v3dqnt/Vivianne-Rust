// The list of commits. Only the rows near the ones in sight exist, here and in the drawing: they are asked of Rust in
// blocks as they come near, so a history of a hundred thousand commits costs what a short one does.
import { memo, useEffect, useMemo, useRef, useState } from 'react'
import { Button, useGpuixRequired, useWindowSize, type PublicInstance } from '@gpuix/react'
import type { GitRow } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { fill } from '../../../ui/layout'
import { Text } from '../../../ui/text'
import { radius, useLook } from '../../../ui/theme'
import { LEADING, TYPE } from '../../../ui/typeset'
import { furthest, Graph, graphWidth } from './Graph'
import { Refs } from './Refs'
import type { HistoryState, HistoryStore } from './store'
import { dayWords } from './when'

/** Rows are asked for this many at a time. */
export const BLOCK = 10
/** How far past the ones in sight rows are made, so that a scroll finds them there. */
const NEAR = 15
/** Blocks held at once. */
const HELD = 200
/** Older commits are read when the end is this close. */
const AHEAD = 60
/** The columns after the subject. They are placed, not measured: a frame lays out every row in sight. */
const AUTHOR = 126
const DAY = 80
/** The least a subject keeps before a column, or a second name, gives way to it. */
const SUBJECT = 240
/** The open sidebar with its gaps. */
const SIDEBAR = 272

/** The rows in `from` to `to`, taken from blocks that stay the same objects while nothing changed. */
function useBlocks(state: HistoryState, store: HistoryStore) {
  const held = useRef({ of: '', blocks: new Map<number, GitRow[]>() })
  const { extent } = state
  const of = extent ? `${extent.version} ${extent.loaded}` : ''
  if (held.current.of !== of) held.current = { of, blocks: new Map() }
  const { blocks } = held.current
  return (from: number, to: number): GitRow[] => {
    const rows: GitRow[] = []
    for (let at = from; at < to; at++) {
      let block = blocks.get(at)
      if (!block) {
        if (blocks.size >= HELD) blocks.clear()
        block = store.rows(at * BLOCK, BLOCK)
        blocks.set(at, block)
      }
      rows.push(...block)
    }
    return rows
  }
}

interface Room { author: boolean; day: boolean; refs: number }

/** What fits beside the subject in a list this wide: the author goes first, then the day. */
export function roomIn(wide: number, scale: number): Room {
  const left = wide / scale - SUBJECT
  return { author: left >= DAY + AUTHOR, day: left >= DAY, refs: left >= DAY + AUTHOR + 200 ? 2 : 1 }
}

const CommitRow = memo(function CommitRow({ row, picked, width, height, room, onPick }: { row: GitRow; picked: boolean; width: number; height: number; room: Room; onPick: (oid: string) => void }) {
  const { colors, scale } = useLook()
  // Set here and not in `Text` in a box: the two boxes cost a third of a frame over the rows in sight.
  const line = Math.round(TYPE.label * LEADING.label * scale)
  const side = { position: 'absolute', top: Math.round((height - line) / 2), color: colors.inkSubtle, fontSize: TYPE.label * scale, lineHeight: line, textAlign: 'right', whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden' } as const
  const day = dayWords(row.day)
  return (
    <Button
      testId={`commit-${row.oid.slice(0, 7)}`}
      aria-label={`${row.subject}, ${row.author}, ${day}${row.refs.length > 0 ? `, ${row.refs.map(ref => ref.name).join(', ')}` : ''}`}
      aria-selected={picked}
      onClick={() => onPick(row.oid)}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, position: 'relative', width: '100%', height, paddingLeft: width + 8, paddingRight: 8 + ((room.day ? DAY : 0) + (room.author ? AUTHOR : 0)) * scale, borderRadius: radius.row, cursor: 'pointer', backgroundColor: picked ? colors.surface3 : 'transparent', hover: { backgroundColor: picked ? colors.surface3 : colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      {width > 0 && <Graph cell={row.cell} head={row.refs[0]?.kind === 'head'} height={height} />}
      <Refs refs={row.refs} most={room.refs} widest={room.refs > 1 ? 180 : 110} />
      <Text oneLine grow>{row.subject || 'No message'}</Text>
      {room.author && <text style={{ ...side, right: 8 + DAY * scale, width: (AUTHOR - 12) * scale }}>{row.author}</text>}
      {room.day && <text style={{ ...side, right: 8, width: DAY * scale }}>{day}</text>}
    </Button>
  )
})

export function Commits({ state, store }: { state: HistoryState; store: HistoryStore }) {
  const { colors, scale } = useLook()
  const renderer = useGpuixRequired()
  const list = useRef<PublicInstance>(null)
  const sight = useRef({ from: 0, to: 0 })
  const [near, setNear] = useState({ from: 0, to: Math.ceil(60 / BLOCK) })
  const blocks = useBlocks(state, store)
  const height = Math.round(30 * scale)
  const shown = state.extent?.shown ?? 0
  const ended = state.extent?.ended ?? true
  const searching = state.typed.trim() !== ''
  const count = shown + (ended ? 0 : 1)

  // The graph's column only grows, so words do not move sideways as rows with fewer lanes come by.
  const lanes = useRef({ version: -1, most: 0 })
  const to = Math.min(near.to, Math.ceil(shown / BLOCK))
  const from = Math.min(near.from, Math.max(0, to - 1))
  const rows = blocks(from, to)
  const version = state.extent?.version ?? 0
  if (lanes.current.version !== version) lanes.current = { version, most: 0 }
  lanes.current.most = rows.reduce((most, row) => Math.max(most, furthest(row.cell)), lanes.current.most)
  // Rows a search found are not each other's neighbours, so no lines are drawn between them.
  const width = searching ? 0 : graphWidth(lanes.current.most)

  const window = useWindowSize().width
  // The list has four parts in nine beside a picked commit (`History.tsx`).
  const wide = (window - SIDEBAR) * (state.picked ? 4 / 9 : 1) - width - 32
  const { author, day, refs } = roomIn(wide, scale)
  const room = useMemo(() => ({ author, day, refs }), [author, day, refs])

  // The picked commit is brought into sight when a key moved past the edge.
  useEffect(() => {
    if (!state.picked || !list.current) return
    const at = store.place(state.picked)
    const { from: first, to: last } = sight.current
    if (at === null || last === 0 || (at > first && at < last - 1)) return
    renderer.scrollToItem?.(list.current.id, at <= first ? at : Math.max(0, at - (last - first) + 3))
  }, [state.picked, store, renderer])

  return (
    <virtual-list
      ref={list}
      testId="commits"
      aria-label="Commits"
      itemCount={count}
      estimatedItemHeight={height}
      windowStart={from * BLOCK}
      onVisibleRange={event => {
        const first = event.startIndex ?? 0
        const last = event.endIndex ?? 0
        sight.current = { from: first, to: last }
        const next = { from: Math.max(0, Math.floor((first - NEAR) / BLOCK)), to: Math.ceil((last + NEAR) / BLOCK) }
        if (next.from !== near.from || next.to !== near.to) setNear(next)
        if (!ended && !searching && last > shown - AHEAD) void store.older()
      }}
      style={{ ...fill, paddingLeft: 8, paddingRight: 8, scrollbarColor: colors.hairlineStrong }}
    >
      {rows.map((row, at) => <CommitRow key={from * BLOCK + at} row={row} picked={row.oid === state.picked} width={width} height={height} room={room} onPick={store.pick} />)}
      {!ended && to * BLOCK >= shown && (
        <div key="older" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 40 * scale, paddingLeft: 16 }}>
          {state.older ? <Text tone="subtle">Reading older commits…</Text> : (
            <PressButton testId="older" kind="quiet" onPress={() => void store.older()}>{searching ? `Look past the latest ${state.extent?.loaded.toLocaleString('en')}` : 'Read older commits'}</PressButton>
          )}
        </div>
      )}
    </virtual-list>
  )
}
