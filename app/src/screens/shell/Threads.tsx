// This project's threads: the open ones, then the ones on disk.
import { useState } from 'react'
import type { Sidebar, ThreadRow } from '../../bridge'
import { IconButton, PressButton, Row } from '../../ui/button'
import { Spinner } from '../../ui/spinner'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { Shell } from './useShell'
import { fill } from '../../ui/layout'

function Note({ children }: { children: string }) {
  return (
    <div style={{ paddingLeft: 8, paddingRight: 8, paddingTop: 4, paddingBottom: 4, flexShrink: 0 }}>
      <Text size="xs" tone="subtle">{children}</Text>
    </div>
  )
}

function Thread({ thread, shell }: { thread: ThreadRow; shell: Shell }) {
  const { colors } = useLook()
  const selected = shell.page.name === 'thread' && shell.page.id === thread.id
  const [over, setOver] = useState(false)
  return (
    <div onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
    <Row
      testId={`thread-${thread.id}`}
      label={thread.title}
      selected={selected}
      onPress={() => shell.openThread(thread.id, thread.open)}
      end={
        thread.running ? (
          <div style={{ display: 'flex', marginRight: 8 }}>
            <Spinner color={colors.accentText} />
          </div>
        ) : thread.open ? (
          // Seen on the row under the pointer and on the open one.
          <div style={{ display: 'flex', visibility: over || selected ? 'visible' : 'hidden' }}>
            <IconButton testId={`close-${thread.id}`} icon="close" label="Close this chat" onPress={() => shell.closeThread(thread.id)} />
          </div>
        ) : undefined
      }
    >
      <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
        <Text tone={selected ? 'ink' : 'muted'} oneLine>{thread.title}</Text>
      </div>
    </Row>
    </div>
  )
}

export function Threads({ sidebar, shell }: { sidebar: Sidebar; shell: Shell }) {
  const { colors } = useLook()
  const rows = [...sidebar.open, ...sidebar.saved]
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 1, ...fill, overflow: 'scroll', scrollbarColor: colors.hairlineStrong }}>
      <div style={{ paddingLeft: 8, paddingTop: 16, paddingBottom: 4, flexShrink: 0 }}>
        <Text size="xs" tone="subtle" weight={600}>Threads</Text>
      </div>
      {rows.map(thread => <Thread key={thread.id} thread={thread} shell={shell} />)}
      {sidebar.moreOpen && <Note>{sidebar.moreOpen}</Note>}
      {rows.length === 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'start', gap: 6, flexShrink: 0 }}>
          <Note>No threads in this project yet.</Note>
          <div style={{ display: 'flex', marginLeft: -2 }}>
            <PressButton testId="threads-new" kind="quiet" onPress={shell.newThread}>Start a thread</PressButton>
          </div>
        </div>
      )}
    </div>
  )
}
