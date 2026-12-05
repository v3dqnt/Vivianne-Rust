// Memory: what is remembered of this project, its pages, search, tidying and erasing, and the search engine.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Keep, Switch, useConfirm } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import type { PageProps } from '../backend'
import { Engines } from './MemoryEngines'
import { Group } from '../Group'

const SWITCHES = [['remember', 'Remember conversations'], ['tidy', 'Tidy up by itself'], ['extract', 'Pick out facts'], ['refuseSecrets', 'Refuse to keep secrets']] as const

export function MemoryPage(props: PageProps) {
  const { api, folder } = props
  const of = useResource(() => api.memory.facts(folder), folder)
  const confirm = useConfirm()
  const [hits, setHits] = useState<{ text: string; date: string }[] | null>(null)
  return (
    <>
      <Read of={of}>
        {facts => (
          <>
            <Group title="This project" hint={`${facts.entries} entries, ${facts.tokens} tokens, ${facts.megabytes} MB`}>
              {SWITCHES.map(([which, label]) => (
                <Line key={which} label={label}>
                  <Switch testId={`memory-${which}`} label={label} on={facts[which]} onChange={on => void of.run('Saving', () => api.memory.setSwitch(folder, which, on))} />
                </Line>
              ))}
              <Line label="Upkeep">
                <PressButton testId="tidy-now" onPress={() => void of.run('Tidying', () => api.memory.tidy(folder))}>Tidy up now</PressButton>
                <PressButton testId="erase" kind="danger" onPress={() => confirm.ask({ title: 'Erase this project’s memory?', detail: 'Everything remembered about it is deleted. This cannot be undone.', yes: 'Erase', go: () => void of.run('Erasing', () => api.memory.erase(folder)) })}>Erase</PressButton>
              </Line>
            </Group>
            <Group title="Project pages" hint="Each answers one question, kept up to date.">
              {facts.pages.map((page, index) => (
                <Line key={page.name} label={page.name} hint={page.question}>
                  <PressButton testId={`remove-page-${index}`} kind="quiet" onPress={() => void of.run('Saving', async () => void (await api.memory.savePages(folder, facts.pages.filter((_, at) => at !== index))))}>Remove</PressButton>
                </Line>
              ))}
              <Keep testId="page-add" width={360} label="New page" placeholder="Name :: question" action="Add" onKeep={text => of.run('Saving', async () => {
                const [name, question] = text.split('::').map(part => part.trim())
                if (!name || !question) throw new Error('Write the name, then ::, then the question.')
                await api.memory.savePages(folder, [...facts.pages, { name, question }])
              })} />
            </Group>
            <Group title="Search">
              <Keep testId="memory-search" width={360} label="Search the memory" placeholder="Search the memory" action="Search" onKeep={query => void of.run('Searching', async () => setHits(await api.memory.search(folder, query.trim())))} />
              {hits?.length === 0 && <Text tone="subtle">Nothing found.</Text>}
              {hits?.map((hit, at) => <Text key={at}>{`${hit.date} ${hit.text}`}</Text>)}
            </Group>
          </>
        )}
      </Read>
      <Engines {...props} />
      {confirm.box}
    </>
  )
}
