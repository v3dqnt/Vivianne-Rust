// The first-run walk-through: the account, bringing sessions over from other coding agents, something to answer with,
// and a look at Reviews and Issues. Every step can be left as it is, and the tour can be skipped whole.
import { useCallback, useEffect, useMemo, useState } from 'react'
import type { ExploreCalls } from '../explore/Explore'
import { AccountStep } from './AccountStep'
import { cached, type OnboardingCalls } from './calls'
import { ConnectStep } from './ConnectStep'
import { GithubConnect } from './GithubConnect'
import { Frame } from './Frame'
import { ImportStep } from './ImportStep'
import { TourStep } from './TourStep'

const STEPS = 4

export function Onboarding({ calls: given, folder, shared, browse, onDone }: {
  calls: OnboardingCalls
  /** The project the sessions are brought into. */
  folder: string
  shared?: ExploreCalls
  browse: (address: string) => void
  onDone: () => void
}) {
  // Read once for every step, and started now, so each step opens on what it needs rather than on a wait.
  const calls = useMemo(() => cached(given), [given])
  useEffect(() => {
    void calls.agents().catch(() => {})
    void calls.providers().catch(() => {})
  }, [calls])
  const [at, setAt] = useState(0)
  const [signedIn, setSignedIn] = useState(false)
  const [imported, setImported] = useState(0)
  const [connected, setConnected] = useState(false)
  const markConnected = useCallback(() => setConnected(true), [])
  const next = () => setAt(now => now + 1)
  const back = at > 0 ? () => setAt(now => now - 1) : undefined
  const finish = () => {
    calls.finish()
    onDone()
  }
  const common = { at, of: STEPS, back }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minHeight: 0 }}>
      {at === 0 && (
        <Frame {...common} title="Welcome to Vivianne" lead="Sign in to share projects and sync your profile. You can skip this and sign in later." next={next} nextLabel={signedIn ? 'Continue' : 'Skip for now'}>
          <AccountStep shared={shared} browse={browse} onSignedIn={setSignedIn} />
          <GithubConnect calls={calls} browse={browse} />
        </Frame>
      )}
      {at === 1 && (
        <Frame {...common} title="Bring your earlier sessions" lead="Pick the coding agents you have used before. Their sessions in this project come in as threads you can go on with." next={next} nextLabel={imported > 0 ? 'Continue' : 'Skip for now'}>
          <ImportStep calls={calls} folder={folder} onImported={setImported} />
        </Frame>
      )}
      {at === 2 && (
        <Frame {...common} title="Connect something to answer with" lead="Sign in to a coding agent, or bring your own API key. You can change this any time in Settings." next={next} nextLabel={connected ? 'Continue' : 'Skip for now'}>
          <ConnectStep calls={calls} folder={folder} onConnected={markConnected} />
        </Frame>
      )}
      {at === 3 && (
        <Frame {...common} title="Reviews and issues" lead="Where pull requests and issues live, and what each part is for." skip={{ label: 'Skip tutorial', go: finish }} next={finish} nextLabel="Start using Vivianne">
          <TourStep />
        </Frame>
      )}
    </div>
  )
}
