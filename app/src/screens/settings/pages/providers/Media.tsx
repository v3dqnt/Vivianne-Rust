// The media services: fal.ai and Higgsfield make images, video and speech for the agent's generate_media tool. They
// are not chat providers, so they sit apart: a key box for each service, then the model picked for each kind. A kind
// with no model is off; with none at all the agent is not given the tool.
import { memo, useState } from 'react'
import type { MediaKind, MediaPick } from '../../../../bridge/types/providers'
import { PressButton } from '../../../../ui/button'
import { Choice } from '../../../../ui/controls'
import { Field } from '../../../../ui/field'
import { Read } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Secret } from '../../../../ui/secret'
import type { PageProps } from '../../backend'
import { Item, Section, TINT } from '../../List'

const KINDS: { kind: MediaKind; title: string; example: string }[] = [
  { kind: 'image', title: 'Image model', example: 'fal-ai/flux/schnell' },
  { kind: 'video', title: 'Video model', example: 'fal-ai/veo3.1/fast' },
  { kind: 'audio', title: 'Speech model', example: 'xai/tts/v1' },
]

function KindRow({ kind, title, example, pick, onSave }: { kind: MediaKind; title: string; example: string; pick: MediaPick | null; onSave: (service: string, model: string) => void }) {
  const [service, setService] = useState<'fal' | 'higgsfield'>(pick?.service ?? 'fal')
  const [model, setModel] = useState(pick?.model ?? '')
  const changed = model.trim() !== (pick?.model ?? '') || (pick !== null && service !== pick.service)
  return (
    <Item
      icon="frame"
      color={pick ? TINT.green : TINT.grey}
      title={title}
      detail={pick ? `${pick.service === 'fal' ? 'fal.ai' : 'Higgsfield'} · ${pick.model}` : 'Off: no model chosen'}
      end={
        <>
          <Choice testId={`media-service-${kind}`} options={[{ id: 'fal', label: 'fal.ai' }, { id: 'higgsfield', label: 'Higgsfield' }] as const} value={service} onPick={setService} />
          <div style={{ display: 'flex', width: 190, maxWidth: 190, minWidth: 0, flexShrink: 0, overflow: 'hidden' }}>
            <Field testId={`media-model-${kind}`} label={`${title} id`} value={model} onChange={setModel} placeholder={`e.g. ${example}`} onSubmit={() => changed && onSave(service, model)} />
          </div>
          {changed && <PressButton testId={`media-save-${kind}`} onPress={() => onSave(service, model)}>Save</PressButton>}
          {pick && !changed && <PressButton testId={`media-off-${kind}`} kind="quiet" onPress={() => { setModel(''); onSave(service, '') }}>Turn off</PressButton>}
        </>
      }
    />
  )
}

export const Media = memo(function Media({ api }: PageProps) {
  const of = useResource(async () => ({ services: await api.providers.media(), picks: await api.providers.mediaPicks() }))
  return (
    <Read of={of}>
      {({ services, picks }) => (
        <Section title="Media" note="Images, video and speech the agent can make. Off until you choose a model.">
          {services.map(service => (
            <Item
              key={service.id}
              icon="frame"
              color={service.saved || service.fromEnv ? TINT.green : TINT.grey}
              title={service.name}
              detail={`${service.makes} · ${service.saved ? 'Key saved' : service.fromEnv ? 'Key from the environment' : service.keyHint}`}
              end={
                <>
                  {service.saved && <PressButton testId={`media-remove-${service.id}`} kind="quiet" onPress={() => void of.run('Removing', () => api.providers.deleteMediaKey(service.id))}>Remove</PressButton>}
                  <Secret testId={`media-key-${service.id}`} label={`${service.name} key`} action="Save" onKeep={key => of.run('Saving', () => api.providers.saveMediaKey(service.id, key))} />
                </>
              }
            />
          ))}
          {KINDS.map(k => (
            <KindRow key={k.kind} {...k} pick={picks[k.kind]} onSave={(service, model) => void of.run('Saving', () => api.providers.setMediaPick(k.kind, service, model))} />
          ))}
        </Section>
      )}
    </Read>
  )
})
