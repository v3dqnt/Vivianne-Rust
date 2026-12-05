// The strip over the page, which is also the window's title bar: the page's name on the left, and the sidebar's button
// while the sidebar is hidden; the dev server, the terminal's button and a thread's menu on the right. A line under it
// sets it apart from the page, and its empty room moves the window.
import { IconButton } from '../../ui/button'
import { DragArea, TrafficLights } from '../../ui/frame'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { CollapseButton } from './CollapseButton'
import { ConversationMenu, type PickFolder } from './ConversationMenu'
import { DevServerControl, type DevCalls } from './DevServerControl'
import { namedAbove } from './page'
import type { Shell } from './useShell'

export function TitleStrip({ shell, lights, sidebarOpen, onSidebar, pickFolder, terminalOpen, onTerminal, devServer, openAddress }: {
  /** Whether the window's buttons go here: no sidebar holds its top right corner. */
  lights: boolean
  shell: Shell
  sidebarOpen: boolean
  onSidebar: () => void
  pickFolder: PickFolder
  terminalOpen: boolean
  onTerminal: () => void
  devServer: DevCalls
  openAddress: (address: string) => void
}) {
  const { colors } = useLook()
  const { page } = shell
  const name = namedAbove(page)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 40, flexShrink: 0, paddingLeft: 12, paddingRight: lights ? 4 : 8, borderBottomWidth: 1, borderColor: colors.hairline }}>
      {!sidebarOpen && <CollapseButton onPress={onSidebar} />}
      {page.name === 'trace' && <IconButton testId="trace-back" icon="back" label="Back to the chat" onPress={() => shell.go({ name: 'thread', id: page.id })} />}
      <DragArea>{name && <Text testId="strip-name" tone="muted" weight={600}>{name}</Text>}</DragArea>
      {shell.sidebar && <DevServerControl key={shell.sidebar.workspace} folder={shell.sidebar.workspace} server={devServer} openAddress={openAddress} onProblem={shell.report} />}
      <IconButton testId="toggle-terminal" icon="terminal" label="Show or hide the terminal" selected={terminalOpen} onPress={onTerminal} />
      {page.name === 'thread' && <ConversationMenu key={page.id} thread={page.id} session={shell.session} pickFolder={pickFolder} onTrace={() => shell.go({ name: 'trace', id: page.id })} onProblem={shell.report} />}
      {lights && <TrafficLights />}
    </div>
  )
}
