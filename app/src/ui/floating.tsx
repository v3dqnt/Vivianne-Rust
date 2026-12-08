// What floats from a button: a list of choices, or anything else that Escape or a press elsewhere closes.
import { useRef, type ReactNode } from 'react'
import { DismissableLayer } from '@gpuix/react'
import { Appear } from './motion'
import { useOverlay } from './overlays'
import { floating } from './raised'
import { radius, useLook } from './theme'

/** What the button does: open, or close. A press on the button while open is first a press outside what floats, so it
 * must not open it again. */
export function useOpener(open: boolean, set: (open: boolean) => void) {
  const justClosed = useRef(false)
  return {
    press: () => {
      if (!justClosed.current) set(!open)
      justClosed.current = false
    },
    outside: () => {
      justClosed.current = true
      setTimeout(() => (justClosed.current = false), 200)
      set(false)
    },
  }
}

export function Floating({ side, align, role, testId, onEscape, onOutside, width, minWidth, maxWidth, padding = 3, gap = 0, children }: {
  /** Where it floats: over a button that sits at the bottom of the window. */
  side: 'top' | 'bottom'
  /** Which edge of the button it lines up with. */
  align: 'start' | 'end'
  role: 'menu' | 'dialog'
  testId?: string
  onEscape: () => void
  onOutside: () => void
  width?: number
  minWidth?: number
  maxWidth?: number
  padding?: number
  gap?: number
  children: ReactNode
}) {
  const { colors, font, dark } = useLook()
  useOverlay()
  return (
    <DismissableLayer onEscapeKeyDown={onEscape}>
      {/* Left to itself the layer shows dark behind the box's rounded corners. */}
      <anchored side={side} align={align} gap={4} fit="snap" snapMargin={8} deferred priority={1} occlude style={{ backgroundColor: '#00000000', borderRadius: radius.composer }}>
        {/* It comes from the side its button is on. */}
        <Appear as="menu" from={side === 'bottom' ? -4 : 4}>
          <div testId={testId} role={role} onMouseDownOutside={onOutside} style={{ display: 'flex', flexDirection: 'column', gap, width, minWidth, maxWidth, padding, borderRadius: radius.composer, backgroundColor: colors.surface1, boxShadow: floating(dark), fontFamily: font }}>
            {children}
          </div>
        </Appear>
      </anchored>
    </DismissableLayer>
  )
}
