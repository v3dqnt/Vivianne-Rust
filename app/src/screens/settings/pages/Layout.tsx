// Which side the sidebar is on, and the keyboard shortcuts.
import { PressButton } from '../../../ui/button'
import { Choice, Keep } from '../../../ui/controls'
import { Line, Read } from '../../../ui/page'
import { useResource } from '../../../ui/resource'
import type { PageProps } from '../backend'
import { Group } from '../Group'

export function LayoutPage({ api }: PageProps) {
  const of = useResource(() => api.settings.layout())
  return (
    <Read of={of}>
      {page => (
        <>
          <Group>
            <Line label="Sidebar" hint="Moves when you leave Settings.">
              <Choice testId="side" value={page.sidebarSide} onPick={side => void of.run('Saving', () => api.settings.setSidebarSide(side))} options={[{ id: 'left', label: 'Left' }, { id: 'right', label: 'Right' }] as const} />
            </Line>
          </Group>
          <Group title="Shortcuts" hint="Saved here; the new interface does not act on them yet.">
            {page.shortcuts.map(shortcut => (
              <Line key={shortcut.id} label={shortcut.label} hint={shortcut.group}>
                <Keep key={shortcut.keys} testId={`keys-${shortcut.id}`} width={150} label={shortcut.label} initial={shortcut.keys} action="Save" onKeep={keys => void of.run('Saving', () => api.settings.setShortcut(shortcut.id, keys.trim()))} />
                {shortcut.keys !== shortcut.default && <PressButton testId={`reset-${shortcut.id}`} kind="quiet" onPress={() => void of.run('Resetting', () => api.settings.resetShortcut(shortcut.id))}>Reset</PressButton>}
              </Line>
            ))}
          </Group>
        </>
      )}
    </Read>
  )
}
