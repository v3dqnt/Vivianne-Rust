// Your own page in Explore: your picture, banner, name and bio as kept on this computer, your friends and the requests
// waiting on you, and the shared projects you are in. Friends can be accepted, declined or removed here.
import { useEffect, useMemo } from 'react'
import { profile as profiles, type Friend, type Profile } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Empty, Group } from '../settings/Group'
import type { Shared } from './Explore'
import { coverOf } from './Layout'
import { AppCard, Grid, Tile } from './Market'

function useMe(): Profile | null {
  return useMemo(() => {
    try {
      return profiles.page()
    } catch {
      return null
    }
  }, [])
}

const label = (f: Friend) => f.name ?? `@${f.handle}`

function Row({ friend, children }: { friend: Friend; children: React.ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexShrink: 0, padding: 10, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      <Tile name={label(friend)} size={32} />
      <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, flexGrow: 1 }}>
        <Text weight={500} oneLine>{label(friend)}</Text>
        {friend.name && <Text size="xs" tone="subtle" oneLine>{`@${friend.handle}`}</Text>}
      </div>
      {children}
    </div>
  )
}

export function YouView({ shared, onPerson }: { shared: Shared; /** Opens a friend's page, which is drawn under People. */ onPerson: (handle: string) => void }) {
  const { colors, scale } = useLook()
  const { crowd, run } = shared
  const me = useMe()
  useEffect(() => void run({ call: 'crowd' }), [])
  const name = me?.name?.trim() || (crowd.handle ? `@${crowd.handle}` : 'You')
  const { friends, asked_me, i_asked } = crowd.friends
  const open = onPerson
  return (
    <>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
        <div style={{ height: 120 * scale, borderTopLeftRadius: radius.surface, borderTopRightRadius: radius.surface, backgroundColor: coverOf(crowd.handle ?? name) }}>
          {me?.banner && <img testId="you-banner" src={me.banner} objectFit="cover" style={{ width: '100%', height: 120 * scale, borderTopLeftRadius: radius.surface, borderTopRightRadius: radius.surface }} />}
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', paddingLeft: 24, paddingRight: 24, marginTop: -36 * scale }}>
          <div style={{ display: 'flex', flexShrink: 0, padding: 4, borderRadius: 44 * scale, backgroundColor: colors.surface1 }}>
            {me?.avatar
              ? <img testId="you-avatar" src={me.avatar} objectFit="cover" style={{ width: 72 * scale, height: 72 * scale, borderRadius: 36 * scale }} />
              : <Tile name={name} size={72} />}
          </div>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: 24, paddingRight: 24, paddingTop: 12, paddingBottom: 22 }}>
          <Text testId="you-name" size="title" weight={600}>{name}</Text>
          {crowd.handle && <Text tone="subtle">{`@${crowd.handle}`}</Text>}
          {me?.bio ? <Text>{me.bio}</Text> : null}
          <Text size="xs" tone="subtle">{`${crowd.projects.length} projects · ${friends.length} friends`}</Text>
        </div>
      </div>
      {!crowd.signedIn && <Text tone="muted">Sign in to see your friends and projects.</Text>}
      {crowd.problem && <Text testId="you-problem" tone="danger">{crowd.problem}</Text>}
      {asked_me.length > 0 && (
        <>
          <Text size="label" tone="subtle" weight={500}>{`Friend requests · ${asked_me.length}`}</Text>
          {asked_me.map(f => (
            <Row key={f.handle} friend={f}>
              <PressButton testId={`accept-${f.handle}`} kind="primary" onPress={() => run({ call: 'acceptFriend', handle: f.handle })}>Accept</PressButton>
              <PressButton testId={`decline-${f.handle}`} kind="quiet" onPress={() => run({ call: 'dropFriend', handle: f.handle })}>Decline</PressButton>
            </Row>
          ))}
        </>
      )}
      <Text size="label" tone="subtle" weight={500}>{`Friends · ${friends.length}`}</Text>
      {friends.length === 0 ? (
        <Group><Empty>No friends yet. Find people under People and add them.</Empty></Group>
      ) : (
        friends.map(f => (
          <Row key={f.handle} friend={f}>
            <PressButton testId={`view-${f.handle}`} kind="quiet" onPress={() => open(f.handle)}>View</PressButton>
            <PressButton testId={`remove-${f.handle}`} kind="quiet" onPress={() => run({ call: 'dropFriend', handle: f.handle })}>Remove</PressButton>
          </Row>
        ))
      )}
      {i_asked.length > 0 && (
        <>
          <Text size="label" tone="subtle" weight={500}>{`Waiting on them · ${i_asked.length}`}</Text>
          {i_asked.map(f => (
            <Row key={f.handle} friend={f}>
              <PressButton testId={`withdraw-${f.handle}`} kind="quiet" onPress={() => run({ call: 'dropFriend', handle: f.handle })}>Withdraw</PressButton>
            </Row>
          ))}
        </>
      )}
      <Text size="label" tone="subtle" weight={500}>{`Projects · ${crowd.projects.length}`}</Text>
      {crowd.projects.length === 0 ? (
        <Group><Empty>No shared projects yet. Share one from Projects with the + button.</Empty></Group>
      ) : (
        <Grid>
          {crowd.projects.map(p => <AppCard key={p.id} testId={`mine-${p.id}`} id={p.id} name={p.name} summary={p.summary} chips={[{ text: p.owner ? 'Owner' : p.role, warning: false }]} onOpen={() => run({ call: 'show', id: p.id })} />)}
        </Grid>
      )}
    </>
  )
}
