// Which service this is, who is signed in, and pointing at another service.
import { useState } from 'react'
import { PressButton } from '../../ui/button'
import { Field } from '../../ui/field'
import { Line } from '../../ui/page'
import { Secret } from '../../ui/secret'
import { Actions, Group, Labeled, Stack } from '../settings/Group'
import type { Shared } from './Explore'

export function Account({ shared, signIn }: { shared: Shared; signIn: () => void }) {
  const { page, run } = shared
  const { account } = page
  const [address, setAddress] = useState('')
  return (
    <Group>
      <Line label={account.shown ?? (page.connected ? 'Not signed in' : 'Not connected')} hint={page.address ?? undefined}>
        {page.connected && !account.user && !account.waiting && <PressButton testId="sign-in" kind="primary" onPress={signIn}>Sign in</PressButton>}
        {account.user && <PressButton testId="sign-out" onPress={() => run({ call: 'signOut' })}>Sign out</PressButton>}
        {page.connected && <PressButton testId="refresh" kind="quiet" onPress={() => run({ call: 'refresh' })}>Refresh</PressButton>}
        <PressButton testId="other-service" kind="quiet" selected={page.connecting} onPress={() => run({ call: 'toggleConnecting' })}>Another service</PressButton>
      </Line>
      {account.waiting && (
        <>
          <Line label={`Finish signing in in your browser${account.signInHost ? ` at ${account.signInHost}` : ''}.`}>
            <PressButton testId="cancel-sign-in" onPress={() => run({ call: 'cancelSignIn' })}>Cancel</PressButton>
          </Line>
        </>
      )}
      {page.connecting && (
        <>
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
        </>
      )}
    </Group>
  )
}
