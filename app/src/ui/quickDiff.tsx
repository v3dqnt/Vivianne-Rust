// The renderer's own diff, under our header. It draws a header of its own that cannot be turned off, so its box starts
// that much above the part that shows. A box as wide as the longest line stands in one that scrolls sideways.
import { useMemo } from 'react'
import { fill } from './layout'
import type { QuickPatch } from './quickPatch'
import { useLook } from './theme'
import { codeType, syntaxFor } from './typeset'

const HEADER = 30

export function QuickDiff({ made }: { made: QuickPatch }) {
  const { colors, dark, scale } = useLook()
  const { fontSize, lineHeight } = codeType(scale)
  // A new object would have every line coloured again.
  const theme = useMemo(
    () => ({
      appearance: dark ? ('dark' as const) : ('light' as const),
      bg: colors.canvas, text: colors.ink, textMuted: colors.inkMuted, textFaint: colors.inkSubtle, textDim: colors.inkSubtle,
      codeText: colors.ink, border: colors.hairline, diffAdd: colors.success, diffDel: colors.danger, diffHunkBg: colors.surface1,
      fontMono: 'Consolas', syntax: syntaxFor(dark),
      metrics: { diffTextSize: fontSize, diffLineHeight: lineHeight, diffFileHeaderHeight: HEADER, diffHunkHeaderHeight: 26 * scale },
    }),
    [colors, dark, fontSize, lineHeight, scale],
  )
  const wide = Math.ceil(made.columns * fontSize * 0.55 + 150 * scale)
  return (
    <div testId="diff-lines" style={{ display: 'flex', flexDirection: 'row', ...fill, width: '100%', overflowX: 'scroll', overflowY: 'hidden', scrollbarColor: colors.hairlineStrong }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexShrink: 0, minWidth: wide, minHeight: 0 }}>
        <diff patch={made.patch} wordDiff scroll theme={theme} style={{ ...fill, width: '100%', marginTop: -HEADER }} />
      </div>
    </div>
  )
}
