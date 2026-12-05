// The window: the sidebar beside the page. Settings is a page too: while it is open the sidebar lists its pages.
import { useEffect, useMemo, useRef, useState } from 'react'
import { useGpuix } from '@gpuix/react'
import { devServer as bridgeDevServer, openAddress as bridgeOpenAddress, settings, terminal } from '../../bridge'
import { IconButton } from '../../ui/button'
import { DragArea, framed, TrafficLights } from '../../ui/frame'
import { overlayOpen } from '../../ui/overlays'
import { MessageBoxContext, type MessageBox } from '../../ui/messageBox'
import { Text } from '../../ui/text'
import { Surface, ThemeProvider, radius, useLook } from '../../ui/theme'
import { keptShells } from '../panels/keptShells'
import type { ExploreCalls } from '../explore/Explore'
import type { PickPicture } from './Banner'
import { Body } from './Body'
import type { Page } from './page'
import type { PickFolder } from './ConversationMenu'
import type { DevCalls } from './DevServerControl'
import type { Session } from './session'
import { SettingsView, useSettingsPages } from '../settings/Settings'
import { CollapseButton } from './CollapseButton'
import { Sidebar, SIDEBAR_WIDTH } from './Sidebar'
import { TitleStrip } from './TitleStrip'
import { UnderTerminal } from './UnderTerminal'
import { useMembers } from './useMembers'
import { useShell } from './useShell'
import { useShortcuts } from './useShortcuts'
import { fill } from '../../ui/layout'

interface Props {
  session: Session
  /** The page to start on. */
  at?: Page
  /** How a folder is asked for; the platform's own dialog unless a test says otherwise. */
  pickFolder?: PickFolder
  devServer?: DevCalls
  openAddress?: (address: string) => void
  pickPicture?: PickPicture
  /** Shared projects. Without it the sidebar's menu lists none, and nothing is asked of the service until their page
   * is opened. */
  shared?: ExploreCalls
}

function Window({ session, at, pickFolder, pickPicture, shared, devServer = bridgeDevServer, openAddress = bridgeOpenAddress }: Props) {
  const { colors } = useLook()
  const { renderer } = useGpuix()
  const pick: PickFolder = pickFolder ?? (async () => (await renderer?.promptForPaths?.({ files: false, directories: true, prompt: 'Export here' }))?.[0] ?? null)
  const shell = useShell(session, at)
  const members = useMembers(shared, shell.page.name)
  const [inSettings, setInSettings] = useState(false)
  const settingsPages = useSettingsPages()
  // A thread that asks to be looked at is not left behind Settings.
  useEffect(() => session.onFront(() => setInSettings(false)), [session])
  // Escape leaves Settings, unless a box opened over it takes the key first.
  useEffect(() => {
    if (!inSettings) return
    return session.keys.listen(event => {
      if (event.key?.toLowerCase() !== 'escape' || overlayOpen() || event.modifiers?.ctrl || event.modifiers?.alt || event.modifiers?.shift || event.modifiers?.cmd) return
      setInSettings(false)
    })
  }, [session, inSettings])
  // Read again when Settings closes, so a change made there is followed.
  const onLeft = useMemo(() => settings.layout().sidebarSide !== 'right', [inSettings])
  const message = useRef<MessageBox>({ focus: null, wanted: false })
  const picture: PickPicture = pickPicture ?? (async () => (await renderer?.promptForPaths?.({ files: true, prompt: 'Use as banner' }))?.[0] ?? null)
  const [sidebarOpen, setSidebarOpen] = useState(true)
  const toggleSidebar = () => setSidebarOpen(open => !open)
  const [terminalOpen, setTerminalOpen] = useState(false)
  const toggleTerminal = () => setTerminalOpen(open => !open)
  const [shells] = useState(() => keptShells(terminal))
  useEffect(() => () => shells.closeAll(), [shells])
  const thread = shell.page.name === 'thread' ? shell.page.id : null
  const folder = shell.sidebar?.workspace
  const focusMessage = () => {
    if (shell.page.name === 'thread' && message.current.focus) return message.current.focus()
    message.current.wanted = true
    shell.newThread()
  }
  const closeTerminal = () => {
    setTerminalOpen(false)
    message.current.focus?.()
  }
  useShortcuts(
    session,
    {
      'sidebar.toggle': toggleSidebar,
      'terminal.toggle': () => (terminalOpen ? closeTerminal() : setTerminalOpen(true)),
      // The same keys close it again.
      'settings.open': () => setInSettings(open => !open),
      'chat.new': shell.newThread,
      'chat.focus': focusMessage,
      'chat.stop': () => void (thread && session.thread(thread)?.stop()),
      ...Object.fromEntries((shell.sidebar?.folders ?? []).slice(0, 9).map((project, at) => [`project.${at + 1}`, () => shell.showFolder(project.path)])),
    },
    inSettings,
  )
  const settingsOpen = inSettings && !!folder
  const closeSettings = () => setInSettings(false)
  const side = sidebarOpen && <Sidebar shell={shell} onLeft={onLeft} onCollapse={toggleSidebar} onSettings={() => setInSettings(true)} members={members} pickPicture={picture} settings={settingsOpen ? { pages: settingsPages, onClose: closeSettings } : undefined} />
  return (
    <MessageBoxContext.Provider value={message}>
    <Surface>
      {onLeft && side}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, height: '100%' }}>
        {settingsOpen ? (
          <SettingsView
            folder={folder}
            pages={settingsPages}
            start={!sidebarOpen && <CollapseButton onPress={toggleSidebar} />}
            end={framed && !(!onLeft && sidebarOpen) && <TrafficLights />}
            drag={framed ? title => <DragArea>{title}</DragArea> : undefined}
          />
        ) : (
        <>
        <TitleStrip shell={shell} lights={framed && !(!onLeft && sidebarOpen && !!shell.sidebar)} sidebarOpen={sidebarOpen} onSidebar={toggleSidebar} pickFolder={pick} terminalOpen={terminalOpen} onTerminal={toggleTerminal} devServer={devServer} openAddress={openAddress} />
        {shell.problem && (
          <div role="alert" aria-label={shell.problem} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, margin: 8, padding: 8, borderRadius: radius.control, backgroundColor: colors.surface1 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Text testId="problem" tone="danger">{shell.problem}</Text>
            </div>
            <IconButton icon="close" label="Dismiss" onPress={shell.dismiss} />
          </div>
        )}
        <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
          <Body shell={shell} shared={shared} onSettings={() => setInSettings(true)} />
        </div>
        </>
        )}
        {terminalOpen && folder && <UnderTerminal folder={folder} open={shells.open} beside={sidebarOpen ? SIDEBAR_WIDTH : 0} onClose={closeTerminal} />}
      </div>
      {!onLeft && side}
    </Surface>
    </MessageBoxContext.Provider>
  )
}

export function App(props: Props) {
  return (
    <ThemeProvider>
      <Window {...props} />
    </ThemeProvider>
  )
}
