// What moves, and how. Only what appears over the page moves, and only as it appears: it fades in, a menu and a box
// from a few pixels off where it will stand. What the keyboard opens or changes (pages, the sidebar, the terminal,
// suggestions) does not move, and neither do words as they arrive. Closing is at once. With motion reduced there is
// the fade alone.
import type { ReactNode } from 'react'
import { motion, type StyleDesc } from '@gpuix/react'
import { useLook } from './theme'

const EASE_OUT: [number, number, number, number] = [0.23, 1, 0.32, 1]

/** Seconds each takes to arrive. */
const TAKES = { tip: 0.125, menu: 0.15, box: 0.25 } as const

/** Once a tip has been up, the next one asked for this soon after comes at once: no rest, no fade. */
const WARM = 400
let tipsUp = 0
let tipPutAway = -Infinity
let quick = false
// The one being left may still be up when the next is entered, so one that is up counts too.
const warm = () => tipsUp > 0 || Date.now() - tipPutAway < WARM
export const tips = {
  warm,
  /** Whether the tip that went up last came at once. */
  quick: () => quick,
  up: () => {
    quick = warm()
    tipsUp++
  },
  putAway: () => {
    tipsUp--
    tipPutAway = Date.now()
  },
}

export function Appear({ as, from = 0, now = false, style, children }: {
  as: keyof typeof TAKES
  /** How many pixels below where it will stand it starts; negative for above. */
  from?: number
  /** Whole from the first moment. */
  now?: boolean
  style?: StyleDesc
  children: ReactNode
}) {
  const top = useLook().reducedMotion ? 0 : from
  return (
    <motion.div initial={now ? false : { opacity: 0, top }} animate={{ opacity: 1, top: 0 }} transition={{ duration: TAKES[as], ease: EASE_OUT }} style={{ display: 'flex', flexDirection: 'column', position: 'relative', minWidth: 0, ...style }}>
      {children}
    </motion.div>
  )
}
