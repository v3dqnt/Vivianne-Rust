// The marketplace's front: search and categories over the directory, the first project wide, and the rest as cards;
// or the projects you are in and the ones you asked to join.
import { useState } from 'react'
import { PressButton } from '../../ui/button'
import { Choice, Keep } from '../../ui/controls'
import { Line } from '../../ui/page'
import { Text } from '../../ui/text'
import { Empty, Group } from '../settings/Group'
import type { Shared } from './Explore'
import { AppCard, Featured, Grid } from './Market'

export function Front({ shared }: { shared: Shared }) {
  const { page, run, act } = shared
  const front = page.front
  const [category, setCategory] = useState(front.category)
  const searching = front.search.trim() !== '' || front.category !== ''
  // The first project is shown wide only on the plain front, with enough others to fill the grid under it.
  const [first, ...rest] = front.listings
  const featured = !searching && first && rest.length >= 3 ? first : null
  const cards = featured ? rest : front.listings
  return (
    <>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexShrink: 0 }}>
        <Choice testId="front" value={front.tab} onPick={tab => run({ call: 'front', front: tab })} options={[{ id: 'discover', label: 'Browse' }, { id: 'yours', label: 'Joined' }] as const} />
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <PressButton testId="new-project" kind="primary" onPress={() => run({ call: 'newProject' })}>New project</PressButton>
      </div>
      {front.tab === 'discover' ? (
        <>
          <div style={{ display: 'flex', flexDirection: 'column', gap: 10, flexShrink: 0 }}>
            <Keep testId="project-search" width={460} label="Search projects" placeholder="Search projects" initial={front.search} action="Search" onKeep={text => run({ call: 'search', text: text.trim(), category })} />
            {front.categories.length > 0 && (
              <Choice testId="category" options={[{ id: '', label: 'All' }, ...front.categories.map(id => ({ id, label: id }))]} value={category} onPick={picked => {
                setCategory(picked)
                run({ call: 'search', text: front.search, category: picked })
              }} />
            )}
          </div>
          {featured && <Featured id={featured.id} name={featured.name} summary={featured.summary} chips={featured.chips} onOpen={() => run({ call: 'show', id: featured.id })} />}
          {front.listings.length === 0 ? (
            <Group>
              <Empty>{front.looking ? 'Looking…' : searching ? 'No project matches. Try other words, or All.' : 'No projects shared yet. Yours could be the first: press New project.'}</Empty>
            </Group>
          ) : (
            <>
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline', gap: 8, flexShrink: 0 }}>
                <Text size="base" weight={600}>{searching ? 'Results' : featured ? 'More projects' : 'Projects'}</Text>
                <Text size="xs" tone="subtle">{`${front.listings.length}${front.more ? '+' : ''}`}</Text>
              </div>
              <Grid>
                {cards.map(card => <AppCard key={card.id} testId={`project-${card.id}`} id={card.id} name={card.name} summary={card.summary} chips={card.chips} onOpen={() => run({ call: 'show', id: card.id })} />)}
              </Grid>
            </>
          )}
          {front.more && (
            <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'center', flexShrink: 0 }}>
              <PressButton testId="more" onPress={() => run({ call: 'more' })}>Show more</PressButton>
            </div>
          )}
        </>
      ) : (
        <>
          {front.yours.length === 0 ? (
            <Group title="Your projects">
              <Empty>None yet. Start one with New project, or join one from Discover.</Empty>
            </Group>
          ) : (
            <>
              <Text size="base" weight={600}>Your projects</Text>
              <Grid>
                {front.yours.map(mine => (
                  <AppCard
                    key={mine.id}
                    testId={`show-${mine.id}`}
                    id={mine.id}
                    name={mine.name}
                    chips={mine.chips}
                    onOpen={() => run({ call: 'show', id: mine.id })}
                  />
                ))}
              </Grid>
            </>
          )}
          {/* Answered in a list of their own: a button inside a card would also open the card. */}
          {front.yours.some(mine => mine.accept) && (
            <Group title="Invitations">
              {front.yours.filter(mine => mine.accept).map(mine => (
                <Line key={mine.id} label={mine.name}>
                  <PressButton testId={`accept-${mine.id}`} kind="primary" onPress={() => act(mine.accept!.action)}>{mine.accept!.label}</PressButton>
                </Line>
              ))}
            </Group>
          )}
          {front.requests.length > 0 && (
            <Group title="Asked to join" hint="Waiting for the owners to answer.">
              {front.requests.map((request, at) => (
                <Line key={at} label={request.name}>
                  <PressButton testId={`withdraw-${at}`} onPress={() => act(request.withdraw.action)}>{request.withdraw.label}</PressButton>
                </Line>
              ))}
            </Group>
          )}
        </>
      )}
    </>
  )
}
