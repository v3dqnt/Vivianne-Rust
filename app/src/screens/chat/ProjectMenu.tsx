// The project the thread works in, with its branch: pick another project or add a folder; the branch opens Git.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { Folder } from '../../bridge'
import { Menu, type MenuEntry } from '../../ui/menu'
import { MenuButton } from '../../ui/menuButton'
import { useLook } from '../../ui/theme'

/** Where a thread works, and what can be done about it. */
export interface Place {
  name: string
  path: string
  folders: Folder[]
  pick: (path: string) => void
  add: () => void
  git: () => void
}

export function ProjectMenu({ place, branch }: { place: Place; branch: string | null }) {
  const { colors, scale } = useLook()
  const [over, setOver] = useState(false)
  const entries: MenuEntry[] = [
    ...place.folders.map((folder): MenuEntry => ({
      id: `folder-${folder.path}`,
      label: folder.name,
      checked: folder.current,
      onPress: () => void (folder.current || place.pick(folder.path)),
    })),
    'separator',
    { id: 'add-folder', label: 'Add a folder…', onPress: place.add },
  ]
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, minWidth: 0 }}>
      <Menu shrink side="top" entries={entries} trigger={(press, open) => <MenuButton testId="project" icon="home" label={place.name} tip={place.path} open={open} press={press} />} />
      {branch && (
        <div onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', minWidth: 0 }}>
          <Button testId="composer-branch" aria-label={`Branch ${branch}. Open Git`} onClick={place.git} style={{ display: 'flex', minWidth: 0, cursor: 'pointer', borderRadius: 5, hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}>
            <text style={{ color: over ? colors.ink : colors.inkSubtle, fontFamily: 'Consolas', fontSize: 12 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{branch}</text>
          </Button>
        </div>
      )}
    </div>
  )
}
