// The routing drawn as a flow: a request goes into the sorter, and a line leads from it to each place a request can
// end up: the person's own conditions first, then the Easy, Medium and Hard models. A dot runs the line a request
// takes, one straight leg at a time (the engine moves only left and top, in straight lines, so the lines bend at right
// angles), and the place it reaches lights up. It runs when a request is tried, and every few seconds on its own
// while routing is on, so the page shows what it does; with motion reduced the place lights up and nothing runs.
import { memo, useEffect, useRef, useState } from 'react'
import { Button, motion } from '@gpuix/react'
import { Choice } from '../../../../ui/controls'
import { Icon } from '../../../../ui/icon'
import { Text } from '../../../../ui/text'
import { radius, useLook } from '../../../../ui/theme'
import type { Sorter } from '../../../../bridge/types/providers'

export interface Target {
  key: string
  /** "Easy", or the person's condition. */
  title: string
  /** The model's name, or that none is chosen. */
  model: string | null
  /** A condition rather than a tier. */
  custom: boolean
}

const SOURCE = 104
const LEAD = 32
const SORTER = 180
const FAN = 64
const ROW = 54
const GAP = 8
const DOT = 8
const EASE_OUT: [number, number, number, number] = [0.23, 1, 0.32, 1]
/** How long the dot takes per pixel, so short legs are quick and the whole run is about half a second. */
const PER_PIXEL = 0.0016
/** How long between the runs the page makes on its own. */
const EVERY = 3600

const SORTER_HINT: Record<Sorter, string> = {
  rules: 'Words, files, code, errors',
  laya: 'A model on this machine',
  jev: 'Hosted; the text is sent',
}

/** The corners a run passes, from the request to the place `to`, in the drawing's own pixels. */
function legs(to: number, mid: number, rowY: (i: number) => number, s: number): { left: number; top: number }[] {
  const fanX = (SOURCE + LEAD + SORTER) * s
  const bend = fanX + (FAN * s) / 2
  const y = rowY(to)
  const at = (x: number, top: number) => ({ left: x - DOT / 2, top: top - DOT / 2 })
  const all = [at((SOURCE / 2) * s, mid), at(fanX, mid), at(bend, mid), at(bend, y), at(fanX + FAN * s + 6, y)]
  // A leg that goes nowhere (the middle row is level with the sorter) never finishes moving, so it is left out.
  return all.filter((p, i) => i === 0 || Math.abs(p.left - all[i - 1]!.left) + Math.abs(p.top - all[i - 1]!.top) > 0.5)
}

/** The lines from the sorter to every place, as an SVG of one colour. `only` draws just that one. */
function fan(count: number, height: number, mid: number, rowY: (i: number) => number, s: number, only?: number): string {
  const w = FAN * s
  const half = w / 2
  const r = Math.min(8 * s, half)
  const paths: string[] = []
  for (let i = 0; i < count; i++) {
    if (only !== undefined && i !== only) continue
    const y = rowY(i)
    if (Math.abs(y - mid) < 1) {
      paths.push(`M0 ${mid} H${w}`)
      continue
    }
    const down = y > mid ? 1 : -1
    const turn = Math.min(r, Math.abs(y - mid) / 2)
    paths.push(`M0 ${mid} H${half - turn} Q${half} ${mid} ${half} ${mid + down * turn} V${y - down * turn} Q${half} ${y} ${half + turn} ${y} H${w}`)
  }
  const stroke = only === undefined ? 1.25 : 2
  return `<svg xmlns="http://www.w3.org/2000/svg" viewBox="0 0 ${w} ${height}"><g fill="none" stroke="#000" stroke-width="${stroke}" stroke-linecap="round">${paths.map(d => `<path d="${d}"/>`).join('')}</g></svg>`
}

function Node({ title, detail, lit, onPress, testId, width, children }: {
  title: string
  detail: string
  lit: boolean
  onPress?: () => void
  testId: string
  width?: number
  children?: React.ReactNode
}) {
  const { colors, scale } = useLook()
  const [over, setOver] = useState(false)
  const body = (
    <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 2, minWidth: 0, width: width ?? '100%', height: '100%', paddingLeft: 12, paddingRight: 12, paddingTop: 6, paddingBottom: 6, borderRadius: radius.control, backgroundColor: over ? colors.surface3 : colors.surface2, outlineWidth: lit ? 1.5 : 0, outlineColor: colors.accentText }}>
      <Text size="sm" weight={500} oneLine>{title}</Text>
      <Text size="xs" tone={lit ? 'accent' : 'subtle'} oneLine>{detail}</Text>
      {children}
    </div>
  )
  const edited = onPress ? (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', width: '100%', height: '100%', borderRadius: radius.control, backgroundColor: over ? colors.surface3 : colors.surface2, outlineWidth: lit ? 1.5 : 0, outlineColor: colors.accentText }}>
      <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'center', gap: 2, flexGrow: 1, minWidth: 0, paddingLeft: 12, paddingTop: 6, paddingBottom: 6 }}>
        <Text size="sm" weight={500} oneLine>{title}</Text>
        <Text size="xs" tone={lit ? 'accent' : 'subtle'} oneLine>{detail}</Text>
      </div>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 32, flexShrink: 0 }}>
        <Icon name="pencil" size={14} color={over ? colors.ink : colors.inkSubtle} />
      </div>
    </div>
  ) : null
  if (!onPress) return body
  return (
    <Button testId={testId} aria-label={`${title}: ${detail}`} onClick={onPress} onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', flexDirection: 'column', width: '100%', height: ROW * scale, cursor: 'pointer' }}>
      {edited}
    </Button>
  )
}

