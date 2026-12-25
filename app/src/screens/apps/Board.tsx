// A board: columns of cards, each with buttons the person can press. The app collects the presses.
import type { AppColumn } from '../../bridge/panels'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

export function Board({ app, columns, onPress }: { app: string; columns: AppColumn[]; onPress: (app: string, card: string, action: string) => void }) {
  const { colors } = useLook()
  // The accent a column's dot takes: the theme's own, in the order the columns come.
  const dots = [colors.accent, colors.warning, colors.success]
  return (
    <div style={{ display: 'flex', flexDirection: 'row', gap: 12, alignItems: 'flex-start' }}>
      {columns.map((column, at) => (
        <div key={column.title} testId={`column-${column.title}`} style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0, gap: 8, padding: 12, borderRadius: radius.surface, backgroundColor: colors.recess }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, paddingLeft: 4, paddingRight: 4, paddingBottom: 4 }}>
            <div style={{ width: 8, height: 8, borderRadius: 4, backgroundColor: dots[at % dots.length] }} />
            <Text size="sm" weight={600}>{column.title}</Text>
            <Text size="xs" tone="subtle">{String(column.cards.length)}</Text>
          </div>
          {column.cards.length === 0 && <Text size="xs" tone="subtle">Nothing here.</Text>}
          {column.cards.map(card => (
            <div key={card.id} testId={`card-${card.id}`} style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 12, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
              <Text>{card.title}</Text>
              {card.actions.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
                  {card.actions.map(action => (
                    <PressButton key={action} kind="quiet" testId={`card-${card.id}-${action}`} onPress={() => onPress(app, card.id, action)}>{action}</PressButton>
                  ))}
                </div>
              )}
            </div>
          ))}
        </div>
      ))}
    </div>
  )
}
