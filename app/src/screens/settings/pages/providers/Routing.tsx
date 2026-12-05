// Which model does which job.
import { useState } from 'react'
import { PressButton } from '../../../../ui/button'
import { Switch } from '../../../../ui/controls'
import { Line, Read } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Picker } from '../../Picker'
import type { PageProps } from '../../backend'
import { Group } from '../../Group'

export function Routing({ api }: PageProps) {
  const of = useResource(() => api.providers.routing())
  const [slot, setSlot] = useState<{ id: string; label: string } | null>(null)
  return (
    <Read of={of}>
      {routing => (
        <Group title="Routing">
          <Line label="Send different jobs to different models">
            <Switch testId="routing-enabled" label="Routing" on={routing.enabled} onChange={on => void of.run('Saving', () => api.providers.setRoutingSwitch('enabled', on))} />
          </Line>
          <Line label="Pick automatically">
            <Switch testId="routing-auto" label="Automatic" on={routing.auto} onChange={on => void of.run('Saving', () => api.providers.setRoutingSwitch('auto', on))} />
          </Line>
          {routing.slots.map(row => (
            <Line key={row.id} label={row.label} hint={row.value ?? 'Not set'}>
              <PressButton testId={`slot-${row.id}`} onPress={() => setSlot(row)}>Choose</PressButton>
              {row.value && <PressButton testId={`unset-${row.id}`} kind="quiet" onPress={() => void of.run('Saving', () => api.providers.setRoutingModel(row.id))}>Clear</PressButton>}
            </Line>
          ))}
          {slot && (
            <Picker
              title={`Model for ${slot.label}`}
              load={async () => api.providers.routingModels()}
              onClose={() => setSlot(null)}
              onPick={value => {
                setSlot(null)
                void of.run('Saving', () => api.providers.setRoutingModel(slot.id, value))
              }}
            />
          )}
        </Group>
      )}
    </Read>
  )
}
