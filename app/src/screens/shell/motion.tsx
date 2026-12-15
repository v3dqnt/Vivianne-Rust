// The sidebar's two movements: the picked row's fill sliding from row to row, and rows easing in when they are new to
// the list, one after another when the whole project changes. Both stay still when motion is turned down.
import { useEffect, useRef, type ReactNode } from 'react'
import { motion } from '@gpuix/react'
import { radius, useLook } from '../../ui/theme'

/** A sidebar row's height and the gap under it: every row in a sliding list is this tall. */
const ROW = 28
const STEP = ROW + 1
const EASE_OUT: [number, number, number, number] = [0.23, 1, 0.32, 1]

/** A column of rows with one fill behind the picked one. `at` is its place, or -1 when none is picked. */
export function Sliding({ at, children }: { at: number; children: ReactNode }) {
  const { colors, reducedMotion } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', gap: 1, flexShrink: 0 }}>
      {at >= 0 && (
        <motion.div
          initial={false}
          animate={{ top: at * STEP }}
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

/** A row that eases in when it is new. A later place takes a little longer, so a whole list arrives from the top down. */
export function Arrive({ fresh, at, children }: { fresh: boolean; at: number; children: ReactNode }) {
  const { reducedMotion } = useLook()
  return (
    <motion.div
      initial={fresh && !reducedMotion ? { opacity: 0, top: 8 } : false}
      animate={{ opacity: 1, top: 0 }}
      transition={{ duration: 0.16 + Math.min(at, 8) * 0.035, ease: EASE_OUT }}
      style={{ display: 'flex', flexDirection: 'column', position: 'relative', flexShrink: 0 }}
    >
      {children}
    </motion.div>
  )
}