export const Flow = memo(function Flow({ targets, sorter, sorterNote, running, shown, onSorter, onTarget }: {
  targets: Target[]
  sorter: Sorter
  /** Says when the chosen sorter falls back to the rules. */
  sorterNote: string | null
  /** Routing is on, so the page runs a request on its own now and then. */
  running: boolean
  /** A place a tried request reached, and a number that changes with each try. */
  shown: { at: number; run: number } | null
  onSorter: (sorter: Sorter) => void
  onTarget: (target: Target) => void
}) {
  const { colors, scale: s, reducedMotion } = useLook()
  const count = Math.max(targets.length, 1)
  const height = Math.max(count * ROW * s + (count - 1) * GAP * s, 112 * s)
  const top = (height - (count * ROW * s + (count - 1) * GAP * s)) / 2
  const rowY = (i: number) => top + i * (ROW + GAP) * s + (ROW * s) / 2
  const mid = height / 2

  // The run under way: which place, and how many legs it has gone.
  const [run, setRun] = useState<{ to: number; leg: number; id: number } | null>(null)
  const [lit, setLit] = useState<number | null>(null)
  const turn = useRef(0)
  const start = (to: number) => {
    if (to < 0 || to >= targets.length) return
    if (reducedMotion) {
      setLit(to)
      return
    }
    setLit(null)
    setRun({ to, leg: 1, id: Date.now() })
  }
  useEffect(() => {
    if (shown) start(shown.at)
  }, [shown?.run])
  useEffect(() => {
    if (!running || reducedMotion || targets.length === 0) return
    const tick = setInterval(() => {
      if (shown) return
      turn.current = (turn.current + 1) % targets.length
      start(turn.current)
    }, EVERY)
    return () => clearInterval(tick)
  }, [running, reducedMotion, targets.length, shown === null])
  // A lit place goes dark again after a while.
  useEffect(() => {
    if (lit === null) return
    const dark = setTimeout(() => setLit(null), shown ? 2400 : 1400)
    return () => clearTimeout(dark)
  }, [lit, run?.id])

  const path = run ? legs(run.to, mid, rowY, s) : []
  const from = run ? path[run.leg - 1]! : null
  const to = run ? path[run.leg]! : null
  const last = run !== null && run.leg === path.length - 1
  const took = from && to ? Math.max(0.06, (Math.abs(to.left - from.left) + Math.abs(to.top - from.top)) * PER_PIXEL) : 0

  return (
    <div testId="routing-flow" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', position: 'relative', height, minWidth: 0 }}>
      {/* The base lines, then the one a run took, under the boxes. */}
      <div style={{ position: 'absolute', left: SOURCE * s, top: mid - 0.75, width: LEAD * s, height: 1.5, backgroundColor: colors.hairlineStrong }} />
      <svg source={fan(targets.length, height, mid, rowY, s)} style={{ position: 'absolute', left: (SOURCE + LEAD + SORTER) * s, top: 0, width: FAN * s, height, color: colors.hairlineStrong }} />
      {lit !== null && <svg source={fan(targets.length, height, mid, rowY, s, lit)} style={{ position: 'absolute', left: (SOURCE + LEAD + SORTER) * s, top: 0, width: FAN * s, height, color: colors.accentText }} />}
      {run && from && to && (
        <motion.div
          key={`${run.id}-${run.leg}`}
          initial={{ left: from.left, top: from.top, opacity: 1 }}
          animate={{ left: to.left, top: to.top, opacity: 1 }}
          transition={{ duration: took, ease: last ? EASE_OUT : 'linear' }}
          onMotionComplete={() => {
            if (last) {
              setLit(run.to)
              setRun(null)
            } else setRun({ ...run, leg: run.leg + 1 })
          }}
          style={{ position: 'absolute', width: DOT, height: DOT, borderRadius: DOT / 2, backgroundColor: colors.accentText }}
        />
      )}

      <div style={{ display: 'flex', width: SOURCE * s, height: 56 * s, flexShrink: 0 }}>
        <Node testId="flow-request" title="Request" detail="Your message" lit={run !== null} width={SOURCE * s} />
      </div>
      <div style={{ width: LEAD * s, flexShrink: 0 }} />
      <div style={{ display: 'flex', flexDirection: 'column', width: SORTER * s, flexShrink: 0 }}>
        <Node testId="flow-sorter" title="Sorter" detail={sorterNote ?? SORTER_HINT[sorter]} lit={false} width={SORTER * s}>
          <div style={{ display: 'flex', flexDirection: 'row', paddingTop: 6 }}>
            <Choice testId="routing-sorter" value={sorter} onPick={onSorter} options={[{ id: 'rules', label: 'Rules' }, { id: 'laya', label: 'Laya' }, { id: 'jev', label: 'Jev' }]} />
          </div>
        </Node>
      </div>
      <div style={{ width: FAN * s, flexShrink: 0 }} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexShrink: 1, minWidth: 140, gap: GAP * s, paddingLeft: 6 }}>
        {targets.map((target, i) => (
          <Node key={target.key} testId={`flow-${target.key}`} title={target.title} detail={target.model ?? 'No model: stays on yours'} lit={lit === i} onPress={() => onTarget(target)} />
        ))}
      </div>
    </div>
  )
})
