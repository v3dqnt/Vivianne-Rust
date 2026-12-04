// The strip over the page, in place of a header bar: the page's name on the left, and the sidebar's button while the
// sidebar is hidden; a thread's menu on the right.
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { CollapseButton } from './CollapseButton'
import { ConversationMenu, type PickFolder } from './ConversationMenu'
import { namedAbove } from './page'
import type { Shell } from './useShell'

export function TitleStrip({ shell, sidebarOpen, onSidebar, pickFolder }: { shell: Shell; sidebarOpen: boolean; onSidebar: () => void; pickFolder: PickFolder }) {
  const { page } = shell
  const name = namedAbove(page)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 36, flexShrink: 0, paddingLeft: 12, paddingRight: 8 }}>
      {!sidebarOpen && <CollapseButton onPress={onSidebar} />}
      {page.name === 'trace' && <IconButton testId="trace-back" icon="back" label="Back to the chat" onPress={() => shell.go({ name: 'thread', id: page.id })} />}
      {name && <Text testId="strip-name" tone="muted" weight={600}>{name}</Text>}
      <div style={{ display: 'flex', flexGrow: 1 }} />
      {page.name === 'thread' && <ConversationMenu key={page.id} thread={page.id} session={shell.session} pickFolder={pickFolder} onTrace={() => shell.go({ name: 'trace', id: page.id })} onProblem={shell.report} />}
    </div>
  )
}
