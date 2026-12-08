// The strip over the page, which is also the window's title bar: the page's name on the left, and the sidebar's button
// while the sidebar is hidden; the dev server, the frame meter and the terminal's button on the right. It is one surface with the page
// under it, and its empty room moves the window.
import { IconButton } from '../../ui/button'
import { DragArea, TrafficLights } from '../../ui/frame'
import { Text } from '../../ui/text'
import { CollapseButton } from './CollapseButton'
import { DevServerControl, type DevCalls } from './DevServerControl'
import { FrameMeter } from './FrameMeter'
import { namedAbove } from './page'
import type { Shell } from './useShell'

export function TitleStrip({ shell, lights, sidebarOpen, onSidebar, terminalOpen, onTerminal, devServer, openAddress }: {
  /** Whether the window's buttons go here: no sidebar holds its top right corner. */
  lights: boolean
  shell: Shell
  sidebarOpen: boolean
  onSidebar: () => void
  terminalOpen: boolean
  onTerminal: () => void
  devServer: DevCalls
  openAddress: (address: string) => void
}) {
  const { page } = shell
  const name = namedAbove(page)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 40, flexShrink: 0, paddingLeft: 12, paddingRight: lights ? 4 : 8 }}>
      {!sidebarOpen && <CollapseButton onPress={onSidebar} />}
      {page.name === 'trace' && <IconButton testId="trace-back" icon="back" label="Back to the chat" onPress={() => shell.go({ name: 'thread', id: page.id })} />}
      <DragArea>{name && <Text testId="strip-name" tone="muted" weight={600}>{name}</Text>}</DragArea>
      {shell.sidebar && <DevServerControl key={shell.sidebar.workspace} folder={shell.sidebar.workspace} server={devServer} openAddress={openAddress} onProblem={shell.report} />}
      <FrameMeter />
      <IconButton testId="toggle-terminal" icon="terminal" label="Show or hide the terminal" selected={terminalOpen} onPress={onTerminal} />
      {lights && <TrafficLights />}
    </div>
  )
}
