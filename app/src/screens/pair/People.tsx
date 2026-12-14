// The people side of Multiplayer: friends (asked by handle, accepted by the other), and the shared projects you own
// or joined. Names are handles and what people wrote: plain text.
import { useCallback, useEffect, useState, type ReactNode } from 'react'
import type { Crowd, ExploreCommand, Friend } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

/** What the section needs: the crowd as last read, and a way to change it. */
export interface PeopleCalls {
  crowd: () => Crowd
  run: (command: ExploreCommand) => Promise<unknown>
}

const initial = (name: string) => (name.replace(/^@/, '').trim()[0] ?? '?').toUpperCase()

function Section({ title, count, children }: { title: string; count?: number; children: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6 }}>
      <Text size="label" tone="subtle" weight={600}>{count === undefined ? title : `${title} · ${count}`}</Text>
      {children}
    </div>
  )
}

function Row({ name, detail, live, children }: { name: string; detail?: string; live?: boolean; children?: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, paddingTop: 7, paddingBottom: 7, borderBottomWidth: 1, borderColor: colors.hairline }}>
      <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 28, height: 28, borderRadius: 14, backgroundColor: colors.surface3, flexShrink: 0, position: 'relative' }}>
        <Text size="sm" weight={600} tone="muted">{initial(name)}</Text>
        {live ? <div style={{ position: 'absolute', right: -1, bottom: -1, width: 9, height: 9, borderRadius: 5, backgroundColor: colors.success, borderWidth: 2, borderColor: colors.surface1 }} /> : null}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
        <Text weight={500} oneLine>{name}</Text>
        {detail ? <Text size="xs" tone="subtle" oneLine>{detail}</Text> : null}
      </div>
      {children}
    </div>
  )
}

/** "Bob is working · Ana is here", or nothing when nobody else is. */
const here = (online: { name: string; working: boolean }[]) =>
  online.length === 0 ? undefined : online.slice(0, 3).map(h => `${h.name} ${h.working ? 'is working' : 'is here'}`).join(' · ') + (online.length > 3 ? ` · ${online.length - 3} more` : '')

const who = (f: Friend) => (f.name ? `${f.name} · @${f.handle}` : `@${f.handle}`)

export function People({ calls }: { calls: PeopleCalls }) {
  const { colors } = useLook()
  const [crowd, setCrowd] = useState<Crowd>(() => calls.crowd())
  const [handle, setHandle] = useState('')
  const [busy, setBusy] = useState(false)
  const act = useCallback(async (command: ExploreCommand) => {
    setBusy(true)
    try { await calls.run(command) } catch { /* the crowd says what went wrong */ }
    setCrowd(calls.crowd())
    setBusy(false)
  }, [calls])
  useEffect(() => void act({ call: 'crowd' }), [act])
  // Presence arrives on its own; read what was heard every few seconds while the page is open.
  useEffect(() => {
    const every = setInterval(() => setCrowd(calls.crowd()), 3000)
    return () => clearInterval(every)
  }, [calls])

  if (!crowd.signedIn) {
    return (
      <Section title="People">
        <Text tone="muted">Sign in to see your friends and the shared projects you belong to.</Text>
      </Section>
    )
  }
  const { friends, asked_me, i_asked } = crowd.friends
  const owned = crowd.projects.filter(p => p.owner)
  const joined = crowd.projects.filter(p => !p.owner)
  const ask = () => { const h = handle.trim(); if (h) { setHandle(''); void act({ call: 'askFriend', handle: h }) } }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 20, maxWidth: 600 }}>
      {crowd.problem ? <Text tone="danger">{crowd.problem}</Text> : null}
      <Section title="Friends" count={crowd.friendsMissing ? undefined : friends.length}>
        {crowd.friendsMissing ? (
          <Text tone="muted">Friends aren't available on this service yet.</Text>
        ) : (
          <>
            {crowd.handle ? (
              <div style={{ display: 'flex', flexDirection: 'row', gap: 8, alignItems: 'center' }}>
                <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
                  <Field testId="friend-handle" label="Their handle" value={handle} placeholder="Add a friend by handle" onChange={setHandle} onSubmit={ask} />
                </div>
                <PressButton testId="friend-ask" kind="primary" onPress={ask}>{busy ? 'Asking…' : 'Ask'}</PressButton>
              </div>
            ) : (
              <Text tone="muted">Choose a handle on your profile first; friends find you by it.</Text>
            )}
            {asked_me.map(f => (
              <Row key={`in-${f.handle}`} name={who(f)} detail="Wants to be friends">
                <PressButton testId={`friend-accept-${f.handle}`} kind="primary" onPress={() => void act({ call: 'acceptFriend', handle: f.handle })}>Accept</PressButton>
                <PressButton testId={`friend-decline-${f.handle}`} kind="quiet" onPress={() => void act({ call: 'dropFriend', handle: f.handle })}>Decline</PressButton>
              </Row>
            ))}
            {friends.map(f => (
              <Row key={`f-${f.handle}`} name={who(f)}>
                <PressButton testId={`friend-drop-${f.handle}`} kind="quiet" label={`Remove ${f.handle}`} onPress={() => void act({ call: 'dropFriend', handle: f.handle })}>Remove</PressButton>
              </Row>
            ))}
            {i_asked.map(f => (
              <Row key={`out-${f.handle}`} name={who(f)} detail="Asked, waiting for them">
                <PressButton testId={`friend-withdraw-${f.handle}`} kind="quiet" onPress={() => void act({ call: 'dropFriend', handle: f.handle })}>Withdraw</PressButton>
              </Row>
            ))}
            {friends.length + asked_me.length + i_asked.length === 0 ? <Text size="sm" tone="subtle">No friends yet.</Text> : null}
          </>
        )}
      </Section>
      <Section title="Your projects" count={crowd.projects.length}>
        {crowd.onlineMissing && crowd.projects.length > 0 ? <Text size="sm" tone="subtle">Who is online isn't available on this service yet.</Text> : null}
        {crowd.projects.length === 0 ? <Text size="sm" tone="subtle">You don't own or belong to a shared project yet.</Text> : null}
        {[...owned, ...joined].map(p => (
          <Row key={p.id} name={p.name} detail={here(p.online) ?? (p.summary || undefined)} live={p.online.length > 0}>
            <div style={{ paddingLeft: 8, paddingRight: 8, paddingTop: 2, paddingBottom: 2, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
              <Text size="xs" tone="muted">{p.owner ? 'Owner' : p.role.charAt(0).toUpperCase() + p.role.slice(1)}</Text>
            </div>
          </Row>
        ))}
      </Section>
    </div>
  )
}
