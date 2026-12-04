// Your own endpoints: adding one, its models, and removing it.
import { useState } from 'react'
import { PressButton } from '../../../../ui/button'
import { Choice, Keep, useConfirm } from '../../../../ui/controls'
import { Field } from '../../../../ui/field'
import { Line, Read, Section } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Text } from '../../../../ui/text'
import type { PageProps } from '../../backend'

export function Custom({ api }: PageProps) {
  const of = useResource(() => api.providers.custom())
  const confirm = useConfirm()
  const [formats] = useState(() => api.providers.formats())
  const [name, setName] = useState('')
  const [baseUrl, setBaseUrl] = useState('')
  const [format, setFormat] = useState(formats[0]?.id ?? '')
  const add = async () => {
    if (await of.run('Adding', () => void api.providers.saveCustom({ name: name.trim(), baseUrl: baseUrl.trim(), format }))) {
      setName('')
      setBaseUrl('')
    }
  }
  return (
    <>
      <Read of={of}>
        {list => (
          <Section title="Your own endpoints">
            {list.length === 0 && <Text tone="subtle">None yet.</Text>}
            {list.map(provider => (
              <div key={provider.id} style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
                <Line label={provider.name} hint={`${provider.baseUrl} · ${provider.formatLabel}`}>
                  <PressButton testId={`remove-custom-${provider.id}`} kind="quiet" onPress={() => confirm.ask({ title: `Remove ${provider.name}?`, detail: 'Its address, models and key are forgotten.', yes: 'Remove', go: () => void of.run('Removing', () => api.providers.removeCustom(provider.id)) })}>Remove</PressButton>
                </Line>
                {provider.models.map(model => (
                  <Line key={model.id} label={model.id} hint={`${model.contextWindow} tokens`}>
                    <PressButton testId={`remove-model-${model.id}`} kind="quiet" onPress={() => void of.run('Removing', () => api.providers.removeModel(provider.id, model.id))}>Remove</PressButton>
                  </Line>
                ))}
                <Keep testId={`add-model-${provider.id}`} label="Model's name" placeholder="Add a model" action="Add" onKeep={model => (model.trim() ? of.run('Adding', () => api.providers.addModel(provider.id, model.trim())) : false)} />
              </div>
            ))}
          </Section>
        )}
      </Read>
      <Section title="Add an endpoint" hint="A key can be saved for it afterwards.">
        <Field testId="custom-name" label="Name" value={name} placeholder="Name" onChange={setName} />
        <Field testId="custom-url" label="Address" value={baseUrl} placeholder="https://example.com/v1" onChange={setBaseUrl} />
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
          <Choice testId="format" options={formats} value={format} onPick={setFormat} />
        </div>
        <div style={{ display: 'flex', flexDirection: 'row' }}>
          <PressButton testId="custom-add" onPress={() => void add()}>Add endpoint</PressButton>
        </div>
      </Section>
      {confirm.box}
    </>
  )
}
