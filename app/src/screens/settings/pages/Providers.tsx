// Providers: cloud providers and their keys, your own endpoints, which model does which job, and the coding agents.
import { useState } from 'react'
import { PressButton } from '../../../ui/button'
import { useConfirm } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import type { PageProps } from '../backend'
import { Agents } from './providers/Agents'
import { Custom } from './providers/Custom'
import { KeyPoolBox } from './providers/KeyPool'
import { Routing } from './providers/Routing'
import { Group } from '../Group'

export function ProvidersPage(props: PageProps) {
  const { api } = props
  const of = useResource(() => api.providers.page())
  const confirm = useConfirm()
  const [keysOf, setKeysOf] = useState<{ id: string; name: string } | null>(null)
  return (
    <>
      <Read of={of}>
        {page => (
          <Group title="Cloud providers">
            {page.cloud.map(provider => (
              <Line key={provider.id} label={provider.name} hint={provider.connected ? provider.sourceLabel : 'Not connected'}>
                <Secret testId={`key-${provider.id}`} label={`${provider.name} key`} action={provider.saved ? 'Replace' : 'Save'} onKeep={key => of.run('Saving the key', () => api.providers.saveKey(provider.id, key))} />
                {provider.saved && <PressButton testId={`keys-${provider.id}`} kind="quiet" onPress={() => setKeysOf(provider)}>More keys</PressButton>}
                {provider.saved && (
                  <PressButton testId={`remove-key-${provider.id}`} kind="quiet" onPress={() => confirm.ask({ title: `Remove the ${provider.name} key?`, detail: 'It is deleted from this computer.', yes: 'Remove the key', go: () => void of.run('Removing', () => api.providers.deleteKey(provider.id)) })}>Remove</PressButton>
                )}
              </Line>
            ))}
          </Group>
        )}
      </Read>
      <Custom {...props} />
      <Routing {...props} />
      <Agents {...props} />
      {keysOf && <KeyPoolBox api={api} provider={keysOf.id} name={keysOf.name} onClose={() => setKeysOf(null)} />}
      {confirm.box}
    </>
  )
}
