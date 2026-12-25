// The line at the top of the page, which is also the window's title bar: the page's name on the left, and the sidebar's button
// while the sidebar is hidden; the dev server, the frame meter and the terminal's button on the right. It is one surface with the page
// under it, and its empty room moves the window.
import { IconButton } from '../../ui/button'
import { DragArea, TrafficLights } from '../../ui/frame'
import { STRIP } from '../../ui/panes'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { Sidebar } from '../../bridge'
import { CollapseButton } from './CollapseButton'
import { DevServerControl, type DevCalls } from './DevServerControl'
import { FrameMeter } from './FrameMeter'
import { namedAbove } from './page'
import type { Shell } from './useShell'

export function TitleStrip({ shell, only, lights, sidebarOpen, onSidebar, terminalOpen, onTerminal, devServer, openAddress }: {
  /** Whether the window's buttons go here: no sidebar holds its top right corner. */
  lights: boolean
  /** Only the buttons at the right: the page under it fills the rest of the line. */
  only: boolean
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
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: STRIP, flexShrink: 0, paddingLeft: only ? 0 : 12, paddingRight: 8 }}>
      {!sidebarOpen && <CollapseButton onPress={onSidebar} />}
      {page.name === 'trace' && <IconButton testId="trace-back" icon="back" label="Back to the chat" onPress={() => shell.go({ name: 'thread', id: page.id })} />}
      {!only && <DragArea>
        {name ? <Text testId="strip-name" tone="muted" weight={600}>{name}</Text> : page.name === 'thread' && shell.sidebar && <Crumbs sidebar={shell.sidebar} thread={page.id} />}
      </DragArea>}
      {shell.sidebar && <DevServerControl key={shell.sidebar.workspace} folder={shell.sidebar.workspace} server={devServer} openAddress={openAddress} onProblem={shell.report} />}
      <FrameMeter />
      <IconButton testId="toggle-terminal" icon="terminal" label="Show or hide the terminal" selected={terminalOpen} onPress={onTerminal} />
      {lights && <TrafficLights />}
    </div>
  )
}

/** Where a thread sits: its project, then its title. `origin` (where it was started from: the app, a schedule, another
 * thread) goes first once threads carry it. */
export function Crumbs({ sidebar, thread, origin }: { sidebar: Sidebar; thread: string; origin?: string }) {
  const { colors } = useLook()
  const title = [...sidebar.open, ...sidebar.saved].find(row => row.id === thread)?.title || 'New thread'
  const parts = [origin, sidebar.name, title].filter((part): part is string => !!part)
  return (
    <div testId="strip-crumbs" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, minWidth: 0 }}>
      {parts.map((part, at) => (
        <div key={at} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, minWidth: 0, flexShrink: at === parts.length - 1 ? 1 : 0 }}>
          {at > 0 && <text style={{ color: colors.inkSubtle, fontSize: 12 }}>/</text>}
          <Text tone={at === parts.length - 1 ? 'muted' : 'subtle'} weight={at === parts.length - 1 ? 600 : 400} oneLine>{part}</Text>
        </div>
      ))}
    </div>
  )
}
