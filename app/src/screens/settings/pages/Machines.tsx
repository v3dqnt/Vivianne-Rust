// Saved machines that can be worked on over SSH.
import { useState, type ReactNode } from 'react'
import { PressButton } from '../../../ui/button'
import { Switch, useConfirm } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { InstallPlan, MachineCheck } from '../../../bridge'
import type { PageProps } from '../backend'
import { Labeled } from '../Group'
import { Item, Lists, Pad, Section, TINT } from '../List'

export function MachinesPage({ api }: PageProps) {
  const of = useResource(() => api.savedMachines.list(), '', 2000)
  const confirm = useConfirm()
  const [target, setTarget] = useState('')
  const [label, setLabel] = useState('')
  const problem = target.trim() ? api.savedMachines.addressProblem(target.trim()) : null
  const [hosts] = useState(() => {
    try {
      return api.savedMachines.configHosts()
    } catch {
      return []
    }
  })
  /** What the last login said, and for which address. */
  const [checked, setChecked] = useState<{ target: string; result: MachineCheck } | null>(null)
  const [renaming, setRenaming] = useState<{ id: string; label: string } | null>(null)
  const save = async (address: string) => {
    if (await of.run('Adding', () => void api.savedMachines.add(address, label.trim()))) {
      setTarget('')
      setLabel('')
    }
  }
  /** Logs in first: the machine is saved when that works, or when the person says to anyway. */
  const add = async (trust = false) => {
    const address = trust && checked ? checked.target : target.trim()
    if (!address || (!trust && problem)) return
    let result: MachineCheck | null = null
    await of.run(trust ? 'Trusting the key and connecting' : 'Connecting', async () => {
      result = await api.savedMachines.check(address, trust)
    })
    if (!result) return
    setChecked({ target: address, result })
    const step = (result as MachineCheck).step
    if (step === 'ready' || step === 'noViv') await save(address)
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
                  {renaming?.id === machine.id ? (
                    <>
                      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: 160 }}>
                        <Field testId={`rename-machine-${machine.id}-name`} label="Name" value={renaming.label} onChange={label => setRenaming({ id: machine.id, label })} />
                      </div>
                      <PressButton testId={`rename-machine-${machine.id}-save`} kind="primary" onPress={() => void of.run('Renaming', () => api.savedMachines.rename(machine.id, renaming.label)).then(done => done && setRenaming(null))}>Save</PressButton>
                    </>
                  ) : (
                    <PressButton testId={`rename-machine-${machine.id}`} kind="quiet" onPress={() => setRenaming({ id: machine.id, label: machine.label })}>Rename</PressButton>
                  )}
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
          {hosts.length > 0 && (
            <div style={{ display: 'flex', flexDirection: 'column', gap: 6, flexShrink: 0 }}>
              <Text size="xs" tone="subtle">From your SSH config</Text>
              <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
                {hosts.map(host => (
                  <PressButton
                    key={host.name}
                    testId={`ssh-host-${host.name}`}
                    kind="quiet"
                    selected={target.trim() === host.name}
                    label={[host.name, host.user && `as ${host.user}`, host.hostname && `at ${host.hostname}`].filter(Boolean).join(' ')}
                    onPress={() => {
                      setTarget(host.name)
                      setChecked(null)
                    }}
                  >
                    {host.name}
                  </PressButton>
                ))}
              </div>
            </div>
          )}
          {checked && <Checked check={checked.result} target={checked.target} api={api} onTrust={() => void add(true)} onAnyway={() => void save(checked.target).then(() => setChecked(null))} />}
          <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end' }}>
            <PressButton testId="machine-add" kind="primary" onPress={() => void add()}>Add</PressButton>
          </div>
        </Pad>
      </Section>
      {confirm.box}
    </Lists>
  )
}

