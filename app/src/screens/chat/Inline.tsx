// The markdown element with the conversation's colours and type, for a reply's paragraphs (`Reply`) and for the small
// pieces that are drawn by hand: the words of a list item or a table cell (`Lists`, `Tables`).
import { useLook } from '../../ui/theme'
import { SECONDARY } from '../../ui/theme'
import { mdMetrics, syntaxFor } from '../../ui/typeset'
import { useFit } from '../../ui/code'

/** The words of a piece, in General Sans (`reads`) or in Quicksand (`labels`). */
export type Face = 'reads' | 'labels'

export function useMarkdownLook(face: Face = 'reads', size?: number) {
  const { colors, font, dark } = useLook()
  const fit = useFit()
  const metrics = mdMetrics(fit)
  const sized = size ? { ...metrics, mdTextSize: size * fit.scale, mdLineHeight: Math.round(size * 1.55 * fit.scale) } : metrics
  const theme = {
    appearance: dark ? ('dark' as const) : ('light' as const),
    text: colors.ink,
    textMuted: colors.inkMuted,
    textFaint: colors.inkSubtle,
    accent: colors.accentText,
    border: colors.hairlineStrong,
    codeText: colors.ink,
    codeWash: colors.surface2,
    bg: colors.canvas,
    fontSans: face === 'reads' ? font : SECONDARY,
    fontMono: 'Consolas',
    syntax: syntaxFor(dark),
    metrics: sized,
  }
  return { theme, metrics: sized, fit }
}

/** One run of words in a line (no blocks between): a list item's text, a table cell's. */
export function Inline({ text, face = 'reads', size }: { text: string; face?: Face; size?: number }) {
  const { theme } = useMarkdownLook(face, size)
  return <markdown source={text} theme={{ ...theme, metrics: { ...theme.metrics, mdBlockGap: 0 } }} />
}
