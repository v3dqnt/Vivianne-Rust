// Step one: the account. Signing in happens in the browser, as it does from the Projects page.
import { useEffect, useRef, useState } from 'react'
import type { ExplorePage } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import type { ExploreCalls } from '../explore/Explore'

const words = (error: unknown) => (error instanceof Error ? error.message : String(error))

/** Reports whether this computer is signed in, so the step can say Continue and not Skip. */
export function AccountStep({ shared, browse, onSignedIn }: { shared?: ExploreCalls; browse: (address: string) => void; onSignedIn: (signed: boolean) => void }) {
  const [page, setPage] = useState<ExplorePage | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const alive = useRef(true)
  const starting = useRef(false)
  const show = (next: ExplorePage) => {
    if (!alive.current) return
    setPage(next)
    onSignedIn(!!next.account.user)
  }
  useEffect(() => {
    alive.current = true
    if (shared) void shared.run({ call: 'open' }).then(show, error => alive.current && setProblem(words(error)))
    return () => {
      alive.current = false
    }
  }, [])

  const signIn = async () => {
    if (!shared || starting.current) return
    starting.current = true
    setProblem(null)
    try {
      const next = await shared.run({ call: 'beginSignIn' })
      show(next)
      const address = next.account.waiting
      if (!address) return
      // Waits for the browser for as long as the person takes.
      const finished = shared.run({ call: 'finishSignIn' })
      browse(address)
      show(await finished)
    } catch (error) {
      if (alive.current) setProblem(words(error))
    } finally {
      starting.current = false
    }
  }
  const cancel = () => void shared?.run({ call: 'cancelSignIn' }).then(show, () => {})

  if (!shared || (page && !page.connected)) {
    return <Text tone="subtle" testId="account-offline">The account service is not reachable from here. You can sign in later, from Settings.</Text>
  }
  if (page?.account.user) return <Text testId="account-signed-in" tone="accent">{`Signed in as ${page.account.shown?.split(' · ')[0] ?? page.account.user}.`}</Text>
  if (page?.account.waiting) {
    return (
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10 }}>
        <Text tone="muted">{`Finish signing in in your browser${page.account.signInHost ? ` at ${page.account.signInHost}` : ''}.`}</Text>
        <PressButton testId="cancel-sign-in" kind="quiet" onPress={cancel}>Cancel</PressButton>
      </div>
    )
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 8, alignItems: 'start' }}>
      <PressButton testId="sign-in" kind="primary" onPress={() => void signIn()}>Sign in with your browser</PressButton>
      <Text size="xs" tone="subtle">Your account is for shared projects, friends and syncing your profile. Everything else works without it.</Text>
      {problem && <Text tone="danger">{problem}</Text>}
    </div>
  )
}
