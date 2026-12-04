// This project's threads: the open ones, then the ones on disk.
import type { Sidebar, ThreadRow } from '../../bridge'
import { IconButton, Row } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { Shell } from './useShell'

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
  return (
    <Row
      testId={`thread-${thread.id}`}
      label={thread.title}
      selected={selected}
      onPress={() => shell.openThread(thread.id, thread.open)}
      end={
        thread.running ? (
          <div role="status" aria-label="Working" style={{ width: 7, height: 7, borderRadius: 4, flexShrink: 0, marginRight: 9, backgroundColor: colors.accentText }} />
        ) : thread.open ? (
          <IconButton testId={`close-${thread.id}`} icon="close" label={`Close ${thread.title}`} onPress={() => shell.closeThread(thread.id)} />
        ) : undefined
      }
    >
      <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
        <Text tone={selected ? 'ink' : 'muted'} oneLine>{thread.title}</Text>
      </div>
    </Row>
  )
}

export function Threads({ sidebar, shell }: { sidebar: Sidebar; shell: Shell }) {
  const { colors } = useLook()
  const rows = [...sidebar.open, ...sidebar.saved]
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 1, flexGrow: 1, minHeight: 0, overflow: 'scroll', scrollbarColor: colors.hairlineStrong }}>
      <div style={{ paddingLeft: 8, paddingTop: 14, paddingBottom: 4, flexShrink: 0 }}>
        <Text size="label" tone="subtle" weight={600}>THREADS</Text>
      </div>
      {rows.map(thread => <Thread key={thread.id} thread={thread} shell={shell} />)}
      {sidebar.moreOpen && <Note>{sidebar.moreOpen}</Note>}
      {rows.length === 0 && <Note>No threads in this project yet.</Note>}
    </div>
  )
}
