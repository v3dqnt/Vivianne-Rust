// A reply, drawn as markdown and readable by a screen reader. Its code blocks are drawn here, so their lines wrap: a
// flat well, the language the fence named over it and a copy button beside that.
import { memo } from 'react'
import { copyText } from '../../bridge/panels'
import { IconButton } from '../../ui/button'
import { CodeLines } from '../../ui/code'
import { radius, SECONDARY, useLook } from '../../ui/theme'
import { blocks } from './blocks'
import { plain } from './plain'

function CodeBlock({ code, lang }: { code: string; lang?: string }) {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, flexShrink: 0, borderRadius: radius.surface, backgroundColor: colors.recess }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', height: 30, paddingLeft: 12, paddingRight: 4 }}>
        <text style={{ color: colors.inkSubtle, fontFamily: SECONDARY, fontSize: 11 * scale, fontWeight: 600 }}>{lang || 'code'}</text>
        <IconButton icon="copy" label="Copy the code" box={24} glyph={13} onPress={() => void copyText(code)} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, paddingLeft: 12, paddingRight: 12, paddingBottom: 12 }}>
        <CodeLines code={code} />
      </div>
    </div>
  )
}

export const Reply = memo(function Reply({ source }: { source: string }) {
  const { colors, font, dark } = useLook()
  return (
    <div role="document" aria-label={plain(source)} style={{ display: 'flex', flexDirection: 'column', gap: 10, minWidth: 0 }}>
      {blocks(source).map((block, at) =>
        block.kind === 'words' ? (
          <markdown
            key={at}
            source={block.text}
            theme={{ appearance: dark ? 'dark' : 'light', text: colors.ink, textMuted: colors.inkMuted, accent: colors.accentText, border: colors.hairline, codeText: colors.ink, codeWash: colors.surface2, bg: colors.canvas, fontSans: font, fontMono: 'Consolas' }}
          />
        ) : (
          <CodeBlock key={at} code={block.text} lang={block.lang} />
        ),
      )}
    </div>
  )
})
