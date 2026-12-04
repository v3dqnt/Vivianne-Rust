// A line of text in the theme's type scale. GPUIX does not inherit colour, so every `<text>` is given one.
import { useLook } from './theme'

const SIZES = { label: 11, xs: 12, sm: 13, base: 15, lg: 17, title: 28 } as const

export interface TextProps {
  children: string
  size?: keyof typeof SIZES
  tone?: 'ink' | 'muted' | 'subtle' | 'accent' | 'danger'
  weight?: 400 | 500 | 600
  /** Cut off with an ellipsis instead of wrapping. */
  oneLine?: boolean
  testId?: string
}

export function Text({ children, size = 'sm', tone = 'ink', weight = 400, oneLine, testId }: TextProps) {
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
        ...(oneLine ? { whiteSpace: 'nowrap' as const, textOverflow: 'ellipsis' as const, overflow: 'hidden' as const, minWidth: 0 } : {}),
      }}
    >
      {children}
    </text>
  )
}
