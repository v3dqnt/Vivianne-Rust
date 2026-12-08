// The Account page's door: nothing of a profile is drawn until the person has signed in to the service. Signing in
// opens the browser (Clerk, with GitHub) and waits for it, the same call the shared projects page makes.
import { useEffect, useRef, useState, type ReactNode } from 'react'
import type { ExplorePage } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { words } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import { useLook } from '../../../ui/theme'
import type { PageProps } from '../backend'

export function SignInGate({ api, children }: { api: PageProps['api']; children: (account: { shown: string | null; signOut: () => void; push: () => Promise<void> }) => ReactNode }) {
  const { colors, scale } = useLook()
  const [held] = useState(() => api.explore())
  const [page, setPage] = useState<ExplorePage | null>(null)
  const [problem, setProblem] = useState<string | null>(null)
  const alive = useRef(true)

  const send = async (call: Parameters<typeof held.run>[0]) => {
    setProblem(null)
    try {
      const next = await held.run(call)
      if (alive.current) setPage(next)
      return next
    } catch (error) {
      if (alive.current) setProblem(words(error))
      return null
    }
  }

  useEffect(() => {
    alive.current = true
    // `open` connects to the usual service, which is what both the sign-in and the signed-in check need.
    void send({ call: 'open' })
    return () => {
      alive.current = false
    }
  }, [])

  const signIn = async () => {
    const next = await send({ call: 'beginSignIn' })
    const address = next?.account.waiting
    if (!address) return
    void send({ call: 'finishSignIn' })
    try {
      api.openAddress(address)
    } catch (error) {
      setProblem(words(error))
    }
  }

  // Until the first answer, nothing is shown: not even the signed-out card, which would flash for a signed-in person.
  if (!page) return null
  if (page.account.user) return <>{children({ shown: page.account.shown, signOut: () => void send({ call: 'signOut' }), push: async () => {
      // A change the service did not take is said, not dropped: the page that asked shows it.
      const next = await send({ call: 'pushProfile' })
      if (next?.problem) throw new Error(next.problem)
    } })}</>
  const waiting = Boolean(page.account.waiting)
  return (
    <div testId="account-signed-out" style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', flexShrink: 0, gap: 12, paddingTop: 48 }}>
      <text style={{ color: colors.ink, fontSize: 22 * scale, fontWeight: 700 }}>Sign in to Vivianne</text>
      <Text size="sm" tone="subtle">Your profile, pictures and shared projects live with your account.</Text>
      {waiting ? (
        <>
          <Text size="sm" tone="muted">{`Finish signing in in your browser${page.account.signInHost ? ` at ${page.account.signInHost}` : ''}.`}</Text>
          <PressButton testId="cancel-sign-in" onPress={() => void send({ call: 'cancelSignIn' })}>Cancel</PressButton>
        </>
      ) : (
        <PressButton testId="sign-in" kind="primary" onPress={() => void signIn()}>Sign in</PressButton>
      )}
      {problem && <Text testId="problem" tone="danger">{problem}</Text>}
    </div>
  )
}
