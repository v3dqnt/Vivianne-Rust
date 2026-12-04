// A line of text in the theme's type scale. GPUIX does not inherit colour, so every `<text>` is given one.
import { useState } from 'react'
import { radius, useLook } from './theme'

const SIZES = { label: 11, xs: 12, sm: 13, base: 15, lg: 17, title: 28 } as const

export interface TextProps {
  children: string
  size?: keyof typeof SIZES
  tone?: 'ink' | 'muted' | 'subtle' | 'accent' | 'danger'
  weight?: 400 | 500 | 600
  /** Cut off with an ellipsis instead of wrapping. */
  oneLine?: boolean
  /** Set in the code type. */
  mono?: boolean
  testId?: string
}

export function Text({ children, size = 'sm', tone = 'ink', weight = 400, oneLine, mono, testId }: TextProps) {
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
        fontWeight: weight,
        ...(mono ? { fontFamily: 'Consolas' } : {}),
        ...(oneLine ? { whiteSpace: 'nowrap' as const, textOverflow: 'ellipsis' as const, overflow: 'hidden' as const, minWidth: 0 } : {}),
      }}
    >
      {children}
    </text>
  )
}

/** One line cut with an ellipsis where it does not fit, saying the whole of itself under the pointer. For words of
 * no fixed length: a path, a command, a title, a name. */
export function Clipped(props: Omit<TextProps, 'oneLine'>) {
  const [over, setOver] = useState(false)
  return (
    <div onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', flexDirection: 'column', minWidth: 0 }}>
      <Text {...props} oneLine />
      {over && <Tip testId="whole">{props.children}</Tip>}
    </div>
  )
}

/** A few words floating under the thing the pointer is on: put it beside that thing, inside what is hovered. */
export function Tip({ children, testId }: { children: string; testId?: string }) {
  const { colors } = useLook()
  return (
    <anchored side="bottom" align="start" gap={4} fit="snap" snapMargin={8} deferred priority={2}>
      <div style={{ display: 'flex', maxWidth: 480, paddingLeft: 8, paddingRight: 8, paddingTop: 4, paddingBottom: 4, borderRadius: radius.control, borderWidth: 1, borderColor: colors.hairlineStrong, backgroundColor: colors.surface1 }}>
        <Text testId={testId} size="xs">{children}</Text>
      </div>
    </anchored>
  )
}
