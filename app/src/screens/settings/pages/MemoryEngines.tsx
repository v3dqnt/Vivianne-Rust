// What searches the memory, and a Hindsight server when one is used.
import { useState } from 'react'
import type { Engine, Hindsight } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Choice, Switch } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Line, Read, Section } from '../../../ui/page'
import { useResource, type Resource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import type { PageProps } from '../backend'

function SearchEngine({ api, engine, of }: { api: PageProps['api']; engine: Engine; of: Resource<Engine> }) {
  const [form, setForm] = useState(engine)
  return (
    <Section title="Search engine">
      <Line label="Where it runs">
        <Choice testId="prefer" options={['local', 'cloud'] as const} value={form.prefer} onPick={prefer => setForm({ ...form, prefer })} />
      </Line>
      {form.prefer === 'cloud' && (
        <>
          <Line label="Provider">
            <Choice testId="engine-provider" options={engine.providers} value={form.provider} onPick={provider => setForm({ ...form, provider })} />
          </Line>
          <Field testId="engine-model" label="Embedding model" placeholder="Embedding model" value={form.model} onChange={model => setForm({ ...form, model })} />
        </>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
        <PressButton testId="engine-save" onPress={() => void of.run('Saving', () => api.memory.saveEngine(form.prefer, form.provider, form.model.trim()))}>Save</PressButton>
        <PressButton testId="engine-test" kind="quiet" onPress={() => void of.run('Testing', () => api.memory.testEngine())}>Test</PressButton>
      </div>
    </Section>
  )
}

function Server({ api, saved, of }: { api: PageProps['api']; saved: Hindsight; of: Resource<Hindsight> }) {
  const [form, setForm] = useState(saved)
  const save = (key: string) => of.run('Saving', async () => void (await api.memory.saveHindsight(form, key)))
  return (
    <Section title="Hindsight server">
      <Line label="Use it">
        <Switch testId="hindsight-on" label="Hindsight" on={form.enabled} onChange={enabled => setForm({ ...form, enabled })} />
      </Line>
      <Line label="Keep conversations there">
        <Switch testId="hindsight-retain" label="Keep" on={form.retain} onChange={retain => setForm({ ...form, retain })} />
      </Line>
      <Field testId="hindsight-url" label="Address" placeholder="Address" value={form.url} onChange={url => setForm({ ...form, url })} />
      <Field testId="hindsight-bank" label="Bank" placeholder="Bank" value={form.bank} onChange={bank => setForm({ ...form, bank })} />
      <Line label="Key" hint={saved.hasKey ? 'A key is saved.' : 'No key saved.'}>
        <Secret testId="hindsight-key" label="New key" action="Save with key" onKeep={save} />
      </Line>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
        <PressButton testId="hindsight-save" onPress={() => void save('')}>Save</PressButton>
        <PressButton testId="hindsight-test" kind="quiet" onPress={() => void of.run('Testing', () => api.memory.testHindsight(form))}>Test</PressButton>
      </div>
    </Section>
  )
}

export function Engines({ api }: PageProps) {
  const engine = useResource(() => api.memory.engine())
  const server = useResource(() => api.memory.hindsight())
  return (
    <>
      <Read of={engine}>{found => <SearchEngine api={api} engine={found} of={engine} />}</Read>
      <Read of={server}>{found => <Server api={api} saved={found} of={server} />}</Read>
    </>
  )
}
