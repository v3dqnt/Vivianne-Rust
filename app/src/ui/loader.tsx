// The app's loading marks for long work: a 3×3 pixel grid with a chevron wave driving right, a label that breathes,
// and a running time in tenths. The wave's cycle (650 ms) is shorter than its sweep, so two fronts are always in
// flight. Under reduced motion the grid holds still at its dim state and the label stays put; the time still runs.
// gpuix has no keyframes, so one timer per mark sets each cell's opacity.
import { type ReactNode, useEffect, useState } from 'react'
import { useLook } from './theme'

/** Each cell's delay: its column, plus its distance from the middle row, so the front is a chevron pointing right. */
const CHEVRON = Array.from({ length: 9 }, (_, i) => ((i % 3) + Math.abs(Math.floor(i / 3) - 1)) * 90)
const CYCLE = 650
const DIM = 0.15
const FRAME = 50

/** How lit a cell is `t` ms into its own cycle: a quick rise and a slower fall, dim the rest of the time. */
export function lit(t: number): number {
  const at = ((t % CYCLE) + CYCLE) % CYCLE
  const rise = 160
  const fall = 330
  if (at < rise) return DIM + (1 - DIM) * (at / rise)
  if (at < rise + fall) return 1 - (1 - DIM) * ((at - rise) / fall)
  return DIM
}

/** Milliseconds since mount, stepped every `every` ms; still under reduced motion unless `always`. */
export function useClock(every: number, always = false): number {
  const { reducedMotion } = useLook()
  const [now, setNow] = useState(0)
  useEffect(() => {
    if (reducedMotion && !always) return
    const start = Date.now()
    const timer = setInterval(() => setNow(Date.now() - start), every)
    return () => clearInterval(timer)
  }, [every, always, reducedMotion])
  return now
}

export function PixelGrid({ color, cell = 4, gap = 1.5, testId }: { color?: string; cell?: number; gap?: number; testId?: string }) {
  const { colors, reducedMotion } = useLook()
  const now = useClock(FRAME)
  const ink = color ?? colors.ink
  const side = cell * 3 + gap * 2
  return (
    <div testId={testId} aria-hidden style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', width: side, height: side, gap, flexShrink: 0 }}>
      {CHEVRON.map((delay, i) => (
        <div key={i} style={{ width: cell, height: cell, borderRadius: 1, backgroundColor: ink, opacity: reducedMotion ? DIM : lit(now - delay) }} />
      ))}
    </div>
  )
}

/** A label that breathes between faint and full while work goes on. */
export function Breathing({ children }: { children: ReactNode }) {
  const { reducedMotion } = useLook()
  const now = useClock(FRAME)
  const opacity = reducedMotion ? 1 : 0.6 + 0.4 * (0.5 + 0.5 * Math.cos((now / 1400) * 2 * Math.PI))
  return <div style={{ display: 'flex', minWidth: 0, opacity }}>{children}</div>
}

/** `12.3s`, then `2m 05.1s`. */
export function elapsed(ms: number): string {
  const tenths = Math.max(0, Math.floor(ms / 100))
  const seconds = tenths / 10
  if (seconds < 60) return `${seconds.toFixed(1)}s`
  const minutes = Math.floor(seconds / 60)
  return `${minutes}m ${(seconds - minutes * 60).toFixed(1).padStart(4, '0')}s`
}

/** Whole seconds in words, for a finished step: `Thought for 4 seconds`. */
export function spent(ms: number): string {
  const s = Math.max(1, Math.round(ms / 1000))
  if (s < 60) return `${s} second${s === 1 ? '' : 's'}`
  const m = Math.round(s / 60)
  return `${m} minute${m === 1 ? '' : 's'}`
}

/** The time since `since` (a Date.now() stamp), in tenths, ticking even under reduced motion. */
export function useSince(since: number): number {
  useClock(100, true)
  return Date.now() - since
}

/** A drop of liquid metal: its corners swell and settle out of step, so it wobbles like something poured, and a bright
 * band of reflection slides round it. `hue` tints the metal (none is plain silver). Still under reduced motion. */
export function MetalDrop({ size = 16, hue, testId }: { size?: number; hue?: number; testId?: string }) {
  const { reducedMotion } = useLook()
  const now = useClock(FRAME)
  const t = reducedMotion ? 0 : now / 1000
  const wave = (speed: number, phase: number) => 0.5 + 0.5 * Math.sin(t * speed + phase)
  // Each corner between a third and two thirds of the side: round enough to stay a drop, uneven enough to move.
  const corner = (speed: number, phase: number) => size * (0.32 + 0.3 * wave(speed, phase))
  const tint = (light: number) => (hue === undefined ? `hsl(220, 6%, ${light}%)` : `hsl(${hue}, 32%, ${light}%)`)
  const shine = 0.15 + 0.7 * wave(1.3, 0)
  return (
    <div
      testId={testId}
      aria-hidden
      style={{
        width: size,
        height: size,
        flexShrink: 0,
        borderTopLeftRadius: corner(2.1, 0),
        borderTopRightRadius: corner(1.7, 1.9),
        borderBottomRightRadius: corner(2.4, 3.7),
        borderBottomLeftRadius: corner(1.9, 5.1),
        background: {
          type: 'linear-gradient',
          angle: reducedMotion ? 135 : (t * 70) % 360,
          // The renderer takes two stops and no more: the band of light is where the second one falls.
          stops: [
            { color: tint(26), position: Math.max(0, shine - 0.6) },
            { color: tint(96), position: Math.min(1, shine + 0.15) },
          ],
        },
      }}
    />
  )
}
