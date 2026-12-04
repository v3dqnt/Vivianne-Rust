// The window: the sidebar beside the page.
import { useMemo, useState } from 'react'
import { settings } from '../../bridge'
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { Surface, ThemeProvider, radius, useLook } from '../../ui/theme'
import { SidePanel } from '../panels/SidePanel'
import { Body } from './Body'
import type { Session } from './session'
import { Sidebar } from './Sidebar'
import { TitleStrip } from './TitleStrip'
import { useShell } from './useShell'

function Window({ session }: { session: Session }) {
  const { colors } = useLook()
  const shell = useShell(session)
  // Read again on another page, so a change made in Settings is followed.
  const onLeft = useMemo(() => settings.layout().sidebarSide !== 'right', [shell.page.name])
  const [panel, setPanel] = useState(false)
  const [sidebarOpen, setSidebarOpen] = useState(true)
  const toggleSidebar = () => setSidebarOpen(open => !open)
  const thread = shell.page.name === 'thread' ? shell.page.id : null
  const folder = shell.sidebar?.workspace
  const activity = useMemo(() => (thread ? session.app.thread(thread) : null), [thread, session])
  const side = sidebarOpen && <Sidebar shell={shell} onLeft={onLeft} onCollapse={toggleSidebar} panel={panel} onPanel={() => setPanel(open => !open)} />
  return (
    <Surface>
      {onLeft && side}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, height: '100%' }}>
        <TitleStrip page={shell.page} sidebarOpen={sidebarOpen} onSidebar={toggleSidebar} />
        {shell.problem && (
          <div role="alert" aria-label={shell.problem} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, margin: 8, padding: 8, borderRadius: radius.control, backgroundColor: colors.surface1 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Text testId="problem" tone="danger">{shell.problem}</Text>
            </div>
            <IconButton icon="close" label="Dismiss" onPress={shell.dismiss} />
          </div>
        )}
        <Body shell={shell} />
      </div>
      {panel && folder && <SidePanel folder={folder} thread={thread} activity={activity} onClose={() => setPanel(false)} />}
      {!onLeft && side}
    </Surface>
  )
}

export function App({ session }: { session: Session }) {
  return (
    <ThemeProvider>
      <Window session={session} />
    </ThemeProvider>
  )
}
