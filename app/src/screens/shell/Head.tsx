// The top of the sidebar: the project's name with its menu, and search. Under it, the one button the sidebar has.
// What is shared here is the project's menu: its folders, the shared projects you belong to, and Explore.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { Sidebar } from '../../bridge'
import { Notice } from '../../ui/dialog'
import { DragArea, framed, TrafficLights } from '../../ui/frame'
import { Icon } from '../../ui/icon'
import { IconButton } from '../../ui/button'
import { Menu, type MenuEntry } from '../../ui/menu'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { Shell } from './useShell'

/** Asks the person for a picture; `null` when they close the dialog. */
export type PickPicture = () => Promise<string | null>

export interface Member {
  id: string
  name: string
}

/** Words and icons on the band are light in either mode: what is behind them is always dark. */
/** The banner's corners. */
const BAND = 6
const LIGHT = '#fffffff2'
const shade = (alpha: string) => `#000000${alpha}`

export function Head({ sidebar, shell, members, lights, pickPicture }: {
  pickPicture: PickPicture
  /** Whether the window's buttons go here: this is its top right corner. */
  lights: boolean
  sidebar: Sidebar
  shell: Shell
  /** The shared projects you belong to. */
  members: Member[]
}) {
  const { colors } = useLook()
  // The banner is the picture chosen for the project; with none, the head is a plain line.
  const band = !!sidebar.banner
  const [refused, setRefused] = useState<string | null>(null)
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
  const ink = band ? LIGHT : colors.ink
  const hover = band ? shade('59') : colors.surface2
  const top = (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, height: 40, paddingLeft: 2, paddingRight: 2, ...(band ? { paddingLeft: 6, paddingRight: 6 } : {}) }}>
      <Menu
        grow
        entries={entries}
        trigger={press => (
          <Button testId="workspace" aria-label={`Project ${sidebar.name}`} onClick={press} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, minWidth: 0, height: 32, paddingLeft: 8, paddingRight: 8, borderRadius: radius.row, cursor: 'pointer', hover: { backgroundColor: hover }, focusVisible: { outlineWidth: 2, outlineColor: band ? LIGHT : colors.accentText } }}>
            <text style={{ color: ink, fontSize: 15, fontWeight: 600, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{sidebar.name}</text>
            <Icon name="chevronDown" color={band ? '#ffffffb3' : colors.inkSubtle} size={14} />
          </Button>
        )}
      />
      {framed ? <DragArea /> : <div style={{ display: 'flex', flexGrow: 1 }} />}
      <IconButton testId="workspace-search" icon="search" label="Search this workspace's threads" color={band ? LIGHT : undefined} onPress={() => shell.go({ name: 'home', tab: 'library' })} />
      {lights && <TrafficLights />}
    </div>
  )
  return (
    <div testId="head" style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
      {band ? (
        <div testId="banner" style={{ display: 'flex', flexDirection: 'column', position: 'relative', height: 64, borderRadius: BAND, overflow: 'hidden' }}>
          <div testId="banner-picture" style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, display: 'flex', borderRadius: BAND }}>
            <img src={sidebar.banner!} objectFit="cover" style={{ width: '100%', height: 64, borderRadius: BAND }} />
          </div>
          <div style={{ position: 'absolute', top: 0, left: 0, right: 0, bottom: 0, borderRadius: BAND, background: { type: 'linear-gradient', angle: 180, stops: [{ color: shade('00'), position: 0 }, { color: shade('99'), position: 1 }] } }} />
          <div style={{ display: 'flex', flexDirection: 'column', justifyContent: 'flex-end', height: 64 }}>{top}</div>
        </div>
      ) : top}
      <Button testId="new-thread" aria-label="New chat" onClick={shell.newThread} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, height: 36, marginTop: band ? 8 : 4, marginBottom: 10, paddingLeft: 10, paddingRight: 10, borderRadius: radius.row, backgroundColor: colors.surface2, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, active: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}>
        <Icon name="newChat" color={colors.ink} />
        <Text weight={500}>New thread</Text>
      </Button>
      {refused && <Notice title="That isn't a picture" detail={refused} onClose={() => setRefused(null)} />}
    </div>
  )
}
