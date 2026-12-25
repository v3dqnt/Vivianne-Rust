// A line of text in the theme's type scale. GPUIX does not inherit colour, so every `<text>` is given one.
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { useGpuixRequired } from '@gpuix/react'
import { Appear, tips } from './motion'
import { floating } from './raised'
import { radius, SECONDARY, useLook } from './theme'
import { LEADING, TYPE } from './typeset'

/** `xs` is the label size under its older name: nothing is set smaller than 12. */
const SIZES = { label: TYPE.label, xs: TYPE.label, sm: TYPE.small, base: TYPE.body, lg: TYPE.large, title: TYPE.title } as const
const LINES = { label: LEADING.label, xs: LEADING.label, sm: LEADING.small, base: LEADING.body, lg: LEADING.large, title: LEADING.title } as const

export interface TextProps {
  children: string
  size?: keyof typeof SIZES
  tone?: 'ink' | 'muted' | 'subtle' | 'accent' | 'danger'
  weight?: 400 | 500 | 600
  /** Cut off with an ellipsis instead of wrapping. */
  oneLine?: boolean
  /** Take the room that is left in a row, however long the words are. */
  grow?: boolean
  /** Set in the code type. */
  mono?: boolean
  /** Set in the second typeface; small and faint words are without asking. */
  second?: boolean
  testId?: string
}

export function Text({ children, size = 'sm', tone = 'ink', weight = 400, oneLine, grow, mono, second = false, testId }: TextProps) {
  const { colors, scale } = useLook()
  const color = {
    ink: colors.ink,
    muted: colors.inkMuted,
    subtle: colors.inkSubtle,
    accent: colors.accentText,
    danger: colors.danger,
  }[tone]
  return (
    <text
      testId={testId}
      style={{
        color,
        fontSize: SIZES[size] * scale,
        lineHeight: Math.round(SIZES[size] * LINES[size] * scale),
        fontWeight: weight === 600 ? 500 : weight,
        ...(mono ? { fontFamily: 'Consolas' } : second ? { fontFamily: SECONDARY } : {}),
        ...(oneLine ? { whiteSpace: 'nowrap' as const, textOverflow: 'ellipsis' as const, overflow: 'hidden' as const, minWidth: 0 } : {}),
        ...(grow ? { flexGrow: 1, flexBasis: 0 } : {}),
      }}
    >
      {children}
    </text>
  )
}

/** How long the pointer rests on something before its words show. */
const REST = 450
/** Closer to the window's foot than this, the words float above: below, they would be pushed back over the thing
 * itself, which then loses the pointer, hides them, finds the pointer again, and so on. */
const FOOT = 72

/** When to show a tip, and on which side. Put `on` on the element that is hovered. It waits for the pointer to rest,
 * and letting go of a press puts the words away: what was pressed often opens something over them. It listens for the
 * release and not the press: a wrapper that hears both the press and the move takes the press from a button inside. */
export function useTip() {
  const [side, setSide] = useState<'top' | 'bottom' | null>(null)
  const timer = useRef<ReturnType<typeof setTimeout> | null>(null)
  // Asked when the tip shows, not watched: every clipped line and icon button has one of these, and a watched size is a
  // timer apiece.
  const renderer = useGpuixRequired() as unknown as { getWindowSize?: () => { height: number } }
  /** Where the pointer is down the window. Only a move says: entering does not. */
  const y = useRef(0)
  const put = () => {
    if (timer.current) clearTimeout(timer.current)
    timer.current = null
    if (up.current) tips.putAway()
    up.current = false
    setSide(null)
  }
  const up = useRef(false)
  useEffect(() => () => {
    if (timer.current) clearTimeout(timer.current)
    if (up.current) tips.putAway()
    up.current = false
  }, [])
  return {
    side,
    on: {
      onMouseEnter: () => {
        put()
        // The wait of nothing still lets the move that follows say where the pointer is.
        const show = () => {
          up.current = true
          tips.up()
          setSide(y.current > (renderer.getWindowSize?.().height ?? Infinity) - FOOT ? 'top' : 'bottom')
        }
        timer.current = setTimeout(show, tips.warm() ? 0 : REST)
      },
      onMouseMove: (event: { y?: number }) => void (y.current = event.y ?? y.current),
      onMouseLeave: put,
      onMouseUp: put,
    },
  }
}

/** One line cut with an ellipsis where it does not fit, saying the whole of itself under the pointer. For words of
 * no fixed length: a path, a command, a title, a name. */
export function Clipped(props: Omit<TextProps, 'oneLine'>) {
  const tip = useTip()
  return (
    <div {...tip.on} style={{ display: 'flex', flexDirection: 'column', minWidth: 0 }}>
      <Text {...props} oneLine />
      {tip.side && <Tip testId="whole" side={tip.side}>{props.children}</Tip>}
    </div>
  )
}

/** A few words floating under the thing the pointer is on: put it beside that thing, inside what is hovered. */
export function Tip({ children, testId, side = 'bottom', card }: { children?: string | string[]; testId?: string; side?: 'top' | 'bottom'; card?: ReactNode }) {
  const { colors, dark } = useLook()
  const [quick] = useState(tips.quick)
  return (
    <anchored side={side} align="start" gap={6} fit="snap" snapMargin={8} deferred priority={2} style={{ backgroundColor: '#00000000', borderRadius: radius.control }}>
      <Appear as="tip" now={quick}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, maxWidth: 480, paddingLeft: 8, paddingRight: 8, paddingTop: 4, paddingBottom: 4, borderRadius: radius.control, backgroundColor: colors.surface2, boxShadow: floating(dark) }}>
          {card ?? (typeof children === 'string' ? <Text testId={testId} size="xs">{children}</Text> : children.map((line, at) => <Text key={at} testId={at === 0 ? testId : undefined} size="xs" tone={at === 0 ? 'ink' : 'muted'}>{line}</Text>))}
        </div>
      </Appear>
    </anchored>
  )
}
