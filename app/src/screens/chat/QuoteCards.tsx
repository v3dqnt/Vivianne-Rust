// What is being replied to: each quoted passage on a thin accent rail, a few lines of it, and a way to drop it.
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'

export function QuoteCards({ quotes, onRemove }: { quotes: string[]; onRemove: (at: number) => void }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      {quotes.map((quoted, at) => (
        <div key={quoted} testId={`quote-card-${at}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', gap: 10, paddingLeft: 4, paddingRight: 0 }}>
          <div style={{ display: 'flex', width: 2, alignSelf: 'stretch', flexShrink: 0, borderRadius: 1, backgroundColor: colors.accentText }} />
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, maxHeight: 54, overflow: 'hidden' }}>
            <Text tone="muted">{quoted}</Text>
          </div>
          <IconButton testId={`unquote-${at}`} icon="close" label="Remove this quote" box={22} glyph={12} onPress={() => onRemove(at)} />
        </div>
      ))}
    </div>
  )
}
