// The media services: fal.ai and Higgsfield make images, video and speech for the agent's generate_media tool. They
// are not chat providers, so they sit apart, each with its key box.
import { memo } from 'react'
import { PressButton } from '../../../../ui/button'
import { Read } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Secret } from '../../../../ui/secret'
import type { PageProps } from '../../backend'
import { Item, Section, TINT } from '../../List'

export const Media = memo(function Media({ api }: PageProps) {
  const of = useResource(() => api.providers.media())
  return (
    <Read of={of}>
      {services => (
        <Section title="Media" note="Images, video and speech the agent can make">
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
        </Section>
      )}
    </Read>
  )
})
