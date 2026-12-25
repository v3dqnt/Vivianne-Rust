// The window: the sidebar beside the page. Settings opens as a box over both.
import { useEffect, useMemo, useRef, useState } from 'react'
import { useGpuix } from '@gpuix/react'
import { devServer as bridgeDevServer, openAddress as bridgeOpenAddress, repository, settings, terminal, type Machine } from '../../bridge'
import { changesFor } from '../changes/Changes'
import { historyFor } from '../git/history/History'
import { preload } from './preload'
import { IconButton } from '../../ui/button'
import { DragArea, framed } from '../../ui/frame'
import { STRIP } from '../../ui/panes'
import { MessageBoxContext, type MessageBox } from '../../ui/messageBox'
import { Text } from '../../ui/text'
import { Surface, ThemeProvider, radius, useLook } from '../../ui/theme'
import { keptShells } from '../panels/keptShells'
import type { ExploreCalls } from '../explore/Explore'
import type { PickPicture } from './Head'
import { Body } from './Body'
import { beside, gitTab, type Page } from './page'
import type { PickFolder } from './threadMoves'
import type { DevCalls } from './DevServerControl'
import type { Session } from './session'
import { SettingsDialog } from '../settings/Settings'
import { Sidebar, SIDEBAR_WIDTH } from './Sidebar'
import { Rail } from './Rail'
import { INSET, RAIL_WIDTH } from './width'
import { TitleStrip } from './TitleStrip'
import { UnderTerminal } from './UnderTerminal'
import { useMembers } from './useMembers'
import { useShell } from './useShell'
import { useShortcuts } from './useShortcuts'
import { fill } from '../../ui/layout'
import { Fold, PageFade } from '../../ui/motion'
import { Onboarding } from '../onboarding/Onboarding'
import type { OnboardingCalls } from '../onboarding/calls'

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
  /** The other machines and their threads, for the sidebar. */
  remote?: () => Machine[]
  /** The first-run walk-through, shown in place of the window until it is over. Without it, never. */
  onboarding?: { calls: OnboardingCalls; folder: string }
}

function Window({ session, at, pickFolder, pickPicture, shared, remote, devServer = bridgeDevServer, openAddress = bridgeOpenAddress }: Props) {
  const { colors } = useLook()
  const { renderer } = useGpuix()
  const pick: PickFolder = pickFolder ?? (async () => (await renderer?.promptForPaths?.({ files: false, directories: true, prompt: 'Export here' }))?.[0] ?? null)
  const picture: PickPicture = pickPicture ?? (async () => (await renderer?.promptForPaths?.({ files: true, prompt: 'Use as banner' }))?.[0] ?? null)
  const shell = useShell(session, at)
  const members = useMembers(shared, shell.page.name)
  const [inSettings, setInSettings] = useState(false)
  // A thread that asks to be looked at is not left behind Settings.
  useEffect(() => session.onFront(() => setInSettings(false)), [session])
  // Read again when Settings closes, so a change made there is followed.
  const onLeft = useMemo(() => settings.layout().sidebarSide !== 'right', [inSettings])
  const message = useRef<MessageBox>({ focus: null, wanted: false })
  const [sidebarOpen, setSidebarOpen] = useState(true)
  const toggleSidebar = () => setSidebarOpen(open => !open)
  const [terminalOpen, setTerminalOpen] = useState(false)
  const toggleTerminal = () => setTerminalOpen(open => !open)
  const [shells] = useState(() => keptShells(terminal))
  useEffect(() => () => shells.closeAll(), [shells])
  const thread = shell.page.name === 'thread' ? shell.page.id : null
  const folder = shell.sidebar?.workspace
  // A moment after a project opens, its commits, pull requests, issues and changes are read, so their pages open at once.
  useEffect(() => {
    if (!folder) return
    const soon = setTimeout(() => void preload(folder, { repository, changes: changesFor, history: historyFor }), 1500)
    return () => clearTimeout(soon)
  }, [folder])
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
  // A list and what is picked from it start level with the sidebar; any other page leaves the strip its line.
  const high = !!folder && beside(shell.page)
  const side = (
    <Fold
      open={sidebarOpen}
      width={SIDEBAR_WIDTH}
      narrow={shell.sidebar ? RAIL_WIDTH : 0}
      wide={<Sidebar remote={remote} shell={shell} onLeft={onLeft} onCollapse={toggleSidebar} onSettings={() => setInSettings(true)} members={members} pickPicture={picture} pickFolder={pick} />}
      rail={<Rail shell={shell} onLeft={onLeft} onExpand={toggleSidebar} onSettings={() => setInSettings(true)} pickFolder={pick} />}
    />
  )
  return (
    <MessageBoxContext.Provider value={message}>
    <Surface>
      {onLeft && side}
      <div style={{ display: 'flex', flexDirection: 'column', position: 'relative', flexGrow: 1, minWidth: 0, height: '100%' }}>
        <>
        <div style={{ display: 'flex', flexDirection: 'row', height: high ? INSET : INSET + STRIP, flexShrink: 0 }}>{framed && <DragArea />}</div>
        {shell.problem && (
          <div role="alert" aria-label={shell.problem} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, margin: 8, padding: 8, borderRadius: radius.control, backgroundColor: colors.surface1 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Text testId="problem" tone="danger">{shell.problem}</Text>
            </div>
            <IconButton icon="close" label="Dismiss" onPress={shell.dismiss} />
          </div>
        )}
        <PageFade page={pageKey(shell.page)} style={fill}>
          <Body shell={shell} shared={shared} onSettings={() => setInSettings(true)} />
        </PageFade>
        {/* Drawn after the page, over its top line, and never made again: the buttons stay put from page to page. */}
        <div testId="strip" style={{ position: 'absolute', top: INSET, right: onLeft ? INSET : 0, ...(high ? {} : { left: 0 }), display: 'flex', flexDirection: 'column' }}>
          <TitleStrip shell={shell} only={high} lights={framed && !(!onLeft && sidebarOpen && !!shell.sidebar)} sidebarOpen={sidebarOpen || !!shell.sidebar} onSidebar={toggleSidebar} terminalOpen={terminalOpen} onTerminal={toggleTerminal} devServer={devServer} openAddress={openAddress} />
        </div>
        </>
        {terminalOpen && folder && <UnderTerminal folder={folder} open={shells.open} beside={sidebarOpen ? SIDEBAR_WIDTH : RAIL_WIDTH} onClose={closeTerminal} />}
      </div>
      {!onLeft && side}
      {settingsOpen && <SettingsDialog folder={folder} onClose={closeSettings} />}
    </Surface>
    </MessageBoxContext.Provider>
  )
}

/** What counts as another page for the fade: the page, and the thread or trace it shows. */
function pageKey(page: Page): string {
  // Git's tabs are one page: only what is under them changes.
  if (gitTab(page)) return 'git'
  return 'id' in page ? `${page.name} ${page.id}` : page.name
}

export function App(props: Props) {
  const { onboarding } = props
  const [walking, setWalking] = useState(() => !!onboarding && !onboarding.calls.done())
  return (
    <ThemeProvider>
      {walking && onboarding ? (
        <Surface>
          <Onboarding calls={onboarding.calls} folder={onboarding.folder} shared={props.shared} browse={props.openAddress ?? bridgeOpenAddress} onDone={() => setWalking(false)} />
        </Surface>
      ) : (
        <Window {...props} />
      )}
    </ThemeProvider>
  )
}
