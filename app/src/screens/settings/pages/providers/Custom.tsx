// Your own endpoints: adding one, its models, and removing it. The form to add one opens from a row: drawn always, it
// cost the page a few milliseconds a frame for something used once.
import { memo, useState } from 'react'
import { ProviderTile } from '../../../../ui/brand'
import { PressButton } from '../../../../ui/button'
import { Choice, Keep, useConfirm } from '../../../../ui/controls'
import { Field } from '../../../../ui/field'
import { Read } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Text } from '../../../../ui/text'
import type { PageProps } from '../../backend'
import { Labeled } from '../../Group'
import { Item, Pad, Section, TINT } from '../../List'

export const Custom = memo(function Custom({ api }: PageProps) {
  const of = useResource(() => api.providers.custom())
  const confirm = useConfirm()
  const [formats] = useState(() => api.providers.formats())
  const [name, setName] = useState('')
  const [baseUrl, setBaseUrl] = useState('')
  const [format, setFormat] = useState(formats[0]?.id ?? '')
  const [adding, setAdding] = useState(false)
  const add = async () => {
    if (await of.run('Adding', () => void api.providers.saveCustom({ name: name.trim(), baseUrl: baseUrl.trim(), format }))) {
      setName('')
      setBaseUrl('')
      setAdding(false)
    }
  }
  return (
    <>
      <Read of={of}>
        {list => (
          <Section title="Your own endpoints" note={list.length ? `${list.length} added` : 'Models from any address you add'}>
            {list.map(provider => (
              <div key={provider.id} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
                <Item mark={<ProviderTile id={provider.id} name={provider.name} size={28} />} title={provider.name} detail={`${provider.baseUrl} · ${provider.formatLabel}`} end={
                  <PressButton testId={`remove-custom-${provider.id}`} kind="quiet" onPress={() => confirm.ask({ title: `Remove ${provider.name}?`, detail: 'Its address, models and key are forgotten.', yes: 'Remove', go: () => void of.run('Removing', () => api.providers.removeCustom(provider.id)) })}>Remove</PressButton>
                } />
                <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, paddingLeft: 40 }}>
                  {provider.models.map(model => (
                    <Item key={model.id} title={model.id} detail={`${model.contextWindow} tokens`} end={
                      <PressButton testId={`remove-model-${model.id}`} kind="quiet" onPress={() => void of.run('Removing', () => api.providers.removeModel(provider.id, model.id))}>Remove</PressButton>
                    } />
                  ))}
                  <Pad>
                    <Keep testId={`add-model-${provider.id}`} label="Model's name" placeholder="Add a model" action="Add" onKeep={model => (model.trim() ? of.run('Adding', () => api.providers.addModel(provider.id, model.trim())) : false)} />
                  </Pad>
                </div>
              </div>
            ))}
            {!adding && <Item icon="network" color={TINT.grey} title={list.length ? 'Add another' : 'None yet'} detail="Any OpenAI-style address works" end={
              <PressButton testId="custom-open" onPress={() => setAdding(true)}>Add an endpoint</PressButton>
            } />}
          </Section>
        )}
      </Read>
      {adding && <Section title="Add an endpoint" note="Save its key afterwards">
        <Pad>
          <div style={{ display: 'flex', flexDirection: 'row', gap: 12, flexShrink: 0 }}>
            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
              <Labeled label="Name">
                <Field testId="custom-name" label="Name" value={name} placeholder="My endpoint" onChange={setName} />
              </Labeled>
            </div>
            <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 2, flexBasis: 0, minWidth: 0 }}>
              <Labeled label="Address" hint="Include the version at the end.">
                <Field testId="custom-url" label="Address" value={baseUrl} placeholder="https://example.com/v1" onChange={setBaseUrl} />
              </Labeled>
            </div>
          </div>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, flexShrink: 0 }}>
            <Text size="xs" tone="muted">Speaks</Text>
            <Choice testId="format" options={formats} value={format} onPick={setFormat} />
            <div style={{ display: 'flex', flexGrow: 1 }} />
            <PressButton testId="custom-cancel" kind="quiet" onPress={() => setAdding(false)}>Cancel</PressButton>
            <PressButton testId="custom-add" kind="primary" onPress={() => void add()}>Add endpoint</PressButton>
          </div>
        </Pad>
      </Section>}
      {confirm.box}
    </>
  )
})
