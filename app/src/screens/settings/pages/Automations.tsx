// Automations that run on files or a timetable, and scheduled tasks.
import { PressButton } from '../../../ui/button'
import { Switch, useConfirm } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Tasks } from './Tasks'
import { Group } from '../Group'

export function AutomationsPage(props: PageProps) {
  const { api } = props
  const of = useResource(() => api.automations.list())
  const confirm = useConfirm()
  return (
    <>
      <Tasks {...props} />
      <Read of={of}>
        {rows => (
          <Group title="Automations" hint="Run on a schedule or when files change.">
            {rows.length === 0 && <Text tone="subtle">None yet.</Text>}
            {rows.map(row => (
              <Line key={row.id} label={row.name} hint={[row.cron, row.glob, row.folder, row.prompt].filter(Boolean).join(' · ')}>
                <Switch testId={`automation-${row.id}`} label={row.name} on={row.enabled} onChange={on => void of.run('Saving', () => api.automations.setEnabled(row.id, on))} />
                <PressButton testId={`delete-automation-${row.id}`} kind="quiet" onPress={() => confirm.ask({ title: `Delete ${row.name}?`, detail: 'It will not run again.', yes: 'Delete', go: () => void of.run('Deleting', () => api.automations.delete(row.id)) })}>Delete</PressButton>
              </Line>
            ))}
          </Group>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
