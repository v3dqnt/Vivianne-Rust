// The coding agents: checking, setting up, signing in and testing each, and what they logged.
import { useState } from 'react'
import type { AgentAuth, CodingAgent } from '../../../../bridge'
import { PressButton } from '../../../../ui/button'
import { Line, Read, Section } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Text } from '../../../../ui/text'
import { SignInBox } from '../../../panels/SignInBox'
import type { PageProps } from '../../backend'

function Agent({ api, agent, folder, changed }: { api: PageProps['api']; agent: CodingAgent; folder: string; changed: () => void }) {
  const [terminalFor, setTerminalFor] = useState<string | null>(null)
  const of = useResource(() => api.codingAgents.progress(agent.id), agent.id, 1500)
  const [auth, setAuth] = useState<AgentAuth | null>(null)
  const [steps, setSteps] = useState<string[]>([])
  const act = (label: string, work: () => Promise<unknown>) => void of.run(label, work).then(changed)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
      <Line label={agent.name} hint={agent.status}>
        {!agent.ready && agent.available && <PressButton testId={`setup-${agent.id}`} onPress={() => act('Setting up', () => api.codingAgents.setUp(agent.id))}>Set up</PressButton>}
        <PressButton testId={`check-${agent.id}`} onPress={() => act('Checking', async () => setAuth(await api.codingAgents.check(agent.id, true)))}>Check</PressButton>
        <PressButton testId={`test-${agent.id}`} onPress={() => act('Testing', async () => {
          const report = await api.codingAgents.test(agent.id)
          setSteps(report.steps.map(step => `${step.ok ? 'OK' : 'Failed'}: ${step.name} (${step.seconds}s) ${step.detail}`))
        })}>Test</PressButton>
      </Line>
      {of.data && <Text size="xs" tone="subtle">{of.data}</Text>}
      {of.busy && <Text size="xs" tone="subtle">{`${of.busy}…`}</Text>}
      {of.problem && <Text tone="danger">{of.problem}</Text>}
      {auth?.state === 'signedIn' && <Text size="xs" tone="muted">Signed in.</Text>}
      {auth?.state === 'failed' && <Text tone="danger">{auth.why}</Text>}
      {auth?.state === 'needsSignIn' &&
        auth.methods.map(method =>
          method.kind === 'terminal' ? (
            <div key={method.id} style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId={`signin-${method.id}`} onPress={() => setTerminalFor(method.command ?? method.name)}>{`${method.name} in a terminal`}</PressButton>
            </div>
          ) : (
            <div key={method.id} style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId={`signin-${method.id}`} onPress={() => act('Signing in', async () => setAuth(await api.codingAgents.signIn(agent.id, method.id)))}>{method.name}</PressButton>
            </div>
          ),
        )}
      {terminalFor && (
        <SignInBox name={agent.name} command={terminalFor} folder={folder} onClose={() => setTerminalFor(null)} onDone={() => {
          setTerminalFor(null)
          act('Checking', async () => setAuth(await api.codingAgents.check(agent.id, true)))
        }} />
      )}
      {steps.map((step, at) => <Text key={at} size="xs" tone="muted">{step}</Text>)}
    </div>
  )
}

export function Agents({ api, folder }: PageProps) {
  const of = useResource(() => api.codingAgents.list())
  const [log, setLog] = useState<string[] | null>(null)
  return (
    <Read of={of}>
      {agents => (
        <Section title="Coding agents">
          {agents.map(agent => <Agent key={agent.id} api={api} agent={agent} folder={folder} changed={() => void of.reload()} />)}
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            <PressButton testId="agent-log" kind="quiet" onPress={() => setLog(api.codingAgents.log())}>Show the log</PressButton>
            <PressButton testId="agent-stop" kind="quiet" onPress={() => void of.run('Stopping', () => `Stopped ${api.codingAgents.stop()} agents.`)}>Stop running agents</PressButton>
          </div>
          {log && <Text size="xs" tone="muted">{log.slice(-40).join('\n') || 'The log is empty.'}</Text>}
        </Section>
      )}
    </Read>
  )
}
