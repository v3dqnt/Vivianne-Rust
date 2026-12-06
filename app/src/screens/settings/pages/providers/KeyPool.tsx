// A provider's other keys: which are resting, the order they are used in, adding and removing. Read only when opened.
import { useState } from 'react'
import { PressButton } from '../../../../ui/button'
import { Choice } from '../../../../ui/controls'
import { Box, BoxButtons } from '../../../../ui/dialog'
import { Field } from '../../../../ui/field'
import { Line, Read } from '../../../../ui/page'
import { useResource } from '../../../../ui/resource'
import { Secret } from '../../../../ui/secret'
import { Text } from '../../../../ui/text'
import type { PageProps } from '../../backend'

export function KeyPoolBox({ api, provider, name, onClose }: { api: PageProps['api']; provider: string; name: string; onClose: () => void }) {
  const of = useResource(() => api.providers.keyPool(provider), provider)
  const [label, setLabel] = useState('')
  return (
    <Box testId="key-pool" width={560} title={`${name} keys`} onClose={onClose}>
      <Read of={of}>
        {pool => (
          <>
            {pool.keys.map(key => (
              <Line key={key.id} label={key.label} hint={key.status}>
                {!key.primary && <PressButton testId={`remove-extra-${key.id}`} kind="quiet" onPress={() => void of.run('Removing', () => api.providers.removeExtraKey(provider, key.id))}>Remove</PressButton>}
              </Line>
            ))}
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4 }}>
              <Choice testId="order" options={pool.strategies} value={pool.strategy} onPick={order => void of.run('Saving', () => api.providers.setKeyOrder(provider, order))} />
            </div>
            <Text size="xs" tone="subtle">Sets which key is used first.</Text>
            <Field testId="extra-label" label="Name for another key" placeholder="Name for another key" value={label} onChange={setLabel} />
            <Text size="xs" tone="subtle">A name to tell keys apart.</Text>
            <Secret testId="extra-key" label="Another key" action="Add" onKeep={key => of.run('Adding', async () => {
              await api.providers.addExtraKey(provider, label.trim(), key)
              setLabel('')
            })} />
            <Text size="xs" tone="subtle">Adds a spare key for this provider.</Text>
          </>
        )}
      </Read>
      <Text size="xs" tone="subtle">Stop all resting lets paused keys work again.</Text>
      <BoxButtons>
        <PressButton testId="reset-cooldowns" kind="quiet" onPress={() => void of.run('Resetting', () => api.providers.resetCooldowns(provider))}>Stop all resting</PressButton>
        <PressButton testId="key-pool-close" onPress={onClose}>Close</PressButton>
      </BoxButtons>
    </Box>
  )
}
