// Home: the marketplace of shared projects, your own projects and this one's threads, and the other machines.
import { useState } from 'react'
import { machines, type Sidebar } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Scroll } from '../../ui/page'
import { Clipped, Text } from '../../ui/text'
import { Explore, type ExploreCalls } from '../explore/Explore'
import { AppCard, Grid } from '../explore/Market'
import { Empty, Group } from '../settings/Group'
import { Machines, type MachineCalls } from './Machines'

export type HomeTab = 'discover' | 'library' | 'machines'

const TABS = [{ id: 'discover', label: 'Discover' }, { id: 'library', label: 'Your work' }, { id: 'machines', label: 'Machines' }] as const

const ABOUT: Record<HomeTab, string> = {
  discover: 'Projects others have shared. Open one to see what it is, then join or copy it.',
  library: 'The projects on this computer, and the threads of the one that is open.',
  machines: 'Other computers you reach over SSH, and what is running on them.',
}

export function Home({ sidebar, onNewThread, onOpenThread, onProject, calls = machines, shared, browse, at, tab: first = 'discover' }: {
  sidebar: Sidebar
  onNewThread: () => void
  onOpenThread: (id: string, open: boolean) => void
  onProject: (folder: string) => void
  calls?: MachineCalls
  /** The shared projects' service. Nothing is asked of it until Discover is shown. */
  shared?: ExploreCalls
  browse?: (address: string) => void
  /** A shared project to open at. */
  at?: string
  tab?: HomeTab
}) {
  const [tab, setTab] = useState<HomeTab>(at ? 'discover' : first)
  return (
    <Scroll id={tab} width={1080} padding={28} gap={22}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', gap: 16, flexShrink: 0 }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 4 }}>
          <Text testId="home-title" size="title" weight={600}>Home</Text>
          <Text tone="muted">{ABOUT[tab]}</Text>
        </div>
        <Choice testId="home" options={TABS} value={tab} onPick={setTab} />
      </div>
      {tab === 'discover' && <Explore embedded calls={shared} browse={browse} at={at} />}
      {tab === 'machines' && <Machines calls={calls} />}
      {tab === 'library' && <Library sidebar={sidebar} onNewThread={onNewThread} onOpenThread={onOpenThread} onProject={onProject} />}
    </Scroll>
  )
}

function Library({ sidebar, onNewThread, onOpenThread, onProject }: { sidebar: Sidebar; onNewThread: () => void; onOpenThread: (id: string, open: boolean) => void; onProject: (folder: string) => void }) {
  const [wanted, setWanted] = useState('')
  const threads = [...sidebar.open, ...sidebar.saved].filter(thread => thread.title.toLowerCase().includes(wanted.trim().toLowerCase()))
  return (
    <>
      {sidebar.folders.length > 0 && (
        <>
          <Text size="base" weight={600}>On this computer</Text>
          <Grid>
            {sidebar.folders.map(folder => (
              <AppCard
                key={folder.path}
                testId={`folder-${folder.name}`}
                id={folder.path}
                name={folder.name}
                chips={[{ text: folder.current ? 'Open now' : folder.working ? 'Working' : 'Local', warning: false }]}
                onOpen={() => onProject(folder.path)}
                side={<Clipped size="xs" tone="subtle">{folder.path}</Clipped>}
              />
            ))}
          </Grid>
        </>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, flexShrink: 0 }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Text size="base" weight={600}>{`Threads in ${sidebar.name}`}</Text>
        </div>
        <PressButton testId="home-new" kind="primary" onPress={onNewThread}>New thread</PressButton>
      </div>
      <Group>
        <Field testId="home-search" label="Search threads" value={wanted} placeholder="Search threads" onChange={setWanted} />
        {threads.length === 0 ? (
          <Empty>{wanted ? 'No thread matches.' : 'No threads in this project yet.'}</Empty>
        ) : (
          <div style={{ display: 'flex', flexDirection: 'column', gap: 1 }}>
            {threads.slice(0, 100).map(thread => (
              <Row key={thread.id} testId={`home-thread-${thread.id}`} label={thread.title} onPress={() => onOpenThread(thread.id, thread.open)}>
                <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                  <Clipped>{thread.title}</Clipped>
                </div>
                <Text size="xs" tone="subtle">{thread.running ? 'Working' : thread.open ? 'Open' : ''}</Text>
              </Row>
            ))}
          </div>
        )}
      </Group>
    </>
  )
}
