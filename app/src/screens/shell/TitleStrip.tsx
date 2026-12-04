// The strip over the page, in place of a header bar: the page's name on the left, and the sidebar's button while the
// sidebar is hidden.
import { Text } from '../../ui/text'
import { CollapseButton } from './CollapseButton'
import { namedAbove, type Page } from './page'

export function TitleStrip({ page, sidebarOpen, onSidebar }: { page: Page; sidebarOpen: boolean; onSidebar: () => void }) {
  const name = namedAbove(page)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 36, flexShrink: 0, paddingLeft: 12, paddingRight: 8 }}>
      {!sidebarOpen && <CollapseButton onPress={onSidebar} />}
      {name && <Text testId="strip-name" tone="muted" weight={600}>{name}</Text>}
    </div>
  )
}
