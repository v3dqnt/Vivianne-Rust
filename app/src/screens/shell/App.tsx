// The window: the sidebar beside the page.
import { useEffect, useMemo, useState } from 'react'
import { useGpuix } from '@gpuix/react'
import { devServer as bridgeDevServer, openAddress as bridgeOpenAddress, settings, terminal } from '../../bridge'
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { Surface, ThemeProvider, radius, useLook } from '../../ui/theme'
import { keptShells } from '../panels/keptShells'
import type { ExploreCalls } from '../explore/Explore'
import { SidePanel } from '../panels/SidePanel'
import type { PickPicture } from './Banner'
import { Body } from './Body'
import type { PickFolder } from './ConversationMenu'
import type { DevCalls } from './DevServerControl'
import type { Session } from './session'
import { Sidebar, SIDEBAR_WIDTH } from './Sidebar'
import { TitleStrip } from './TitleStrip'
import { UnderTerminal } from './UnderTerminal'
import { useMembers } from './useMembers'
import { useShell } from './useShell'

interface Props {
  session: Session
  /** How a folder is asked for; the platform's own dialog unless a test says otherwise. */
  pickFolder?: PickFolder
  devServer?: DevCalls
  openAddress?: (address: string) => void
  pickPicture?: PickPicture
  /** Shared projects. Without it the sidebar's menu lists none, and nothing is asked of the service until their page
   * is opened. */
  shared?: ExploreCalls
}

function Window({ session, pickFolder, pickPicture, shared, devServer = bridgeDevServer, openAddress = bridgeOpenAddress }: Props) {
  const { colors } = useLook()
  const { renderer } = useGpuix()
  const pick: PickFolder = pickFolder ?? (async () => (await renderer?.promptForPaths?.({ files: false, directories: true, prompt: 'Export here' }))?.[0] ?? null)
  const shell = useShell(session)
  const members = useMembers(shared, shell.page.name)
  // Read again on another page, so a change made in Settings is followed.
  const onLeft = useMemo(() => settings.layout().sidebarSide !== 'right', [shell.page.name])
  const picture: PickPicture = pickPicture ?? (async () => (await renderer?.promptForPaths?.({ files: true, prompt: 'Use as banner' }))?.[0] ?? null)
  const [panel, setPanel] = useState(false)
  const [sidebarOpen, setSidebarOpen] = useState(true)
  const toggleSidebar = () => setSidebarOpen(open => !open)
  const [terminalOpen, setTerminalOpen] = useState(false)
  const toggleTerminal = () => setTerminalOpen(open => !open)
  const [shells] = useState(() => keptShells(terminal))
  useEffect(() => () => shells.closeAll(), [shells])
  const thread = shell.page.name === 'thread' ? shell.page.id : null
  const folder = shell.sidebar?.workspace
  const activity = useMemo(() => (thread ? session.app.thread(thread) : null), [thread, session])
  const side = sidebarOpen && <Sidebar shell={shell} onLeft={onLeft} onCollapse={toggleSidebar} members={members} pickPicture={picture} panel={panel} onPanel={() => setPanel(open => !open)} />
  return (
    <Surface>
      {onLeft && side}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, height: '100%' }}>
        <TitleStrip shell={shell} sidebarOpen={sidebarOpen} onSidebar={toggleSidebar} pickFolder={pick} terminalOpen={terminalOpen} onTerminal={toggleTerminal} devServer={devServer} openAddress={openAddress} />
        {shell.problem && (
          <div role="alert" aria-label={shell.problem} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, margin: 8, padding: 8, borderRadius: radius.control, backgroundColor: colors.surface1 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Text testId="problem" tone="danger">{shell.problem}</Text>
            </div>
            <IconButton icon="close" label="Dismiss" onPress={shell.dismiss} />
          </div>
        )}
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minHeight: 0 }}>
          <Body shell={shell} shared={shared} />
        </div>
        {terminalOpen && folder && <UnderTerminal folder={folder} open={shells.open} beside={sidebarOpen ? SIDEBAR_WIDTH : 0} onClose={toggleTerminal} />}
      </div>
      {panel && folder && <SidePanel folder={folder} thread={thread} activity={activity} onClose={() => setPanel(false)} />}
      {!onLeft && side}
    </Surface>
  )
}

export function App(props: Props) {
  return (
    <ThemeProvider>
      <Window {...props} />
    </ThemeProvider>
  )
}
