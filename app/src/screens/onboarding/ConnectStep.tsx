// Step three: something to answer with. Coding agents found on this computer are signed in to, or the person brings an
// API key for one of the model providers.
import { memo, useCallback, useEffect, useState } from 'react'
import type { AgentAuth, CodingAgent, Providers } from '../../bridge'
import { SignInBox } from '../panels/SignInBox'
import { BrandTile } from '../../ui/brand'
import { PressButton } from '../../ui/button'
import { Secret } from '../../ui/secret'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { OnboardingCalls } from './calls'

const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** Opens a terminal for a sign-in; `done` once the person says they have signed in. */
type InTerminal = (name: string, command: string, done: () => void) => void

const AgentRow = memo(function AgentRow({ calls, agent, onReady, inTerminal }: { calls: OnboardingCalls; agent: CodingAgent; onReady: () => void; inTerminal: InTerminal }) {
  const { colors } = useLook()
  const [auth, setAuth] = useState<AgentAuth | null>(agent.signedIn ? { state: 'signedIn' } : null)
  const [busy, setBusy] = useState(false)
  const [ready, setReady] = useState(agent.ready)
  const act = (work: () => Promise<AgentAuth>) => {
    setBusy(true)
    work().then(
      next => {
        setAuth(next)
        if (next.state === 'signedIn') onReady()
      },
      error => setAuth({ state: 'failed', why: words(error) }),
    ).finally(() => setBusy(false))
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 10, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10 }}>
        <BrandTile id={agent.id} name={agent.name} size={28} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Text weight={500}>{agent.name}</Text>
          <Text size="xs" tone="subtle">{auth?.state === 'signedIn' ? 'Signed in' : agent.status}</Text>
        </div>
        {auth?.state !== 'signedIn' && (
          <PressButton testId={`connect-${agent.id}`} onPress={busy ? () => {} : () => act(async () => {
            // One that was never downloaded cannot be asked anything.
            if (!ready) {
              await calls.setUp(agent.id)
              setReady(true)
            }
            return calls.check(agent.id)
          })}>{busy ? (ready ? 'Checking…' : 'Setting up…') : ready ? 'Sign in' : 'Set up and sign in'}</PressButton>
        )}
      </div>
      {auth?.state === 'failed' && <Text size="xs" tone="danger">{auth.why}</Text>}
      {auth?.state === 'needsSignIn' && auth.methods.map(method =>
        method.kind === 'terminal' ? (
          <div key={method.id} style={{ display: 'flex', flexDirection: 'row' }}>
            <PressButton testId={`method-${agent.id}-${method.id}`} onPress={() => inTerminal(agent.name, method.command ?? method.name, () => act(() => calls.check(agent.id)))}>{`${method.name} in a terminal`}</PressButton>
          </div>
        ) : (
          <div key={method.id} style={{ display: 'flex', flexDirection: 'row' }}>
            <PressButton testId={`method-${agent.id}-${method.id}`} onPress={() => act(() => calls.signIn(agent.id, method.id))}>{method.name}</PressButton>
          </div>
        ),
      )}
    </div>
  )
})

/** Rows beyond this many are drawn by a list that draws only those in view. */
const PLAIN = 4

/** Reports when anything was connected, so the step can say Continue. */
export function ConnectStep({ calls, folder, onConnected }: { calls: OnboardingCalls; folder: string; onConnected: () => void }) {
  const { colors } = useLook()
  const [agents, setAgents] = useState<CodingAgent[]>([])
  const [providers, setProviders] = useState<Providers['cloud']>([])
  const [provider, setProvider] = useState<string | null>(null)
  const [saved, setSaved] = useState<string[]>([])
  const [problem, setProblem] = useState<string | null>(null)
  useEffect(() => {
    let alive = true
    calls.agents().then(list => alive && setAgents(list.filter(agent => agent.available)), () => {})
    calls.providers().then(page => alive && setProviders(page.cloud), () => {})
    return () => {
      alive = false
    }
  }, [])
  // Over the step, not in a row: a row may be in a list that only draws what is in view.
  const [terminal, setTerminal] = useState<{ name: string; command: string; done: () => void } | null>(null)
  const inTerminal = useCallback<InTerminal>((name, command, done) => setTerminal({ name, command, done }), [])
  // One function for every row, so a row that did not change is not drawn again.
  const ready = useCallback(() => onConnected(), [onConnected])
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 14 }}>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
        <Text weight={500}>Coding agents on this computer</Text>
        {agents.length === 0 && <Text size="xs" tone="subtle">None found. Install one and it appears in Settings, under Coding agents.</Text>}
        {agents.length > PLAIN ? (
          <virtual-list estimatedItemHeight={62} style={{ display: 'flex', flexDirection: 'column', height: 62 * PLAIN, width: '100%' }}>
            {agents.map(agent => <div key={agent.id} style={{ display: 'flex', flexDirection: 'column', paddingBottom: 6 }}><AgentRow calls={calls} agent={agent} onReady={ready} inTerminal={inTerminal} /></div>)}
          </virtual-list>
        ) : agents.map(agent => <AgentRow key={agent.id} calls={calls} agent={agent} onReady={ready} inTerminal={inTerminal} />)}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', gap: 6, padding: 10, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
        <Text weight={500}>Or bring your own API key</Text>
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
          {providers.map(entry => (
            <PressButton key={entry.id} testId={`provider-${entry.id}`} kind="quiet" selected={provider === entry.id} onPress={() => setProvider(entry.id)}>{saved.includes(entry.id) || entry.connected ? `${entry.name} ✓` : entry.name}</PressButton>
          ))}
        </div>
        {provider && (
          <Secret testId="api-key" label="API key" action="Save" onKeep={async key => {
            setProblem(null)
            try {
              await calls.saveKey(provider, key)
              setSaved(now => [...now, provider])
              onConnected()
              return true
            } catch (error) {
              setProblem(words(error))
              return false
            }
          }} />
        )}
        <Text size="xs" tone="subtle">The key is kept on this computer and sent only to the provider.</Text>
        {problem && <Text tone="danger">{problem}</Text>}
      </div>
      {terminal && (
        <SignInBox name={terminal.name} command={terminal.command} folder={folder} onClose={() => setTerminal(null)} onDone={() => {
          setTerminal(null)
          terminal.done()
        }} />
      )}
    </div>
  )
}
