// The sidebar's two movements: the picked row's fill sliding from row to row, and rows easing in when they are new to
// the list, one after another when the whole project changes. Both stay still when motion is turned down.
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { motion } from '@gpuix/react'
import { radius, useLook } from '../../ui/theme'

/** A sidebar row's height and the gap under it: every row in a sliding list is this tall. */
export const ROW = 28
const STEP = ROW + 1
const EASE_OUT: [number, number, number, number] = [0.23, 1, 0.32, 1]

/** A column of rows with one fill behind the picked one. `at` is its place, or -1 when none is picked: the fill
 * then fades where it was, and fades back from there. */
export function Sliding({ at, children }: { at: number; children: ReactNode }) {
  const { colors, reducedMotion } = useLook()
  const last = useRef(at)
  if (at >= 0) last.current = at
  return (
    <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', gap: 1, flexShrink: 0 }}>
      {last.current >= 0 && (
        <motion.div
          initial={false}
          animate={{ top: last.current * STEP, opacity: at >= 0 ? 1 : 0 }}
          transition={{ duration: reducedMotion ? 0 : 0.22, ease: EASE_OUT }}
          style={{ position: 'absolute', left: 0, right: 0, height: ROW, borderRadius: radius.control, backgroundColor: colors.surface3, pointerEvents: 'none' }}
        />
      )}
      {children}
    </div>
  )
}

/** Whether the list has been drawn once already: what mounts after that is new to it. */
export function useDrawn() {
  const drawn = useRef(false)
  useEffect(() => {
    drawn.current = true
  }, [])
  return drawn
}

/** A row that eases in when it is new to the list and closes its space when it leaves. A later place takes a
 * little longer, so a whole list arrives from the top down. */
export function Arrive({ fresh, leaving, at, children }: { fresh: boolean; leaving?: boolean; at: number; children: ReactNode }) {
  const { reducedMotion } = useLook()
  const opens = fresh && !reducedMotion
  return (
    <motion.div
      initial={opens ? { opacity: 0, top: 8 } : false}
      animate={leaving ? { opacity: 0, top: 0, height: 0 } : { opacity: 1, top: 0, ...(leaving === false ? { height: ROW } : {}) }}
      transition={{ duration: reducedMotion ? 0 : leaving ? LEAVES / 1000 : 0.18 + Math.min(at, 8) * 0.035, ease: EASE_OUT }}
      style={{ display: 'flex', flexDirection: 'column', position: 'relative', flexShrink: 0, overflow: 'hidden' }}
    >
      {children}
    </motion.div>
  )
}

/** How long a row takes to close, in milliseconds. */
const LEAVES = 140

/** The rows with the ones just taken away still in their places, marked leaving, until they have closed. A whole list
 * swapped for another (a change of project) leaves at once. */
export function useLeaving<T extends { id: string }>(rows: T[]): (T & { leaving?: boolean })[] {
  const { reducedMotion } = useLook()
  const shown = useRef<(T & { leaving?: boolean })[]>(rows)
  const [, again] = useState(0)
  const kept = new Set(rows.map(row => row.id))
  const swapped = shown.current.length > 0 && !shown.current.some(row => kept.has(row.id))
  const next: (T & { leaving?: boolean })[] = [...rows]
  if (!swapped && !reducedMotion) {
    shown.current.forEach((row, at) => {
      if (!kept.has(row.id)) next.splice(Math.min(at, next.length), 0, { ...row, leaving: true })
    })
  }
  shown.current = next
  const going = next.filter(row => row.leaving).map(row => row.id).join()
  useEffect(() => {
    if (!going) return
    const gone = setTimeout(() => {
      shown.current = shown.current.filter(row => !row.leaving)
      again(n => n + 1)
    }, LEAVES)
    return () => clearTimeout(gone)
  }, [going])
  return next
}

/** A running thread's line: a short light travelling along the foot of its row. It stands still with motion reduced. */
export function Working({ color }: { color: string }) {
  const { reducedMotion } = useLook()
  const [far, setFar] = useState(false)
  useEffect(() => {
    if (reducedMotion) return
    const first = setTimeout(() => setFar(true), 30)
    const turn = setInterval(() => setFar(now => !now), 1100)
    return () => (clearTimeout(first), clearInterval(turn))
  }, [reducedMotion])
  return (
    <div style={{ position: 'absolute', left: 8, right: 8, bottom: 1, height: 2, pointerEvents: 'none' }}>
      <motion.div
        initial={false}
        animate={{ left: reducedMotion ? 0 : far ? 172 : 0 }}
        transition={{ duration: reducedMotion ? 0 : 1.1, ease: 'easeInOut' }}
        style={{ position: 'absolute', top: 0, width: 40, height: 2, borderRadius: 1, backgroundColor: color, opacity: 0.7 }}
      />
    </div>
  )
}

/** One flash over a row when its work ends. */
export function Finished({ running, color }: { running: boolean; color: string }) {
  const { reducedMotion } = useLook()
  const was = useRef(running)
  const [flash, setFlash] = useState(0)
  useEffect(() => {
    const ended = was.current && !running
    was.current = running
    if (!ended || reducedMotion) return
    setFlash(n => n + 1)
    const done = setTimeout(() => setFlash(0), 1000)
    return () => clearTimeout(done)
  }, [running, reducedMotion])
  if (!flash) return null
  return (
    <motion.div
      key={flash}
      initial={{ opacity: 0.28 }}
      animate={{ opacity: 0 }}
      transition={{ duration: 0.9, ease: 'easeIn' }}
      style={{ position: 'absolute', left: 0, right: 0, top: 0, bottom: 0, borderRadius: radius.control, backgroundColor: color, pointerEvents: 'none' }}
    />
  )
}
