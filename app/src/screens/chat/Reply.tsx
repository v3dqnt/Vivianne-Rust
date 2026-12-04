// A reply, drawn as markdown and readable by a screen reader.
import { useLook } from '../../ui/theme'
import { plain } from './plain'

export function Reply({ source }: { source: string }) {
  const { colors, font, dark } = useLook()
  return (
    <div role="document" aria-label={plain(source)} style={{ display: 'flex', flexDirection: 'column' }}>
      <markdown
        source={source}
        theme={{ appearance: dark ? 'dark' : 'light', text: colors.ink, textMuted: colors.inkMuted, accent: colors.accentText, border: colors.hairline, codeText: colors.ink, codeWash: colors.recess, bg: colors.canvas, fontSans: font, fontMono: 'Consolas' }}
      />
    </div>
  )
}
