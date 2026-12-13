// The coding agents: checking, setting up, signing in and testing each, and what they logged.
import { memo, useState } from 'react'
import type { AgentAuth, AgentSession, CodingAgent } from '../../../../bridge'
import { BrandTile } from '../../../../ui/brand'
import { PressButton } from '../../../../ui/button'
import { Switch } from '../../../../ui/controls'
import { Read } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Text } from '../../../../ui/text'
import { SignInBox } from '../../../panels/SignInBox'
import type { PageProps } from '../../backend'
import { Item, Pad, Section } from '../../List'

function Agent({ api, agent, folder, changed }: { api: PageProps['api']; agent: CodingAgent; folder: string; changed: () => void }) {
  const [terminalFor, setTerminalFor] = useState<string | null>(null)
  // Looked at again only while something is being done: a read every 1.5s per agent, forever, stalled the page.
  const [live, setLive] = useState(false)
  const of = useResource(() => api.codingAgents.progress(agent.id), agent.id, live ? 1500 : undefined)
  const [auth, setAuth] = useState<AgentAuth | null>(null)
  const [steps, setSteps] = useState<string[]>([])
  const act = (label: string, work: () => Promise<unknown>) => {
    setLive(true)
    void of.run(label, work).then(changed).finally(() => setLive(false))
  }
  // Its earlier sessions in this folder, once asked for.
  const [past, setPast] = useState<AgentSession[] | null>(null)
  const [brought, setBrought] = useState<string[]>([])
  const extra = past || of.data || of.busy || of.problem || auth || steps.length > 0
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
      <Item mark={<BrandTile id={agent.id} name={agent.name} size={28} />} title={agent.name} detail={agent.status} end={
        <>
          {!agent.ready && agent.available && <PressButton testId={`setup-${agent.id}`} kind="primary" onPress={() => act('Setting up', () => api.codingAgents.setUp(agent.id))}>Set up</PressButton>}
          <PressButton testId={`check-${agent.id}`} kind="quiet" onPress={() => act('Checking', async () => setAuth(await api.codingAgents.check(agent.id, true)))}>Check</PressButton>
          {agent.ready && <PressButton testId={`sessions-${agent.id}`} kind="quiet" onPress={() => (past ? setPast(null) : act('Looking for sessions', async () => setPast(await api.codingAgents.sessions(agent.id, folder))))}>Sessions</PressButton>}
          <PressButton testId={`test-${agent.id}`} onPress={() => act('Testing', async () => {
            const report = await api.codingAgents.test(agent.id)
            setSteps(report.steps.map(step => `${step.ok ? 'OK' : 'Failed'}: ${step.name} (${step.seconds}s) ${step.detail}`))
          })}>Test</PressButton>
        </>
      } />
      {extra && (
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 4, paddingLeft: 52, paddingRight: 12, paddingBottom: 10 }}>
          {of.data && <Text size="xs" tone="subtle">{of.data}</Text>}
          {of.busy && <Text size="xs" tone="subtle">{`${of.busy}…`}</Text>}
          {of.problem && <Text tone="danger">{of.problem}</Text>}
          {auth?.state === 'signedIn' && <Text size="xs" tone="muted">Signed in.</Text>}
          {auth?.state === 'failed' && <Text tone="danger">{auth.why}</Text>}
          {auth?.state === 'needsSignIn' && (
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
              {auth.methods.map(method =>
                method.kind === 'terminal' ? (
                  <PressButton key={method.id} testId={`signin-${method.id}`} onPress={() => setTerminalFor(method.command ?? method.name)}>{`${method.name} in a terminal`}</PressButton>
                ) : (
                  <PressButton key={method.id} testId={`signin-${method.id}`} onPress={() => act('Signing in', async () => setAuth(await api.codingAgents.signIn(agent.id, method.id)))}>{method.name}</PressButton>
                ),
              )}
            </div>
          )}
          {past && <Text size="xs" tone="muted">{past.length === 0 ? 'No earlier sessions in this folder.' : 'Import one to go on with it here. It appears in your thread list.'}</Text>}
          {past?.map(session => (
            <div key={session.id} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
              <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
                <Text size="xs">{session.title || session.id}</Text>
                {session.updatedAt && <Text size="xs" tone="subtle">{session.updatedAt.slice(0, 16).replace('T', ' ')}</Text>}
              </div>
              {brought.includes(session.id)
                ? <Text size="xs" tone="subtle">Imported</Text>
                : <PressButton testId={`import-${session.id}`} label={`Import ${session.title || session.id}`} onPress={() => act('Importing', async () => { await api.codingAgents.importSession(agent.id, session, folder); setBrought(done => [...done, session.id]) })}>Import</PressButton>}
            </div>
          ))}
          {steps.map((step, at) => <Text key={at} size="xs" tone="muted">{step}</Text>)}
        </div>
      )}
      {terminalFor && (
        <SignInBox name={agent.name} command={terminalFor} folder={folder} onClose={() => setTerminalFor(null)} onDone={() => {
          setTerminalFor(null)
          act('Checking', async () => setAuth(await api.codingAgents.check(agent.id, true)))
        }} />
      )}
    </div>
  )
}

export const Agents = memo(function Agents({ api, folder }: PageProps) {
  const of = useResource(() => api.codingAgents.list())
  const [log, setLog] = useState<string[] | null>(null)
  const [all, setAll] = useState(false)
  const [auto, setAuto] = useState(() => api.codingAgents.autoImport())
  return (
    <Read of={of}>
      {agents => {
        // The ones set up lead; the rest (two dozen known agents, mostly not installed) wait behind one row, since
        // drawing every one with its buttons cost more than a frame.
        const ready = agents.filter(agent => agent.ready)
        const rest = agents.filter(agent => !agent.ready)
        const lead = ready.length > 0 ? ready : rest.slice(0, 3)
        const hidden = agents.length - lead.length
        const shown = all ? [...ready, ...rest] : lead
        return (
        <Section title="Coding agents" note={`${ready.length} of ${agents.length} ready`}>
          <Item title="Import sessions automatically" detail="When a project opens, its earlier sessions from your ready agents appear in the sidebar" end={
            <Switch testId="auto-import" label="Import sessions automatically" on={auto} onChange={on => { api.codingAgents.setAutoImport(on); setAuto(on) }} />
          } />
          {shown.map(agent => <Agent key={agent.id} api={api} agent={agent} folder={folder} changed={() => void of.reload()} />)}
          {hidden > 0 && (
            <Pad>
              <PressButton testId="agents-more" kind="quiet" onPress={() => setAll(on => !on)}>{all ? 'Show fewer' : `Show ${hidden} more`}</PressButton>
            </Pad>
          )}
          <Pad>
            <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end', gap: 6 }}>
              <PressButton testId="agent-log" kind="quiet" onPress={() => setLog(api.codingAgents.log())}>Show the log</PressButton>
              <PressButton testId="agent-stop" kind="quiet" onPress={() => void of.run('Stopping', () => `Stopped ${api.codingAgents.stop()} agents.`)}>Stop running agents</PressButton>
            </div>
            {log && <Text size="xs" tone="muted">{log.slice(-40).join('\n') || 'The log is empty.'}</Text>}
          </Pad>
        </Section>
        )
      }}
    </Read>
  )
})
