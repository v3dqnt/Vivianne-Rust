// The window: the sidebar beside the page.
import { useState } from 'react'
import { repository, settings } from '../../bridge'
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { Surface, ThemeProvider, radius, useLook } from '../../ui/theme'
import { Changes } from '../changes/Changes'
import { Chat } from '../chat/Chat'
import { Reviews } from '../reviews/Reviews'
import { titleOf } from './page'
import type { Session } from './session'
import { Sidebar } from './Sidebar'
import { useShell, type Shell } from './useShell'

function FolderReviews({ folder, at, shell }: { folder: string; at?: number; shell: Shell }) {
  const [repo] = useState(() => repository(folder))
  return <Reviews repository={repo} at={at} deliver={(thread, text) => shell.session.app.handOver(thread, text)} />
}

function Body({ shell }: { shell: Shell }) {
  const thread = shell.page.name === 'thread' ? shell.session.thread(shell.page.id) : null
  if (thread && shell.page.name === 'thread') return <Chat key={shell.page.id} store={thread} onNewThread={shell.newThread} />
  const folder = shell.sidebar?.workspace
  if (shell.page.name === 'changes' && folder) return <Changes key={folder} root={folder} onOpenPull={pull => shell.go({ name: 'reviews', pull })} />
  if (shell.page.name === 'reviews' && folder) return <FolderReviews key={folder} folder={folder} at={shell.page.pull} shell={shell} />
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, alignItems: 'center', justifyContent: 'center', gap: 6 }}>
      <Text testId="page-title" size="lg" weight={600}>{titleOf(shell.page)}</Text>
      <Text tone="subtle">This screen is not built yet.</Text>
    </div>
  )
}

function Window({ session }: { session: Session }) {
  const { colors } = useLook()
  const shell = useShell(session)
  const [onLeft] = useState(() => settings.layout().sidebarSide !== 'right')
  const side = <Sidebar shell={shell} onLeft={onLeft} />
  return (
    <Surface>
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
