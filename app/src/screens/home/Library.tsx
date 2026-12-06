// Your work: the projects on this computer down the left, and the open one on the right: its picture, its threads, and
// a box to find one.
import { useState } from 'react'
import type { Sidebar } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Field } from '../../ui/field'
import { fill } from '../../ui/layout'
import { Clipped, Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Tile } from '../explore/Market'

const LIST = 300
const LIGHT = '#fffffff2'

function Picture({ sidebar }: { sidebar: Sidebar }) {
  const hue = Math.round(sidebar.hue * 360)
  const gradient = { type: 'linear-gradient' as const, angle: 135, stops: [{ color: `hsl(${hue}, 45%, 36%)`, position: 0 }, { color: `hsl(${(hue + 50) % 360}, 45%, 16%)`, position: 1 }] as [never, never] }
  return (
    <div testId="library-picture" style={{ display: 'flex', flexDirection: 'column', justifyContent: 'end', position: 'relative', height: 140, flexShrink: 0, overflow: 'hidden', borderRadius: 20, ...(sidebar.banner ? {} : { background: gradient }) }}>
      {sidebar.banner && (
        <div style={{ position: 'absolute', top: 0, left: 0, display: 'flex' }}>
          <img src={sidebar.banner} objectFit="cover" style={{ width: '100%', height: 140 }} />
        </div>
      )}
      <div style={{ display: 'flex', padding: 16, background: { type: 'linear-gradient', angle: 180, stops: [{ color: '#00000000', position: 0 }, { color: '#000000a6', position: 1 }] } }}>
        <text style={{ color: LIGHT, fontSize: 17, fontWeight: 600 }}>{sidebar.name}</text>
      </div>
    </div>
  )
}

export function Library({ sidebar, onNewThread, onOpenThread, onProject }: { sidebar: Sidebar; onNewThread: () => void; onOpenThread: (id: string, open: boolean) => void; onProject: (folder: string) => void }) {
  const { colors } = useLook()
  const [wanted, setWanted] = useState('')
  const threads = [...sidebar.open, ...sidebar.saved].filter(thread => thread.title.toLowerCase().includes(wanted.trim().toLowerCase()))
  return (
    <div style={{ display: 'flex', flexDirection: 'row', ...fill, gap: 28, paddingLeft: 28, paddingRight: 28, paddingTop: 8, paddingBottom: 20 }}>
      <div style={{ display: 'flex', flexDirection: 'column', width: LIST, flexShrink: 0, gap: 6, minHeight: 0 }}>
        <div style={{ paddingLeft: 12, paddingBottom: 4 }}>
          <Text tone="subtle" weight={500}>Projects</Text>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, overflowY: 'scroll', ...fill, scrollbarColor: colors.hairlineStrong }}>
          {sidebar.folders.map(folder => (
            <Row key={folder.path} testId={`folder-${folder.name}`} label={folder.working ? `${folder.name}, working` : folder.name} selected={folder.current} onPress={() => void (folder.current || onProject(folder.path))}>
              <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexGrow: 1, minWidth: 0, padding: 8 }}>
                <Tile name={folder.name} seed={folder.path} size={30} />
                <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                  <Clipped weight={folder.current ? 600 : 400}>{folder.name}</Clipped>
                </div>
                {folder.working && <Text size="xs" tone="subtle">Working</Text>}
              </div>
            </Row>
          ))}
        </div>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, gap: 16, minWidth: 0 }}>
        <Picture sidebar={sidebar} />
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexShrink: 0 }}>
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
            <Text testId="library-name" size="lg" weight={600}>{sidebar.name}</Text>
            <Clipped size="xs" tone="subtle">{sidebar.workspace}</Clipped>
          </div>
          <PressButton testId="home-new" kind="primary" onPress={onNewThread}>New thread</PressButton>
        </div>
        <Field testId="home-search" label="Search threads" value={wanted} placeholder={`Search threads in ${sidebar.name}`} onChange={setWanted} />
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, overflowY: 'scroll', ...fill, scrollbarColor: colors.hairlineStrong }}>
          {threads.length === 0 ? (
            <div style={{ padding: 12 }}>
              <Text tone="subtle">{wanted ? 'No thread matches.' : 'No threads in this project yet.'}</Text>
            </div>
          ) : (
            threads.slice(0, 100).map(thread => (
              <Row key={thread.id} testId={`home-thread-${thread.id}`} label={thread.title} onPress={() => onOpenThread(thread.id, thread.open)}>
                <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexGrow: 1, minWidth: 0, padding: 12 }}>
                  <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                    <Clipped weight={thread.open ? 600 : 400}>{thread.title}</Clipped>
                  </div>
                  <Text size="xs" tone="subtle">{thread.running ? 'Working' : ''}</Text>
                </div>
              </Row>
            ))
          )}
        </div>
      </div>
    </div>
  )
}
