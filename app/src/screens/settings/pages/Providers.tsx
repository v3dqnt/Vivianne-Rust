// Providers: cloud providers and their keys, your own endpoints, which model does which job, and the coding agents.
// The page follows what you have: the providers you connected lead as cards in their brand's colours, the rest wait in
// a grid of their marks, and picking one opens its key field right under the grid.
import { memo, useCallback, useState } from 'react'
import { Button } from '@gpuix/react'
import { ProviderTile } from '../../../ui/brand'
import { PressButton } from '../../../ui/button'
import { useConfirm } from '../../../ui/controls'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Secret } from '../../../ui/secret'
import { Text } from '../../../ui/text'
import { radius, useLook } from '../../../ui/theme'
import type { PageProps } from '../backend'
import { Lists, Section } from '../List'
import { Agents } from './providers/Agents'
import { Custom } from './providers/Custom'
import { KeyPoolBox } from './providers/KeyPool'
import { Media } from './providers/Media'
import { Routing } from './providers/Routing'

type Cloud = { id: string; name: string; connected: boolean; saved: boolean; sourceLabel: string }

/** The connected providers' marks, overlapping, and how many of how many are connected. */
const Summary = memo(function Summary({ cloud }: { cloud: Cloud[] }) {
  const { colors, scale } = useLook()
  const on = cloud.filter(provider => provider.connected)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 16, flexShrink: 0, padding: 20, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      {on.length > 0 && (
        // Placed, not pulled back with a negative margin: each mark sits 30 to the right of the one before.
        <div style={{ display: 'flex', position: 'relative', flexShrink: 0, height: 44, width: 44 + (Math.min(on.length, 5) - 1) * 30 }}>
          {on.slice(0, 5).map((provider, at) => (
            <div key={provider.id} style={{ display: 'flex', position: 'absolute', top: 0, left: at * 30, padding: 3, borderRadius: 12, backgroundColor: colors.surface1 }}>
              <ProviderTile id={provider.id} name={provider.name} size={38} />
            </div>
          ))}
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
        <text style={{ color: colors.ink, fontSize: 20 * scale, fontWeight: 500 }}>{on.length ? `${on.length} of ${cloud.length} connected` : 'No provider connected yet'}</text>
        <Text size="sm" tone="subtle">{on.length ? on.map(provider => provider.name).join(', ') : 'Pick one below and paste its key to start.'}</Text>
      </div>
    </div>
  )
})

/** A connected provider: its mark large, where its key comes from, and what can be done with it. */
function Card({ provider, wide, onReplace, onMore, onRemove }: { provider: Cloud; wide: boolean; onReplace: () => void; onMore: () => void; onRemove: () => void }) {
  const { colors } = useLook()
  return (
    <div testId={`provider-card-${provider.id}`} style={{ display: 'flex', flexDirection: 'column', gap: 14, flexShrink: 0, width: wide ? '100%' : '48.9%', minWidth: 0, padding: 16, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
        <ProviderTile id={provider.id} name={provider.name} size={44} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
          <Text weight={600}>{provider.name}</Text>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
            <div style={{ display: 'flex', width: 7, height: 7, borderRadius: 4, backgroundColor: colors.success }} />
            <Text size="xs" tone="subtle">{provider.sourceLabel || 'Connected'}</Text>
          </div>
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 6 }}>
        <PressButton testId={`replace-${provider.id}`} onPress={onReplace}>{provider.saved ? 'Replace key' : 'Save a key'}</PressButton>
        {provider.saved && <PressButton testId={`keys-${provider.id}`} kind="quiet" onPress={onMore}>More keys</PressButton>}
        {provider.saved && <PressButton testId={`remove-key-${provider.id}`} kind="quiet" onPress={onRemove}>Remove</PressButton>}
      </div>
    </div>
  )
}

/** One provider waiting in the grid: its mark and name, picked by pressing. The button lies over the mark and is
 * empty: a drawn mark under the pointer takes the press for itself, so it is never inside what is pressed. */
function PickView({ provider, picked, onPick }: { provider: Cloud; picked: boolean; onPick: (id: string) => void }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', position: 'relative', gap: 8, width: '19.3%', minWidth: 0, paddingTop: 14, paddingBottom: 12, paddingLeft: 6, paddingRight: 6, borderRadius: radius.surface, backgroundColor: picked ? colors.surface3 : 'transparent', hover: { backgroundColor: picked ? colors.surface3 : colors.surface2 } }}>
      <ProviderTile id={provider.id} name={provider.name} size={36} />
      <text style={{ width: '100%', textAlign: 'center', color: picked ? colors.ink : colors.inkMuted, fontSize: 12, fontWeight: picked ? 600 : 400 }}>{provider.name}</text>
      <Button
        testId={`provider-${provider.id}`}
        aria-label={provider.name}
        aria-selected={picked}
        onClick={() => onPick(provider.id)}
        style={{ display: 'flex', position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: radius.surface, cursor: 'pointer', hover: { backgroundColor: `${colors.ink}0d` }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      />
    </div>
  )
}
/** Memoized with a stable `onPick`, so picking one provider redraws the two whose state changed, not the whole grid. */
const Pick = memo(PickView)

export function ProvidersPage(props: PageProps) {
  const { api } = props
  const { colors } = useLook()
  const of = useResource(() => api.providers.page())
  const confirm = useConfirm()
  const [keysOf, setKeysOf] = useState<{ id: string; name: string } | null>(null)
  const [picked, setPicked] = useState<string | null>(null)
  const onPick = useCallback((id: string) => setPicked(current => (current === id ? null : id)), [])
  return (
    <Lists>
      <Read of={of}>
        {page => {
          const on = page.cloud.filter(provider => provider.connected)
          const off = page.cloud.filter(provider => !provider.connected)
          const chosen = page.cloud.find(provider => provider.id === picked)
          const keyFor = chosen && (
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexWrap: 'wrap', gap: 12, flexShrink: 0, margin: 4, padding: 14, borderRadius: radius.surface, backgroundColor: colors.surface2 }}>
              <ProviderTile id={chosen.id} name={chosen.name} size={32} />
              <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 1 }}>
                <Text weight={600}>{`${chosen.saved ? 'Replace' : 'Add'} your ${chosen.name} key`}</Text>
                <Text size="xs" tone="subtle">Kept on this computer, never shown in chat.</Text>
              </div>
              <Secret testId={`key-${chosen.id}`} label={`${chosen.name} key`} action={chosen.saved ? 'Replace' : 'Save'} onKeep={key => of.run('Saving the key', async () => {
                await api.providers.saveKey(chosen.id, key)
                setPicked(null)
              })} />
            </div>
          )
          return (
            <Lists>
              <Summary cloud={page.cloud} />
              {on.length > 0 && (
                <div style={{ display: 'flex', flexDirection: 'column', gap: 8, flexShrink: 0 }}>
                  <div style={{ display: 'flex', paddingLeft: 16 }}><Text size="xs" tone="subtle" weight={600}>Connected</Text></div>
                  <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', justifyContent: 'space-between', gap: 12, flexShrink: 0 }}>
                    {on.map((provider, at) => (
                      <Card key={provider.id} provider={provider} wide={on.length % 2 === 1 && at === on.length - 1} onReplace={() => setPicked(picked === provider.id ? null : provider.id)} onMore={() => setKeysOf(provider)} onRemove={() => confirm.ask({ title: `Remove the ${provider.name} key?`, detail: 'It is deleted from this computer.', yes: 'Remove the key', go: () => void of.run('Removing', () => api.providers.deleteKey(provider.id)) })} />
                    ))}
                  </div>
                  {chosen?.connected && keyFor}
                </div>
              )}
              {off.length > 0 && (
                <Section title={on.length ? 'Add another' : 'Choose a provider'} note={`${off.length} available`}>
                  <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4, flexShrink: 0 }}>
                    {off.map(provider => <Pick key={provider.id} provider={provider} picked={picked === provider.id} onPick={onPick} />)}
                  </div>
                  {chosen && !chosen.connected && keyFor}
                </Section>
              )}
            </Lists>
          )
        }}
      </Read>
      <Custom {...props} />
      <Media {...props} />
      <Routing {...props} />
      <Agents {...props} />
      {keysOf && <KeyPoolBox api={api} provider={keysOf.id} name={keysOf.name} onClose={() => setKeysOf(null)} />}
      {confirm.box}
    </Lists>
  )
}
