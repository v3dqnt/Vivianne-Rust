// The project's name at the top of the sidebar, with the menu of the person's other folders, and new thread. A
// folder's name is whatever is on disk: it is shown as plain text.
import { useState } from 'react'
import type { Sidebar } from '../../bridge'
import { IconButton, Row } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { CollapseButton } from './CollapseButton'
import type { Shell } from './useShell'

export function Workspace({ sidebar, shell, onCollapse }: { sidebar: Sidebar; shell: Shell; onCollapse: () => void }) {
  const { colors } = useLook()
  const [choosing, setChoosing] = useState(false)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 1, flexShrink: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'row', paddingLeft: 10, paddingRight: 10, paddingTop: 4, flexShrink: 0 }}>
        <CollapseButton onPress={onCollapse} />
      </div>
      {sidebar.banner ? (
        <img src={sidebar.banner} objectFit="cover" style={{ width: 247, height: 84 }} />
      ) : (
        <div style={{ height: 84, backgroundColor: `hsl(${Math.round(sidebar.hue * 360)}, 32%, 24%)` }} />
      )}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, padding: 8, paddingBottom: 0 }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Row testId="workspace" label={`Project ${sidebar.name}`} onPress={() => setChoosing(open => !open)}>
            <Text size="base" weight={600} oneLine>{sidebar.name}</Text>
            <Icon name="chevronDown" color={colors.inkSubtle} size={14} />
          </Row>
        </div>
        <IconButton testId="new-thread" icon="plus" label="New thread" onPress={shell.newThread} />
      </div>
      {choosing && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 1, marginLeft: 8, marginRight: 8, padding: 4, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
          {sidebar.folders.map(folder => (
            <Row
              key={folder.path}
              label={folder.name}
              selected={folder.current}
              onPress={() => {
                setChoosing(false)
                if (!folder.current) shell.showFolder(folder.path)
              }}
            >
              <Text oneLine>{folder.working ? `${folder.name} · working` : folder.name}</Text>
            </Row>
          ))}
        </div>
      )}
    </div>
  )
}
