// What is being replied to: each quoted passage as a card marked in the accent, a few lines of it, and a way to drop it.
import { IconButton } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { soft } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'

export function QuoteCards({ quotes, onRemove }: { quotes: string[]; onRemove: (at: number) => void }) {
  const { colors, dark } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
      {quotes.map((quoted, at) => (
        <div key={quoted} testId={`quote-card-${at}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', gap: 8, paddingLeft: 10, paddingRight: 4, paddingTop: 6, paddingBottom: 6, borderRadius: radius.surface, backgroundColor: colors.surface2, boxShadow: soft(dark) }}>
          <Icon name="quote" color={colors.accentText} size={14} />
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, maxHeight: 54, overflow: 'hidden' }}>
            <Text tone="muted">{quoted}</Text>
          </div>
          <IconButton testId={`unquote-${at}`} icon="close" label="Remove this quote" onPress={() => onRemove(at)} />
        </div>
      ))}
    </div>
  )
}
