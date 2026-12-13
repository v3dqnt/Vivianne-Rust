// The top of the sidebar: the picture chosen for this project, or two colours made from its name, with the project's
// name, search and new chat along the bottom. Words and icons on it are light in either
// mode: what is behind them is always dark. A project's name is whatever is on disk: it is shown as plain text.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { Sidebar } from '../../bridge'
import { Notice } from '../../ui/dialog'
import { DragArea, framed, TrafficLights } from '../../ui/frame'
import { Icon } from '../../ui/icon'
import { Menu, type MenuEntry } from '../../ui/menu'
import { radius, useLook } from '../../ui/theme'
import type { Shell } from './useShell'

const HEIGHT = 88
const WIDTH = 247
const LIGHT = '#fffffff2'
const shade = (alpha: string) => `#000000${alpha}`

/** Asks the person for a picture; `null` when they close the dialog. */
export type PickPicture = () => Promise<string | null>

export interface Member {
  id: string
  name: string
}

function OnBanner({ testId, label, icon, onPress }: { testId: string; label: string; icon: 'search' | 'newChat'; onPress: () => void }) {
  return (
    <Button testId={testId} aria-label={label} onClick={onPress} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 28, height: 28, flexShrink: 0, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: shade('59') }, active: { backgroundColor: shade('80') }, focusVisible: { outlineWidth: 1, outlineColor: LIGHT } }}>
      <Icon name={icon} color={LIGHT} />
    </Button>
  )
}

export function Banner({ sidebar, shell, members, pickPicture, lights }: {
  /** Whether the window's buttons go here: this is its top right corner. */
  lights: boolean
  sidebar: Sidebar
  shell: Shell
  /** The shared projects you belong to. */
  members: Member[]
  pickPicture: PickPicture
}) {
  const { scale } = useLook()
  const [refused, setRefused] = useState<string | null>(null)
  const hue = Math.round(sidebar.hue * 360)
  const choose = async () => {
    const picture = await pickPicture()
    if (!picture) return
    const why = shell.keepBanner(picture)
    if (why) setRefused(why)
  }
  const entries: MenuEntry[] = [
    ...sidebar.folders.map((folder): MenuEntry => ({
      id: `folder-${folder.path}`,
      label: folder.working ? `${folder.name} · working` : folder.name,
      checked: folder.current,
      onPress: () => void (folder.current || shell.showFolder(folder.path)),
    })),
    ...(members.length > 0 ? ['separator' as const] : []),
    ...members.map((member): MenuEntry => ({ id: `project-${member.id}`, label: member.name, onPress: () => shell.go({ name: 'explore', project: member.id }) })),
    'separator',
    { id: 'banner-choose', label: 'Choose banner picture…', onPress: () => void choose() },
    ...(sidebar.banner ? [{ id: 'banner-remove', label: 'Remove banner picture', onPress: () => void shell.keepBanner(null) }] : []),
    'separator',
    { id: 'explore', label: 'Explore projects', onPress: () => shell.go({ name: 'explore' }) },
  ]
  const gradient = { type: 'linear-gradient' as const, angle: 135, stops: [{ color: `hsl(${hue}, 45%, 36%)`, position: 0 }, { color: `hsl(${(hue + 50) % 360}, 45%, 16%)`, position: 1 }] as const }
  return (
    <div testId="banner" style={{ display: 'flex', flexDirection: 'column', position: 'relative', height: HEIGHT, flexShrink: 0 }}>
      <div style={{ position: 'absolute', top: 0, left: 0, width: WIDTH, height: HEIGHT, ...(sidebar.banner ? {} : { background: { ...gradient, stops: [...gradient.stops] as [never, never] } }) }}>
        {sidebar.banner && (
          <div testId="banner-picture" style={{ display: 'flex' }}>
            <img src={sidebar.banner} objectFit="cover" style={{ width: WIDTH, height: HEIGHT }} />
          </div>
        )}
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 36, flexShrink: 0, paddingLeft: 10, paddingRight: lights ? 4 : 10 }}>
        {framed && <DragArea />}
        {lights && <TrafficLights />}
      </div>
      {framed ? <DragArea /> : <div style={{ display: 'flex', flexGrow: 1 }} />}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, paddingLeft: 10, paddingRight: 10, paddingTop: 8, paddingBottom: 10, flexShrink: 0, background: { type: 'linear-gradient', angle: 180, stops: [{ color: shade('00'), position: 0 }, { color: shade('bf'), position: 1 }] } }}>
        <Menu
          grow
          entries={entries}
          trigger={press => (
            <Button testId="workspace" aria-label={`Project ${sidebar.name}`} onClick={press} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, minWidth: 0, height: 28, paddingLeft: 6, paddingRight: 6, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: shade('59') }, active: { backgroundColor: shade('80') }, focusVisible: { outlineWidth: 1, outlineColor: LIGHT } }}>
              <text style={{ color: LIGHT, fontSize: 15 * scale, fontWeight: 500, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{sidebar.name}</text>
              <Icon name="chevronDown" color="#ffffffb3" size={14} />
            </Button>
          )}
        />
        <OnBanner testId="workspace-search" icon="search" label="Search this workspace's threads" onPress={() => shell.go({ name: 'home', tab: 'library' })} />
        <OnBanner testId="new-thread" icon="newChat" label="New chat" onPress={shell.newThread} />
      </div>
      {refused && <Notice title="That isn't a picture" detail={refused} onClose={() => setRefused(null)} />}
    </div>
  )
}
