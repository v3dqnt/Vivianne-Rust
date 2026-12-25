// The marketplace's front: search and categories over the directory, the first project wide, and the rest as cards;
// or the projects you are in and the ones you asked to join.
import { useState, type ReactNode } from 'react'
import { IconButton, PressButton } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { SearchBar } from '../../ui/search'
import { useLook } from '../../ui/theme'
import { Line } from '../../ui/page'
import { Text } from '../../ui/text'
import { Empty, Group } from '../settings/Group'
import type { Shared } from './Explore'
import { AppCard, Featured, rowsOf } from './Market'
import { Queue } from './Checks'
import { PeopleView } from './PeopleView'
import { YouView } from './YouView'

/** A section's name in the label style, with how many are in it. */
function Heading({ title, count }: { title: string; count?: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline', gap: 6, flexShrink: 0, paddingTop: 4 }}>
      <Text size="label" tone="subtle" weight={500}>{title}</Text>
      {count !== undefined && <Text size="label" tone="subtle">{count}</Text>}
    </div>
  )
}

/** The front's blocks. A hook, not a component, so the page's scrolling column can open the fragment and draw each row of cards only while it is in view. */
export function useFront({ shared, account }: { shared: Shared; account?: ReactNode }) {
  const { scale } = useLook()
  const { page, run, act } = shared
  const front = page.front
  const [category, setCategory] = useState(front.category)
  // Projects or people: people are looked up by username and have no tab of their own on the host.
  const [kind, setKind] = useState<'projects' | 'people' | 'you'>('projects')
  const searching = front.search.trim() !== '' || front.category !== ''
  // The first project is shown wide only on the plain front, with enough others to fill the grid under it.
  const [first, ...rest] = front.listings
  const featured = !searching && first ? first : null
  const cards = featured ? rest : front.listings
  const browsing = front.tab === 'discover'
  const pick = (picked: string) => {
    setCategory(picked)
    run({ call: 'search', text: front.search, category: picked })
  }
  return (
    <div testId="front" style={{ display: 'flex', flexDirection: 'column', gap: 12, flexShrink: 0 }}>
      <div testId="explore-header" style={{ display: 'flex', flexDirection: 'column', gap: 16, flexShrink: 0, paddingBottom: 8 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 16 }}>
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 4 }}>
            <Text size="title" weight={600}>Explore</Text>
            {!browsing && <Text tone="muted">{front.tab === 'review' ? 'Projects the check held for a reviewer. Approve to let the owner list it.' : 'The projects you are in, and the ones you asked to join.'}</Text>}
          </div>
          {account}
        </div>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          {browsing ? <SearchBar testId="project-search" label="Search projects" placeholder="Search projects by name or what they do" initial={front.search} onSearch={text => run({ call: 'search', text, category })} /> : <div style={{ display: 'flex', flexGrow: 1 }} />}
          <IconButton testId="new-project" icon="plus" label="New project" primary box={36 * scale} onPress={() => run({ call: 'newProject' })} />
        </div>
      </div>
      <div testId="tabs" style={{ display: 'flex', flexDirection: 'column', gap: 0, flexShrink: 0, paddingBottom: 8 }}>
        <div style={{ display: 'flex', flexDirection: 'row', marginLeft: -10 }}>
          <Choice testId="kind" value={kind} onPick={setKind} options={[{ id: 'projects', label: 'Projects' }, { id: 'people', label: 'People' }, { id: 'you', label: 'You' }] as { id: 'projects' | 'people' | 'you'; label: string }[]} />
        </div>
        {kind === 'projects' && (
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexWrap: 'wrap', gap: 16, flexShrink: 0, marginLeft: -10 }}>
          <Choice testId="front" value={front.tab} onPick={tab => run({ call: 'front', front: tab })} options={[{ id: 'discover', label: 'Browse' }, { id: 'yours', label: 'Joined' }, ...(page.queue ? [{ id: 'review', label: page.queue.length ? `Review (${page.queue.length})` : 'Review' }] : [])] as { id: 'discover' | 'yours' | 'review'; label: string }[]} />
          {browsing && front.categories.length > 0 && (
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 2, minWidth: 0 }}>
              {[{ id: '', label: 'All' }, ...front.categories.map(id => ({ id, label: id.length <= 2 ? id.toUpperCase() : id[0]!.toUpperCase() + id.slice(1) }))].map(option => (
                <PressButton key={option.id} testId={`category-${option.id}`} kind="quiet" selected={category === option.id} onPress={() => pick(option.id)}>{option.label}</PressButton>
              ))}
            </div>
          )}
        </div>
        )}
      </div>
      {kind === 'you' ? <YouView shared={shared} onPerson={handle => { run({ call: 'showPerson', handle }); setKind('people') }} /> : kind === 'people' ? <PeopleView shared={shared} /> : (
      <>
      {front.tab === 'review' ? (
        <Queue shared={shared} />
      ) : front.tab === 'discover' ? (
        <>
          {featured && <Featured id={featured.id} name={featured.name} summary={featured.summary} chips={featured.chips} onOpen={() => run({ call: 'show', id: featured.id })} />}
          {front.listings.length === 0 ? (
            <Group>
              <Empty>{front.looking ? 'Looking…' : searching ? 'No project matches. Try other words, or All.' : 'No projects shared yet. Yours could be the first: share one with the + button.'}</Empty>
            </Group>
          ) : (
            <>
              {searching && <Heading title="Results" count={`${front.listings.length}${front.more ? '+' : ''}`} />}
              {rowsOf(cards.map(card => <AppCard key={card.id} testId={`project-${card.id}`} id={card.id} name={card.name} summary={card.summary} chips={card.chips} onOpen={() => run({ call: 'show', id: card.id })} />))}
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
              <Empty>None yet. Start one with the + button, or join one from Browse.</Empty>
            </Group>
          ) : (
            <>
              <Heading title="Your projects" count={String(front.yours.length)} />
              {rowsOf(
                front.yours.map(mine => (
                  <AppCard
                    key={mine.id}
                    testId={`show-${mine.id}`}
                    id={mine.id}
                    name={mine.name}
                    chips={mine.chips}
                    onOpen={() => run({ call: 'show', id: mine.id })}
                  />
                )),
              )}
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
      )}
    </div>
  )
}
