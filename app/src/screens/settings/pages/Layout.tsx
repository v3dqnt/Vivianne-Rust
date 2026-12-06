// Which side the sidebar is on, shown as two small windows, and the keyboard shortcuts, grouped, each drawn as its keys.
import { memo, useState } from 'react'
import { PressButton } from '../../../ui/button'
import { Keep } from '../../../ui/controls'
import { Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import { Text } from '../../../ui/text'
import { radius, useLook } from '../../../ui/theme'
import type { PageProps } from '../backend'
import { Item, Lists, Pad, Section } from '../List'
import { MiniWindow, PictureChoice } from '../Pictures'

/** What `Mod` is on this computer. */
const MOD = process.platform === 'darwin' ? '⌘' : 'Ctrl'

/** The sides the sidebar can be on, in the order they are shown. */
const SIDES = ['left', 'right'] as const

/** A shortcut drawn as its keys, each on a cap. */
const Keys = memo(function Keys({ keys }: { keys: string }) {
  const { colors } = useLook()
  if (!keys) return <Text size="xs" tone="subtle">None</Text>
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
      {keys.split('+').map((key, at) => (
        <div key={at} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', minWidth: 24, height: 24, paddingLeft: 7, paddingRight: 7, borderRadius: radius.tab, backgroundColor: colors.surface2 }}>
          <Text size="xs" weight={600}>{key === 'Mod' ? MOD : key.length === 1 ? key.toUpperCase() : key}</Text>
        </div>
      ))}
    </div>
  )
})

export function LayoutPage({ api }: PageProps) {
  const of = useResource(() => api.settings.layout())
  const [editing, setEditing] = useState<string | null>(null)
  return (
    <Read of={of}>
      {page => {
        const groups = [...new Set(page.shortcuts.map(shortcut => shortcut.group))]
        return (
          <Lists>
            <Section title="Sidebar" note="Applies when you close Settings">
              <Pad>
                <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'space-between', flexShrink: 0 }}>
                  {SIDES.map(side => (
                    <PictureChoice key={side} testId={`side-${side}`} label={side === 'left' ? 'On the left' : 'On the right'} on={page.sidebarSide === side} onPick={() => void of.run('Saving', () => api.settings.setSidebarSide(side))} width="48.5%">
                      <MiniWindow side={side} height={110} />
                    </PictureChoice>
                  ))}
                </div>
              </Pad>
            </Section>
            {groups.map(group => (
              <Section key={group} title={group}>
                {page.shortcuts.filter(shortcut => shortcut.group === group).map(shortcut => (
                  <Item key={shortcut.id} title={shortcut.label} detail={shortcut.keys !== shortcut.default ? 'Changed' : undefined} end={
                    editing === shortcut.id ? (
                      <>
                        <Keep key={shortcut.keys} testId={`keys-${shortcut.id}`} width={170} label={shortcut.label} initial={shortcut.keys} action="Save" onKeep={keys => void of.run('Saving', async () => {
                          api.settings.setShortcut(shortcut.id, keys.trim())
                          setEditing(null)
                        })} />
                        <PressButton testId={`cancel-${shortcut.id}`} kind="quiet" onPress={() => setEditing(null)}>Cancel</PressButton>
                      </>
                    ) : (
                      <>
                        {shortcut.keys !== shortcut.default && <PressButton testId={`reset-${shortcut.id}`} kind="quiet" onPress={() => void of.run('Resetting', () => api.settings.resetShortcut(shortcut.id))}>Reset</PressButton>}
                        <Keys keys={shortcut.keys} />
                        <PressButton testId={`edit-${shortcut.id}`} kind="quiet" onPress={() => setEditing(shortcut.id)}>Change</PressButton>
                      </>
                    )
                  } />
                ))}
              </Section>
            ))}
          </Lists>
        )
      }}
    </Read>
  )
}