/** Installing viv on a machine: what would be copied is shown first, and nothing happens until a yes. */
function InstallOffer({ target, api }: { target: string; api: PageProps['api'] }) {
  const [plan, setPlan] = useState<InstallPlan | null>(null)
  const [said, setSaid] = useState<string | null>(null)
  const [busy, setBusy] = useState(false)
  const run = async (work: () => Promise<void>) => {
    setBusy(true)
    try {
      await work()
    } catch (error) {
      setSaid(error instanceof Error ? error.message : String(error))
    }
    setBusy(false)
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8, flexShrink: 0 }}>
      {!plan && !said && <PressButton testId="machine-install" kind="primary" onPress={() => void run(async () => setPlan(await api.savedMachines.installPlan(target)))}>{busy ? 'Looking…' : 'Install viv'}</PressButton>}
      {plan && !said && (
        <>
          <Text>{plan.already.length ? `viv is already there: ${plan.already.join(', ')}` : plan.question}</Text>
          {plan.sha256 && <Text size="xs" tone="subtle">{`From ${plan.source}. SHA-256 ${plan.sha256}`}</Text>}
          {plan.already.length === 0 && (
            <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
              <PressButton testId="machine-install-yes" kind="primary" onPress={() => void run(async () => setSaid((await api.savedMachines.install(target)).trim()))}>{busy ? 'Installing…' : 'Yes, install'}</PressButton>
              <PressButton testId="machine-install-no" kind="quiet" onPress={() => setPlan(null)}>Not now</PressButton>
            </div>
          )}
        </>
      )}
      {said && <Text tone="muted">{said}</Text>}
    </div>
  )
}

/** What logging in to a machine said, and what can be done about it. */
function Checked({ check, target, api, onTrust, onAnyway }: { check: MachineCheck; target: string; api: PageProps['api']; onTrust: () => void; onAnyway: () => void }) {
  const anyway = <PressButton testId="machine-add-anyway" kind="quiet" onPress={onAnyway}>Add anyway</PressButton>
  const box = (tone: 'muted' | 'danger', words: string, more?: ReactNode) => (
    <div testId="machine-check" style={{ display: 'flex', flexDirection: 'column', gap: 8, flexShrink: 0 }}>
      <Text tone={tone}>{words}</Text>
      {more}
    </div>
  )
  switch (check.step) {
    case 'ready':
      return box('muted', `Connected to ${target}: ${check.version}. Saved.`)
    case 'noViv':
      return box('muted', `Connected to ${target}, but Vivianne (viv) isn't installed there. Saved: install it to run work there.`, <InstallOffer target={target} api={api} />)
    case 'newHostKey':
      return box(
        'muted',
        `This computer has never connected to ${target}. Check that its key matches what the machine itself shows (ssh-keygen -lf on its host key) before trusting it.`,
        <>
          {check.fingerprints.length ? check.fingerprints.map(line => <Text key={line} size="xs" tone="subtle">{line}</Text>) : <Text size="xs" tone="subtle">Its fingerprint could not be read from here.</Text>}
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            <PressButton testId="machine-trust" kind="primary" onPress={onTrust}>Trust this key and connect</PressButton>
          </div>
        </>,
      )
    case 'changedHostKey':
      return box('danger', `The key ${target} offered has changed since this computer last connected. That happens after a reinstall, but it can also mean someone is in between. Check with whoever runs the machine, then fix it in a terminal (ssh-keygen -R).`)
    case 'signIn':
      return box(
        'danger',
        `${target} did not accept the sign-in. Vivianne signs in with keys only. Make a key (ssh-keygen) and copy it there (ssh-copy-id ${target}), or sign in once in a terminal, then try again.`,
        <div style={{ display: 'flex', flexDirection: 'row' }}>{anyway}</div>,
      )
    case 'unreachable':
      return box('danger', `Couldn't reach ${target}: ${check.said}`, <div style={{ display: 'flex', flexDirection: 'row' }}>{anyway}</div>)
  }
}
