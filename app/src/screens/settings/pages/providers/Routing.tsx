// Which model does which job.
import { useState } from 'react'
import { PressButton } from '../../../../ui/button'
import { Switch } from '../../../../ui/controls'
import { Read } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Picker } from '../../Picker'
import type { PageProps } from '../../backend'
import { Item, Section, TINT } from '../../List'

export function Routing({ api }: PageProps) {
  const of = useResource(() => api.providers.routing())
  const [slot, setSlot] = useState<{ id: string; label: string } | null>(null)
  return (
    <Read of={of}>
      {routing => (
        <Section title="Routing" note="Which model handles which job">
          <Item icon="network" color={TINT.indigo} title="Split jobs across models" detail="Each job can use its own model" end={
            <Switch testId="routing-enabled" label="Routing" on={routing.enabled} onChange={on => void of.run('Saving', () => api.providers.setRoutingSwitch('enabled', on))} />
          } />
          <Item icon="asterisk" color={TINT.teal} title="Pick automatically" detail="A quick, cheap model for easy jobs" end={
            <Switch testId="routing-auto" label="Automatic" on={routing.auto} onChange={on => void of.run('Saving', () => api.providers.setRoutingSwitch('auto', on))} />
          } />
          {routing.slots.map(row => (
            <Item key={row.id} icon="bot" color={row.value ? TINT.blue : TINT.grey} title={row.label} detail={row.value ?? 'Not set'} end={
              <>
                {row.value && <PressButton testId={`unset-${row.id}`} kind="quiet" onPress={() => void of.run('Saving', () => api.providers.setRoutingModel(row.id))}>Clear</PressButton>}
                <PressButton testId={`slot-${row.id}`} onPress={() => setSlot(row)}>Choose</PressButton>
              </>
            } />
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
        </Section>
      )}
    </Read>
  )
}
