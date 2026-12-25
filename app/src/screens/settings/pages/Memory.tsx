// Memory: whether this project remembers, looking through what is kept, forgetting one thing, and erasing.
import { useState } from 'react'
import type { MemoryAmount, MemoryHit } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Keep, Switch, useConfirm } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Group } from '../Group'

const SWITCHES = [['remember', 'Remember', 'Keeps what you say for later conversations.'], ['extract', 'Pick out facts', 'A small model call now and then finds facts in past conversations.']] as const
const FROM = { said: 'You said', read: 'Read somewhere', guessed: 'A guess', conversation: 'Conversation' } as const

const held = ({ facts, notes, megabytes }: MemoryAmount) => `${facts} facts, ${notes} conversations, ${megabytes.toFixed(1)} MB`

export function MemoryPage({ api, folder }: PageProps) {
  const of = useResource(() => api.memory.facts(folder), folder)
  const confirm = useConfirm()
  const [hits, setHits] = useState<MemoryHit[] | null>(null)
  const erase = (whose: 'you' | 'project', title: string, detail: string) =>
    confirm.ask({ title, detail, yes: 'Erase', go: () => void of.run('Erasing', async () => { await api.memory.erase(folder, whose); setHits(null) }) })
  return (
    <>
      <Read of={of}>
        {facts => (
          <>
            <Group title="This project" hint="Memory is on or off for each project.">
              {SWITCHES.map(([which, label, hint]) => (
                <Line key={which} label={label} hint={hint}>
                  <Switch testId={`memory-${which}`} label={label} on={facts[which]} onChange={on => void of.run('Saving', () => api.memory.setSwitch(folder, which, on))} />
                </Line>
              ))}
            </Group>
            <Group title="What is kept" hint="Everything stays on this computer.">
              <Line label="About you" hint={`${held(facts.you)}. Shared by all your projects.`}>
                <PressButton testId="erase-you" kind="danger" onPress={() => erase('you', 'Erase what is known about you?', 'You, the people you know and your preferences are forgotten in every project. This cannot be undone.')}>Erase</PressButton>
              </Line>
              <Line label="About this project" hint={held(facts.project)}>
                <PressButton testId="erase" kind="danger" onPress={() => erase('project', 'Erase this project’s memory?', 'Everything remembered about it is deleted. This cannot be undone.')}>Erase</PressButton>
              </Line>
            </Group>
            <Group title="Search" hint="Looks through both. Search for nothing to see the newest.">
              <Keep testId="memory-search" width={360} label="Search the memory" placeholder="Search the memory" action="Search" onKeep={query => void of.run('Searching', async () => setHits(await api.memory.search(folder, query.trim())))} />
              {hits?.length === 0 && <Text tone="subtle">Nothing found.</Text>}
              {hits?.map((hit, at) => (
                <Line key={hit.id} label={hit.text} hint={`${FROM[hit.from]}, ${hit.date}`}>
                  <PressButton testId={`forget-${at}`} kind="quiet" onPress={() => void of.run('Forgetting', async () => { await api.memory.forget(folder, hit.id); setHits(hits.filter(other => other.id !== hit.id)) })}>Forget</PressButton>
                </Line>
              ))}
            </Group>
          </>
        )}
      </Read>
      {confirm.box}
    </>
  )
}
