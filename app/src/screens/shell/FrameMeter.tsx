// How smoothly the app draws, in the strip beside the terminal's button: frames a second and a small graph of them;
// pressed, a card with the last half minute of frames a second and of how long each frame took to draw, against the
// 8.3 ms a 120 Hz screen allows. The numbers are the renderer's own (the same as its debug overlay). The window is drawn
// only when something changes, so a still window reads close to 0: that is idle, not slow.
import { memo, useEffect, useRef, useState } from 'react'
import { Button, useGpuixRequired } from '@gpuix/react'
import { Switch } from '../../ui/controls'
import { Floating, useOpener } from '../../ui/floating'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

const EVERY = 500
const KEEP = 60
/** One frame at 120 Hz, and at 60 Hz. */
const BUDGET = 8.3
const SLOW = 16.7

interface Sample {
  fps: number
  /** The slowest frame drawn in the half second, or null when none was. */
  worst: number | null
  p90: number | null
}

interface Stats {
  frames: number
  samples: number
  p90Ms?: number
  p99Ms?: number
  maxMs?: number
}

interface Probe {
  getDebugFrameOverlayStats?: () => Stats
  resetDebugFrameOverlayStats?: () => void
}

/** Reads the renderer every half second and keeps the last half minute. Nothing at all where the renderer has no stats. */
function useFrames(): { samples: Sample[]; p99: number | null } | null {
  const renderer = useGpuixRequired() as unknown as Probe
  const able = typeof renderer.getDebugFrameOverlayStats === 'function'
  const kept = useRef<Sample[]>([])
  const last = useRef<{ frames: number; at: number } | null>(null)
  const [state, setState] = useState<{ samples: Sample[]; p99: number | null }>({ samples: [], p99: null })
  useEffect(() => {
    if (!able) return
    const read = () => {
      const stats = renderer.getDebugFrameOverlayStats!()
      // Per half second: the times are cleared after each reading, the count of frames is not.
      renderer.resetDebugFrameOverlayStats?.()
      const now = performance.now()
      const before = last.current
      last.current = { frames: stats.frames, at: now }
      if (!before) return
      const drawn = Math.max(0, stats.frames - before.frames)
      const sample: Sample = {
        fps: Math.round((drawn * 1000) / Math.max(1, now - before.at)),
        worst: stats.samples > 0 && stats.maxMs !== undefined ? stats.maxMs : null,
        p90: stats.samples > 0 && stats.p90Ms !== undefined ? stats.p90Ms : null,
      }
      kept.current = [...kept.current, sample].slice(-KEEP)
      setState({ samples: kept.current, p99: stats.samples > 0 ? stats.p99Ms ?? null : null })
    }
    read()
    const timer = setInterval(read, EVERY)
    return () => clearInterval(timer)
  }, [able])
  return able ? state : null
}

/** Bars, newest on the right, drawn as plain boxes. `line` marks a value across the graph. */
function Bars({ values, count = KEEP, top, height, bar, tint, line }: { values: (number | null)[]; count?: number; top: number; height: number; bar: number; tint: (value: number) => string; line?: number }) {
  const { colors } = useLook()
  const padded = [...Array(Math.max(0, count - values.length)).fill(null), ...values]
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', position: 'relative', gap: 1, height, flexShrink: 0 }}>
      {line !== undefined && line <= top && (
        <div style={{ position: 'absolute', left: 0, right: 0, bottom: Math.round((line / top) * height), height: 1, backgroundColor: colors.hairlineStrong }} />
      )}
      {padded.map((value, at) => (
        <div key={at} style={{ width: bar, flexShrink: 0, height: value === null ? 1 : Math.max(1, Math.round((Math.min(value, top) / top) * height)), borderRadius: 1, backgroundColor: value === null ? colors.surface3 : tint(value) }} />
      ))}
    </div>
  )
}

function Figure({ label, value, tone }: { label: string; value: string; tone?: string }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 2, flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
      <Text size="label" tone="subtle">{label}</Text>
      <text style={{ color: tone ?? colors.ink, fontSize: 15 * scale, fontWeight: 600 }}>{value}</text>
    </div>
  )
}

