// People on the service: search by handle or name, then one person's page with their projects. Adding a friend works;
// messaging waits for the inbox. What people wrote is drawn as plain text.
import { useEffect } from 'react'
import type { FoundPerson, PersonPage } from '../../bridge'
import { PressButton } from '../../ui/button'
import { SearchBar } from '../../ui/search'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Empty, Group } from '../settings/Group'
import type { Shared } from './Explore'
import { coverOf } from './Layout'
import { AppCard, Grid, Tile } from './Market'

/** A round picture, or the lettered tile while there is none. */
function Face({ url, name, size }: { url: string | null; name: string; size: number }) {
  const { scale, colors } = useLook()
  const side = size * scale
  if (url) return <img src={url} objectFit="cover" style={{ width: side, height: side, flexShrink: 0, borderRadius: side / 2, backgroundColor: colors.recess }} />
  return <Tile name={name} size={size} />
}

const shown = (p: { name: string | null; handle: string }) => p.name ?? `@${p.handle}`

function Result({ person, onOpen }: { person: FoundPerson; onOpen: () => void }) {
  const { colors } = useLook()
  return (
    <div
      testId={`person-${person.handle}`}
      onClick={onOpen}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexShrink: 0, padding: 12, borderRadius: radius.surface, backgroundColor: colors.surface1, hover: { backgroundColor: colors.surface2 } }}
    >
      <Face url={person.avatar} name={shown(person)} size={36} />
      <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, flexGrow: 1 }}>
        <Text weight={500} oneLine>{shown(person)}</Text>
        {person.name && <Text size="xs" tone="subtle" oneLine>{`@${person.handle}`}</Text>}
      </div>
    </div>
  )
}

/** What you can do about a friendship, by where it stands. */
function Friendship({ person, shared }: { person: PersonPage; shared: Shared }) {
  const { run } = shared
  const handle = person.handle
  switch (person.relation) {
    case 'me':
      return <Text tone="subtle">This is you</Text>
    case 'friend':
      return <PressButton testId="unfriend" onPress={() => run({ call: 'dropFriend', handle })}>Friends · Remove</PressButton>
    case 'they-asked':
      return (
        <>
          <PressButton testId="accept-friend" kind="primary" onPress={() => run({ call: 'acceptFriend', handle })}>Accept request</PressButton>
          <PressButton testId="decline-friend" kind="quiet" onPress={() => run({ call: 'dropFriend', handle })}>Decline</PressButton>
        </>
      )
    case 'you-asked':
      return <PressButton testId="withdraw-friend" onPress={() => run({ call: 'dropFriend', handle })}>Request sent · Withdraw</PressButton>
    default:
      return <PressButton testId="add-friend" kind="primary" onPress={() => run({ call: 'askFriend', handle })}>Add friend</PressButton>
  }
}

function Profile({ person, shared }: { person: PersonPage; shared: Shared }) {
  const { colors, scale } = useLook()
  const { run } = shared
  return (
    <>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', height: 120 * scale, padding: 10, borderTopLeftRadius: radius.surface, borderTopRightRadius: radius.surface, backgroundColor: coverOf(person.handle) }}>
          {person.banner && <img testId="person-banner" src={person.banner} objectFit="cover" style={{ position: 'absolute', left: 0, top: 0, width: '100%', height: 120 * scale, borderTopLeftRadius: radius.surface, borderTopRightRadius: radius.surface }} />}
          <PressButton testId="people-back" kind="quiet" onPress={() => run({ call: 'closePerson' })}>Back</PressButton>
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', gap: 16, paddingLeft: 24, paddingRight: 24, marginTop: -36 * scale }}>
          <div style={{ display: 'flex', flexShrink: 0, padding: 4, borderRadius: 44 * scale, backgroundColor: colors.surface1 }}>
            <Face url={person.avatar} name={shown(person)} size={72} />
          </div>
          <div style={{ flexGrow: 1 }} />
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, paddingBottom: 4 }}>
            <Friendship person={person} shared={shared} />
            {person.relation !== 'me' && <Text testId="message-soon" size="xs" tone="subtle">Messages are coming soon</Text>}
          </div>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6, paddingLeft: 24, paddingRight: 24, paddingTop: 12, paddingBottom: 22 }}>
          <Text testId="person-name" size="title" weight={600}>{shown(person)}</Text>
          {person.name && <Text tone="subtle">{`@${person.handle}`}</Text>}
          {person.bio && <Text>{person.bio}</Text>}
        </div>
      </div>
      <Text size="label" tone="subtle" weight={500}>{`Projects · ${person.projects.length}`}</Text>
      {person.projects.length === 0 ? (
        <Group><Empty>No public projects yet.</Empty></Group>
      ) : (
        <Grid>
          {person.projects.map(p => <AppCard key={p.id} testId={`their-${p.id}`} id={p.id} name={p.name} summary={p.description} chips={p.language ? [{ text: p.language, warning: false }] : []} onOpen={() => run({ call: 'show', id: p.id })} />)}
        </Grid>
      )}
    </>
  )
}

export function PeopleView({ shared }: { shared: Shared }) {
  const { people, run } = shared
  // Friends are read once so the page can say where a friendship stands.
  useEffect(() => void run({ call: 'crowd' }), [])
  if (people.open) return <Profile person={people.open} shared={shared} />
  return (
    <>
      <SearchBar testId="people-search" label="Search people" placeholder="Search people by username or name" initial={people.query} onSearch={query => run({ call: 'findPeople', query })} />
      {people.problem && <Text testId="people-problem" tone="danger">{people.problem}</Text>}
      {people.found.length === 0 ? (
        <Group><Empty>{people.query ? 'No one matches. Try another username.' : 'Type a username or a name to find someone.'}</Empty></Group>
      ) : (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6, flexShrink: 0 }}>
          {people.found.map(person => <Result key={person.handle} person={person} onOpen={() => run({ call: 'showPerson', handle: person.handle })} />)}
        </div>
      )}
    </>
  )
}
