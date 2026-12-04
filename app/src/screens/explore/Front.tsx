// The directory of projects, and the ones you are in or asked to join.
import { useState } from 'react'
import { PressButton, Row } from '../../ui/button'
import { Choice, Keep } from '../../ui/controls'
import { Line, Section } from '../../ui/page'
import { Text } from '../../ui/text'
import type { Shared } from './Explore'

export function Front({ shared }: { shared: Shared }) {
  const { page, run, act } = shared
  const front = page.front
  const [category, setCategory] = useState(front.category)
  return (
    <>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 4, flexShrink: 0 }}>
        <Choice testId="front" value={front.tab} onPick={tab => run({ call: 'front', front: tab })} options={[{ id: 'discover', label: 'Discover' }, { id: 'yours', label: 'Yours' }] as const} />
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <PressButton testId="new-project" onPress={() => run({ call: 'newProject' })}>New project</PressButton>
      </div>
      {front.tab === 'discover' ? (
        <>
          <Keep testId="project-search" width={420} label="Search projects" placeholder="Search projects" initial={front.search} action="Search" onKeep={text => run({ call: 'search', text: text.trim(), category })} />
          <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4, flexShrink: 0 }}>
            <Choice testId="category" options={[{ id: '', label: 'All' }, ...front.categories.map(id => ({ id, label: id }))]} value={category} onPick={picked => {
              setCategory(picked)
              run({ call: 'search', text: front.search, category: picked })
            }} />
          </div>
          {front.listings.length === 0 && <Text tone="subtle">{front.looking ? 'Looking…' : 'No projects found.'}</Text>}
          <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
            {front.listings.map(card => (
              <Row key={card.id} testId={`project-${card.id}`} label={card.name} onPress={() => run({ call: 'show', id: card.id })}>
                <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 6, paddingBottom: 6 }}>
                  <Text weight={600} oneLine>{card.name}</Text>
                  <Text size="xs" tone="muted" oneLine>{card.summary}</Text>
                </div>
                <Text size="xs" tone="subtle">{card.chips.map(chip => chip.text).join(' · ')}</Text>
              </Row>
            ))}
          </div>
          {front.more && (
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId="more" onPress={() => run({ call: 'more' })}>More</PressButton>
            </div>
          )}
        </>
      ) : (
        <>
          <Section title="Your projects">
            {front.yours.length === 0 && <Text tone="subtle">None yet.</Text>}
            {front.yours.map(mine => (
              <Line key={mine.id} label={mine.name} hint={mine.chips.map(chip => chip.text).join(' · ')}>
                {mine.accept && <PressButton testId={`accept-${mine.id}`} onPress={() => act(mine.accept!.action)}>{mine.accept.label}</PressButton>}
                <PressButton testId={`show-${mine.id}`} kind="quiet" onPress={() => run({ call: 'show', id: mine.id })}>Open</PressButton>
              </Line>
            ))}
          </Section>
          {front.requests.length > 0 && (
            <Section title="Asked to join">
              {front.requests.map((request, at) => (
                <Line key={at} label={request.name}>
                  <PressButton testId={`withdraw-${at}`} onPress={() => act(request.withdraw.action)}>{request.withdraw.label}</PressButton>
                </Line>
              ))}
            </Section>
          )}
        </>
      )}
    </>
  )
}