/** While on, asks for a frame about every 8 ms, about the pace of the frame loop, so the graphs show what drawing costs
 * when the window never rests. The renderer has no switch of its own for this: a dot nobody can see changes each time. */
function Pulse() {
  const [tick, setTick] = useState(0)
  useEffect(() => {
    const timer = setInterval(() => setTick(at => (at + 1) % 1000), 8)
    return () => clearInterval(timer)
  }, [])
  return <div aria-hidden style={{ width: 1, height: 1, flexShrink: 0, opacity: tick % 2 ? 0.01 : 0, backgroundColor: '#ffffff' }} />
}

const ms = (value: number | null) => (value === null ? 'idle' : `${value.toFixed(1)} ms`)

export const FrameMeter = memo(function FrameMeter() {
  const { colors, scale } = useLook()
  const frames = useFrames()
  const [open, setOpen] = useState(false)
  const [continuous, setContinuous] = useState(false)
  const opener = useOpener(open, setOpen)
  if (!frames) return null
  const { samples, p99 } = frames
  const now = samples.at(-1)
  const timed = samples.map(sample => sample.worst).filter((value): value is number => value !== null)
  const worst = timed.length ? Math.max(...timed) : null
  const speed = (value: number) => (value <= BUDGET ? colors.success : value <= SLOW ? colors.warning : colors.danger)
  const fpsTop = Math.max(60, ...samples.map(sample => sample.fps))
  const timeTop = Math.max(SLOW + 4, ...timed)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', flexShrink: 0 }}>
      <Button
        testId="frame-meter"
        aria-label={`${now?.fps ?? 0} frames a second. Show the frame graphs`}
        onClick={opener.press}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 28 * scale, paddingLeft: 8, paddingRight: 10, borderRadius: radius.control, cursor: 'pointer', backgroundColor: open ? colors.surface2 : 'transparent', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        <Bars values={samples.slice(-16).map(sample => sample.fps)} count={16} top={fpsTop} height={14 * scale} bar={2} tint={() => colors.inkSubtle} />
        {continuous && <Pulse />}
        <div style={{ display: 'flex', width: 46 * scale, justifyContent: 'end' }}>
          <text style={{ color: continuous ? colors.accentText : colors.inkMuted, fontSize: 12.5 * scale, fontWeight: 500, whiteSpace: 'nowrap' }}>{`${now?.fps ?? 0} fps`}</text>
        </div>
      </Button>
      {open && (
        <Floating role="dialog" testId="frame-graphs" side="bottom" align="end" width={300 * scale} padding={16} gap={14} onEscape={() => setOpen(false)} onOutside={opener.outside}>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
            <Text weight={600}>Performance</Text>
            <Text size="xs" tone="subtle">The last 30 seconds. A still window draws nothing, so it reads near 0.</Text>
          </div>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
              <Text>Redraw continuously</Text>
              <Text size="xs" tone="subtle">Draws every frame, even when nothing changes.</Text>
            </div>
            <Switch testId="frame-continuous" label="Redraw continuously" on={continuous} onChange={setContinuous} />
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline' }}>
              <div style={{ display: 'flex', flexGrow: 1 }}><Text size="label" tone="subtle" weight={500}>Frames a second</Text></div>
              <Text size="label" tone="muted">{`${now?.fps ?? 0} fps`}</Text>
            </div>
            <Bars values={samples.map(sample => sample.fps)} top={fpsTop} height={44 * scale} bar={3} tint={() => colors.accent} />
          </div>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline' }}>
              <div style={{ display: 'flex', flexGrow: 1 }}><Text size="label" tone="subtle" weight={500}>Slowest frame</Text></div>
              <Text size="label" tone="muted">{`line at ${BUDGET} ms`}</Text>
            </div>
            <Bars values={samples.map(sample => sample.worst)} top={timeTop} height={44 * scale} bar={3} tint={speed} line={BUDGET} />
          </div>
          <div style={{ display: 'flex', flexDirection: 'row', gap: 12, paddingTop: 2 }}>
            <Figure label="p90 now" value={ms(now?.p90 ?? null)} />
            <Figure label="p99 now" value={ms(p99)} />
            <Figure label="Worst" value={ms(worst)} tone={worst === null ? undefined : speed(worst)} />
          </div>
        </Floating>
      )}
    </div>
  )
})
