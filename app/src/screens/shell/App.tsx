// The window: the sidebar beside the page.
import { useState } from 'react'
import { settings } from '../../bridge'
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { ThemeProvider, radius, useLook } from '../../ui/theme'
import { Chat } from '../chat/Chat'
import { titleOf } from './page'
import type { Session } from './session'
import { Sidebar } from './Sidebar'
import { useShell, type Shell } from './useShell'

function Body({ shell }: { shell: Shell }) {
  const thread = shell.page.name === 'thread' ? shell.session.thread(shell.page.id) : null
  if (thread && shell.page.name === 'thread') return <Chat key={shell.page.id} store={thread} />
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, alignItems: 'center', justifyContent: 'center', gap: 6 }}>
      <Text testId="page-title" size="lg" weight={600}>{titleOf(shell.page)}</Text>
      <Text tone="subtle">This screen is not built yet.</Text>
    </div>
  )
}

function Window({ session }: { session: Session }) {
  const { colors, font } = useLook()
  const shell = useShell(session)
  const [onLeft] = useState(() => settings.layout().sidebarSide !== 'right')
  const side = <Sidebar shell={shell} onLeft={onLeft} />
  return (
    <div style={{ display: 'flex', flexDirection: 'row', width: '100%', height: '100%', backgroundColor: colors.canvas, fontFamily: font }}>
      {onLeft && side}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, height: '100%' }}>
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
      {!onLeft && side}
    </div>
  )
}

export function App({ session }: { session: Session }) {
  return (
    <ThemeProvider>
      <Window session={session} />
    </ThemeProvider>
  )
}
