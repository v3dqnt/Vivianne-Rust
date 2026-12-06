// A reply, drawn as markdown and readable by a screen reader. Its code blocks are drawn here, so their lines wrap.
import { CodeLines } from '../../ui/code'
import { sunk } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'
import { blocks } from './blocks'
import { plain } from './plain'

export function Reply({ source }: { source: string }) {
  const { colors, font, dark } = useLook()
  return (
    <div role="document" aria-label={plain(source)} style={{ display: 'flex', flexDirection: 'column', gap: 8, minWidth: 0 }}>
      {blocks(source).map((block, at) =>
        block.kind === 'words' ? (
          <markdown
            key={at}
            source={block.text}
            theme={{ appearance: dark ? 'dark' : 'light', text: colors.ink, textMuted: colors.inkMuted, accent: colors.accentText, border: colors.hairline, codeText: colors.ink, codeWash: colors.recess, bg: colors.canvas, fontSans: font, fontMono: 'Consolas' }}
          />
        ) : (
          <div key={at} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, padding: 12, borderRadius: radius.surface, backgroundColor: colors.recess, boxShadow: sunk(dark) }}>
            <CodeLines code={block.text} />
          </div>
        ),
      )}
    </div>
  )
}
