// Who is signed in, and signing in or out. Signed in, it is only your picture, your name and the way out; the service's
// address and pointing at another service are only offered while signed out.
import { useMemo, useState } from 'react'
import { profile as profiles, type Profile } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Field } from '../../ui/field'
import { Secret } from '../../ui/secret'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Actions, Labeled, Stack } from '../settings/Group'
import type { Shared } from './Explore'

const FACE = 34

/** Your page as kept on this computer: the picture and the name you chose. Nothing when it cannot be read. */
function useMe(): Profile | null {
  return useMemo(() => {
    try {
      return profiles.page()
    } catch {
      return null
    }
  }, [])
}

function Face({ me, fallback }: { me: Profile | null; fallback: string }) {
  const { colors, scale } = useLook()
  const side = FACE * scale
  if (me?.avatar) return <img src={me.avatar} objectFit="cover" style={{ width: side, height: side, flexShrink: 0, borderRadius: side / 2 }} />
  const initials = me?.initials || (fallback[0] ?? '?').toUpperCase()
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: side, height: side, borderRadius: side / 2, backgroundColor: colors.surface3 }}>
      <text style={{ color: colors.ink, fontSize: 13 * scale, fontWeight: 500 }}>{initials}</text>
    </div>
  )
}

export function Account({ shared, signIn, busy }: { shared: Shared; signIn: () => void; busy?: boolean }) {
  const { page, run } = shared
  const { account } = page
  const { colors } = useLook()
  const me = useMe()
  const [address, setAddress] = useState('')
  // The account's own words are "name · …id": the name is the part before the dot.
  const accountName = account.shown?.split(' · ')[0] ?? ''
  const name = me?.name?.trim() || accountName || 'you'
  const card = { display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexShrink: 0, paddingLeft: 14, paddingRight: 10, paddingTop: 10, paddingBottom: 10, borderRadius: radius.surface, backgroundColor: colors.surface1 } as const

  if (account.user) {
    // A small cluster for the page's header: your picture, your name over the words "Signed in", and the way out.
    return (
      <div testId="signed-in" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, flexShrink: 0 }}>
        <Face me={me} fallback={name} />
        <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0 }}>
          <Text size="sm" weight={500} oneLine>{name}</Text>
          <Text size="xs" tone="subtle">{busy ? 'Loading…' : 'Signed in'}</Text>
        </div>
        <PressButton testId="sign-out" kind="quiet" onPress={() => run({ call: 'signOut' })}>Sign out</PressButton>
      </div>
    )
  }

  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 12, flexShrink: 0 }}>
      <div style={card}>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, flexGrow: 1, minWidth: 0 }}>
          <Text size="sm" weight={500}>{account.waiting ? 'Finishing sign in' : page.connected ? 'Not signed in' : 'Not connected'}</Text>
          <Text size="xs" tone="subtle">
            {account.waiting
              ? `Finish signing in in your browser${account.signInHost ? ` at ${account.signInHost}` : ''}.`
              : 'Sign in to share projects and join others.'}
          </Text>
        </div>
        {account.waiting ? (
          <PressButton testId="cancel-sign-in" onPress={() => run({ call: 'cancelSignIn' })}>Cancel</PressButton>
        ) : (
          <>
            <PressButton testId="other-service" kind="quiet" selected={page.connecting} onPress={() => run({ call: 'toggleConnecting' })}>Another service</PressButton>
            {page.connected && <PressButton testId="sign-in" kind="primary" onPress={signIn}>Sign in</PressButton>}
          </>
        )}
      </div>
      {page.connecting && (
        <div style={{ ...card, flexDirection: 'column', alignItems: 'stretch', padding: 14 }}>
          <Stack>
            <Labeled label="Service address">
              <Field testId="service-address" label="Service address" placeholder="https://" value={address} onChange={setAddress} />
            </Labeled>
            <Labeled label="Access token">
              <Secret testId="service-token" label="Access token" action="Connect" onKeep={token => {
                run({ call: 'connect', address: address.trim(), token })
                return true
              }} />
            </Labeled>
          </Stack>
          {!page.defaultAddress && (
            <Actions>
              <PressButton testId="use-default" kind="quiet" onPress={() => run({ call: 'useDefault' })}>Use the usual service</PressButton>
            </Actions>
          )}
        </div>
      )}
    </div>
  )
}
