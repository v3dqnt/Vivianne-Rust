// What searches the memory, and a Hindsight server when one is used.
import { useState } from 'react'
import type { Engine, Hindsight } from '../../../bridge'
import { PressButton } from '../../../ui/button'
import { Choice, Switch } from '../../../ui/controls'
import { Field } from '../../../ui/field'
import { Line, Read } from '../../../ui/page'
import { useResource, type Resource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import type { PageProps } from '../backend'
import { Actions, Group, Labeled, Stack } from '../Group'

function SearchEngine({ api, engine, of }: { api: PageProps['api']; engine: Engine; of: Resource<Engine> }) {
  const [form, setForm] = useState(engine)
  return (
    <Group title="Search engine" hint="How memory is found again.">
      <Line label="Where it runs" hint="Local stays on your computer.">
        <Choice testId="prefer" options={['local', 'cloud'] as const} value={form.prefer} onPick={prefer => setForm({ ...form, prefer })} />
      </Line>
      {form.prefer === 'cloud' && (
        <>
          <Line label="Provider" hint="Which cloud service searches memory.">
            <Choice testId="engine-provider" options={engine.providers} value={form.provider} onPick={provider => setForm({ ...form, provider })} />
          </Line>
          <Labeled label="Embedding model" hint="The model used to index memory.">
            <Field testId="engine-model" label="Embedding model" placeholder="text-embedding-3-small" value={form.model} onChange={model => setForm({ ...form, model })} />
          </Labeled>
        </>
      )}
      <Actions>
        <PressButton testId="engine-test" kind="quiet" onPress={() => void of.run('Testing', () => api.memory.testEngine())}>Test</PressButton>
        <PressButton testId="engine-save" kind="primary" onPress={() => void of.run('Saving', () => api.memory.saveEngine(form.prefer, form.provider, form.model.trim()))}>Save</PressButton>
      </Actions>
    </Group>
  )
}

function Server({ api, saved, of }: { api: PageProps['api']; saved: Hindsight; of: Resource<Hindsight> }) {
  const [form, setForm] = useState(saved)
  const save = (key: string) => of.run('Saving', async () => void (await api.memory.saveHindsight(form, key)))
  return (
    <Group title="Hindsight server" hint="An optional outside memory server.">
      <Line label="Use it" hint="Turn on to use this server.">
        <Switch testId="hindsight-on" label="Hindsight" on={form.enabled} onChange={enabled => setForm({ ...form, enabled })} />
      </Line>
      <Line label="Keep conversations there" hint="Sends conversations to the server.">
        <Switch testId="hindsight-retain" label="Keep" on={form.retain} onChange={retain => setForm({ ...form, retain })} />
      </Line>
      <Stack>
        <Labeled label="Address" hint="Where the server runs.">
          <Field testId="hindsight-url" label="Address" placeholder="http://localhost:8888" value={form.url} onChange={url => setForm({ ...form, url })} />
        </Labeled>
        <Labeled label="Bank" hint="Which of the server's memories to use.">
          <Field testId="hindsight-bank" label="Bank" placeholder="default" value={form.bank} onChange={bank => setForm({ ...form, bank })} />
        </Labeled>
      </Stack>
      <Line label="Key" hint={saved.hasKey ? 'A key is saved.' : 'No key saved.'}>
        <Secret testId="hindsight-key" label="New key" action="Save with key" onKeep={save} />
      </Line>
      <Actions>
        <PressButton testId="hindsight-test" kind="quiet" onPress={() => void of.run('Testing', () => api.memory.testHindsight(form))}>Test</PressButton>
        <PressButton testId="hindsight-save" kind="primary" onPress={() => void save('')}>Save</PressButton>
      </Actions>
    </Group>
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
