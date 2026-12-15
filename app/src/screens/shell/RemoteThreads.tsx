// The other machines' threads, under the project's own: a heading for each machine, saying so when only what was last
// heard from it is known, then its threads. A row opens the Machines tab, where a thread is read, sent to and approved.
import { Row } from '../../ui/button'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { machines, type Machine } from '../../bridge'
import type { Shell } from './useShell'

const read = () => machines.list()

/** About six rows: past that the machines scroll, so they never push this project's own threads off the sidebar. */
const TALLEST = 180

export function RemoteThreads({ read: given = read, shell }: { read?: () => Machine[]; shell: Shell }) {
  const { colors } = useLook()
  const of = useResource(given, '', 4000)
  const busy = (of.data ?? []).filter(machine => machine.threads.length > 0)
  if (busy.length === 0) return null
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 1, flexShrink: 0, maxHeight: TALLEST, overflow: 'scroll', scrollbarColor: colors.hairlineStrong }}>
      {busy.map(machine => (
        <div key={machine.id} style={{ display: 'flex', flexDirection: 'column', gap: 1, flexShrink: 0 }}>
          {/* Said in the heading, where a long title cannot cut it off. */}
          <div style={{ display: 'flex', paddingLeft: 8, paddingRight: 8, paddingTop: 12, paddingBottom: 4, flexShrink: 0 }}>
            <Text size="xs" tone="subtle" weight={500} oneLine>{`${machine.label}${machine.cached ? ' · last seen' : ''}`}</Text>
          </div>
          {machine.threads.map(thread => (
            <Row key={thread.id} testId={`remote-thread-${machine.id}-${thread.id}`} label={`${machine.label}: ${thread.title}`} onPress={() => shell.go({ name: 'home', tab: 'machines' })}>
              <Text tone={machine.cached ? 'subtle' : 'muted'} oneLine>{thread.title}</Text>
            </Row>
          ))}
        </div>
      ))}
    </div>
  )
}
