// The other machines: what each is doing, a prompt to run there, an approval waiting, and its terminals. They are
// added in Settings.
import { useEffect } from 'react'
import type { Machine, machines } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Keep } from '../../ui/controls'
import { Read, Section } from '../../ui/page'
import { useResource, type Resource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

export type MachineCalls = typeof machines

function One({ machine, calls, of }: { machine: Machine; calls: MachineCalls; of: Resource<unknown> }) {
  const { colors } = useLook()
  const live = !machine.cached
  const done = (label: string, work: () => unknown) => of.run(label, () => void work())
  return (
    <Section title={[machine.label, machine.badge].filter(Boolean).join(' ')} hint={machine.status}>
      {machine.threads.map(thread => (
        <Text key={thread.id} tone={live ? 'ink' : 'subtle'}>{`${thread.title} · ${thread.state}`}</Text>
      ))}
      {machine.runs.map(run => (
        <div key={run.threadId} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <Text tone="muted">{run.text.slice(-2000)}</Text>
          {run.waiting && live && (
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
              <Text weight={600}>{run.waiting.title}</Text>
              <PressButton testId={`allow-${run.waiting.id}`} kind="primary" onPress={() => void done('Allowing', () => calls.answer(machine.id, run.threadId, run.waiting!.id, true))}>Allow</PressButton>
              <PressButton testId={`deny-${run.waiting.id}`} onPress={() => void done('Denying', () => calls.answer(machine.id, run.threadId, run.waiting!.id, false))}>Deny</PressButton>
            </div>
          )}
        </div>
      ))}
      {machine.panes.map(pane => (
        <div key={pane.id} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <Text size="xs" tone="subtle">{`${pane.agent} · ${pane.state}`}</Text>
            {live && <PressButton testId={`close-pane-${pane.id}`} kind="quiet" onPress={() => void done('Closing', () => calls.closePane(machine.id, pane.id))}>Close</PressButton>}
          </div>
          <div style={{ display: 'flex', padding: 8, borderRadius: radius.control, backgroundColor: colors.recess }}>
            <text style={{ color: colors.ink, fontFamily: 'Consolas', fontSize: 12 }}>{pane.screen.slice(-3000) || ' '}</text>
          </div>
          {live && <Keep testId={`type-${pane.id}`} label="Send a line" action="Send" onKeep={line => done('Sending', () => calls.type(machine.id, pane.id, line))} />}
        </div>
      ))}
      {live && (
        <>
          <Keep testId={`run-${machine.id}`} label="Run a prompt there" placeholder="folder :: what to do" action="Run" width={360} onKeep={text => {
            const [workspace, prompt] = text.split('::').map(part => part.trim())
            return of.run('Starting', () => {
              if (!workspace || !prompt) throw new Error('Write the folder, then ::, then what to do.')
              calls.run(machine.id, workspace, prompt)
            })
          }} />
          <Keep testId={`pane-${machine.id}`} label="New terminal in a folder" placeholder="folder" action="New terminal" width={360} onKeep={workspace => done('Opening', () => calls.openPane(machine.id, workspace.trim(), ''))} />
        </>
      )}
    </Section>
  )
}

export function Machines({ calls }: { calls: MachineCalls }) {
  const of = useResource(() => calls.list(), '', 1000)
  // Only while they are on screen do the machines stream run output and terminal screens.
  useEffect(() => {
    calls.onScreen(true)
    return () => calls.onScreen(false)
  }, [calls])
  return (
    <Read of={of}>
      {list => (list.length === 0 ? <Text tone="subtle">No machines yet. Add one in Settings, under Machines.</Text> : <>{list.map(machine => <One key={machine.id} machine={machine} calls={calls} of={of} />)}</>)}
    </Read>
  )
}
