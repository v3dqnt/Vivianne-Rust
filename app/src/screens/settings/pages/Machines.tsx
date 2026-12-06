// Saved machines that can be worked on over SSH.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Switch, useConfirm } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Labeled } from '../Group'
import { Item, Lists, Pad, Section, TINT } from '../List'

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
    <Lists>
      <Read of={of}>
        {machines => (
          <Section title="Saved machines" note={machines.length ? `${machines.length} saved` : 'Computers reached over SSH'}>
            {machines.length === 0 && <Item icon="terminal" color={TINT.grey} title="None saved" detail="Add one below" />}
            {machines.map(machine => (
              <Item key={machine.id} icon="terminal" color={machine.enabled ? TINT.teal : TINT.grey} title={machine.label || machine.target} detail={`${machine.target} · ${machine.status} ${machine.summary}`} end={
                <>
                  <PressButton testId={`remove-machine-${machine.id}`} kind="quiet" onPress={() => confirm.ask({ title: `Remove ${machine.label || machine.target}?`, detail: 'Nothing on that machine is changed.', yes: 'Remove', go: () => void of.run('Removing', () => api.savedMachines.remove(machine.id)) })}>Remove</PressButton>
                  <PressButton testId={`reconnect-${machine.id}`} onPress={() => void of.run('Reconnecting', () => api.savedMachines.reconnect(machine.id))}>Reconnect</PressButton>
                  <Switch testId={`machine-${machine.id}`} label={machine.label} on={machine.enabled} onChange={on => void of.run('Saving', () => api.savedMachines.setEnabled(machine.id, on))} />
                </>
              } />
            ))}
          </Section>
        )}
      </Read>
      <Section title="Add a machine">
        <Pad>
          <div style={{ display: 'flex', flexDirection: 'row', gap: 12, flexShrink: 0 }}>
            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
              <Labeled label="Address" hint="Reached over SSH.">
                <Field testId="machine-target" label="Address" placeholder="user@host" value={target} onChange={setTarget} />
              </Labeled>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
              <Labeled label="Name" hint="Shown instead of the address.">
                <Field testId="machine-label" label="Name" placeholder="Build box" value={label} onChange={setLabel} />
              </Labeled>
            </div>
          </div>
          {problem && <Text size="xs" tone="danger">{problem}</Text>}
          <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end' }}>
            <PressButton testId="machine-add" kind="primary" onPress={() => void add()}>Add</PressButton>
          </div>
        </Pad>
      </Section>
      {confirm.box}
    </Lists>
  )
}
