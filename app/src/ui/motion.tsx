// What moves, and how. What appears over the page fades in, a menu and a box from a few pixels off where it will
// stand. A page fades in when it changes, and the sidebar slides open and shut. The terminal and suggestions do not
// move, and neither do words as they arrive. Closing is at once, except the sidebar's. With motion reduced, pages
// still fade and the sidebar opens and shuts at once.
import { useEffect, useMemo, useRef, useState, type ReactNode } from 'react'
import { motion, type StyleDesc } from '@gpuix/react'
import { useLook } from './theme'

const EASE_OUT: [number, number, number, number] = [0.23, 1, 0.32, 1]
/** The curve for a panel sliding along the window's edge. */
const EASE_DRAWER: [number, number, number, number] = [0.32, 0.72, 0, 1]

/** Seconds each takes to arrive. */
const TAKES = { tip: 0.12, menu: 0.16, box: 0.2 } as const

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

/** The pages already shown once: coming back to one shows it at once, with nothing to wait for. */
const shownPages = new Set<string>()

/** A page: it fades in the first time `page` is shown. Only opacity moves, so nothing is laid out again. */
export function PageFade({ page, style, children }: { page: string; style?: StyleDesc; children: ReactNode }) {
  const first = useMemo(() => {
    const before = shownPages.has(page)
    shownPages.add(page)
    return !before
  }, [page])
  return (
    <motion.div key={page} initial={first ? { opacity: 0 } : false} animate={{ opacity: 1 }} transition={{ duration: 0.14, ease: EASE_OUT }} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, ...style }}>
      {children}
    </motion.div>
  )
}

/**
 * A panel at the window's edge that folds between a wide face and a narrow one. The width slides and the face coming
 * in fades up, keeping its own width and clipped, so it is not laid out again on each frame. The face going out is
 * gone at once: two of every button would share the place, and a press could land on the one that is leaving.
 */
export function Fold({ open, width, narrow, wide, rail }: { open: boolean; width: number; narrow: number; wide: ReactNode; rail: ReactNode }) {
  const takes = useLook().reducedMotion ? 0 : 0.26
  const first = useRef(true)
  useEffect(() => {
    first.current = false
  }, [])
  return (
    <motion.div
      initial={false}
      animate={{ width: open ? width : narrow }}
      transition={{ duration: takes, ease: EASE_DRAWER }}
      style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, height: '100%', width: open ? width : narrow, overflow: 'hidden' }}
    >
      <motion.div
        key={open ? 'wide' : 'rail'}
        initial={first.current ? false : { opacity: 0 }}
        animate={{ opacity: 1 }}
        transition={{ duration: takes, ease: EASE_OUT }}
        style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, height: '100%', width: open ? width : narrow }}
      >
        {open ? wide : rail}
      </motion.div>
    </motion.div>
  )
}

/**
 * A panel at the window's edge that slides open and shut by its width. What is inside keeps its own width and is
 * clipped, so it is not laid out again on each frame. It is taken away once the slide's time is up: a timer, not the
 * renderer's word that the slide ended, so it goes even where no frames are drawn.
 */
export function Drawer({ open, width, children }: { open: boolean; width: number; children: ReactNode }) {
  const takes = useLook().reducedMotion ? 0 : 0.22
  const [shown, setShown] = useState(open)
  const first = useRef(true)
  useEffect(() => {
    first.current = false
    if (open) return setShown(true)
    const away = setTimeout(() => setShown(false), takes * 1000)
    return () => clearTimeout(away)
  }, [open, takes])
  if (!open && !shown) return null
  return (
    <motion.div
      initial={first.current ? false : { width: 0 }}
      animate={{ width: open ? width : 0 }}
      transition={{ duration: takes, ease: EASE_DRAWER }}
      style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, height: '100%', overflow: 'hidden' }}
    >
      {children}
    </motion.div>
  )
}
