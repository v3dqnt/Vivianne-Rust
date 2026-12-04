// Saved machines that can be worked on over SSH.
import { PressButton } from '../../../ui/button'
import { Switch, useConfirm } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Line, Read, Section } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import { useState } from 'react'
import type { PageProps } from '../backend'

export function MachinesPage({ api }: PageProps) {
  const of = useResource(() => api.savedMachines.list(), '', 2000)
  const confirm = useConfirm()
  const [target, setTarget] = useState('')
  const [label, setLabel] = useState('')
  const problem = target.trim() ? api.savedMachines.addressProblem(target.trim()) : null
  const add = async () => {
    if (!target.trim() || problem) return
    if (await of.run('Adding', () => void api.savedMachines.add(target.trim(), label.trim()))) {
      setTarget('')
      setLabel('')
    }
  }
  return (
    <>
      <Read of={of}>
        {machines => (
          <Section title="Saved machines">
            {machines.length === 0 && <Text tone="subtle">None saved.</Text>}
            {machines.map(machine => (
              <Line key={machine.id} label={machine.label || machine.target} hint={`${machine.target} · ${machine.status} ${machine.summary}`}>
                <Switch testId={`machine-${machine.id}`} label={machine.label} on={machine.enabled} onChange={on => void of.run('Saving', () => api.savedMachines.setEnabled(machine.id, on))} />
                <PressButton testId={`reconnect-${machine.id}`} onPress={() => void of.run('Reconnecting', () => api.savedMachines.reconnect(machine.id))}>Reconnect</PressButton>
                <PressButton testId={`remove-machine-${machine.id}`} kind="quiet" onPress={() => confirm.ask({ title: `Remove ${machine.label || machine.target}?`, detail: 'Nothing on that machine is changed.', yes: 'Remove', go: () => void of.run('Removing', () => api.savedMachines.remove(machine.id)) })}>Remove</PressButton>
              </Line>
            ))}
          </Section>
        )}
      </Read>
      <Section title="Add a machine">
        <Field testId="machine-target" label="Address" placeholder="user@host" value={target} onChange={setTarget} />
        <Field testId="machine-label" label="Name" placeholder="A name (optional)" value={label} onChange={setLabel} />
        {problem && <Text size="xs" tone="danger">{problem}</Text>}
        <div style={{ display: 'flex', flexDirection: 'row' }}>
          <PressButton testId="machine-add" onPress={() => void add()}>Add</PressButton>
        </div>
      </Section>
      {confirm.box}
    </>
  )
}
