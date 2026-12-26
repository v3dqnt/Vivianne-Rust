// What the bot remembers, read from the account: about the person, and about their projects. Each can be taken back.
import { useState } from 'react'
import type { KnownFact, SuperbotCalls } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Choice, useConfirm } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Read } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { ago } from '../settings/pages/Devices'
import { Item, Section } from '../settings/List'

const PARTS = [{ id: 'life', label: 'You' }, { id: 'code', label: 'Projects' }] as const
const FROM = { said: 'You said', seen: 'From your apps', learned: 'Worked out' } as const
/** The most that is drawn at once: past this, searching is the way to it. */
const MOST = 200

/** The facts that have every word looked for, together under what they are about. */
export function grouped(facts: KnownFact[], query: string): [string, KnownFact[]][] {
  const wanted = query.trim().toLowerCase().split(/\s+/)
  const under = new Map<string, KnownFact[]>()
  for (const fact of facts.filter(one => wanted.every(word => `${one.about} ${one.text}`.toLowerCase().includes(word))).slice(0, MOST)) under.set(fact.about, [...(under.get(fact.about) ?? []), fact])
  return [...under]
}

export function Known({ calls }: { calls: SuperbotCalls }) {
  const [part, setPart] = useState<'life' | 'code'>('life')
  const [query, setQuery] = useState('')
  const of = useResource(() => calls.memory(part), part, undefined, 'superbot-memory')
  const confirm = useConfirm()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 20 }}>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 12 }}>
        <Choice testId="known" options={PARTS} value={part} onPick={setPart} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 200 }}><Field testId="known-search" label="Search what it remembers" placeholder="Search" value={query} onChange={setQuery} /></div>
      </div>
      <Read of={of}>
        {facts => {
          const groups = grouped(facts, query)
          if (!groups.length) return <Text tone="muted">{query.trim() ? 'Nothing it remembers has those words.' : part === 'life' ? 'Nothing yet. What you tell Superbot, here or on your phone, is kept here.' : 'Nothing yet. What it learns while working on your projects is kept here.'}</Text>
          return (
            <>
              {groups.map(([about, list]) => (
                <Section key={about} title={about}>
                  {list.map(fact => (
                    <Item key={fact.id} title={fact.text} detail={`${FROM[fact.from]}, ${ago(fact.at)}`} end={
                      <PressButton testId={`forget-${fact.id}`} kind="quiet" label={`Forget: ${fact.text}`} onPress={() => confirm.ask({ title: 'Forget this?', detail: `“${fact.text}” is forgotten on every device.`, yes: 'Forget', go: () => void of.run('Forgetting', () => calls.forget(part, fact.id)) })}>Forget</PressButton>
                    } />
                  ))}
                </Section>
              ))}
            </>
          )
        }}
      </Read>
      {confirm.box}
    </div>
  )
}
