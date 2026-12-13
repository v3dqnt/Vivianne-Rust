// Home: the marketplace of shared projects, your own projects and this one's threads, and the other machines.
import { useState } from 'react'
import { machines, type Sidebar } from '../../bridge'
import { Choice } from '../../ui/controls'
import { Scroll } from '../../ui/page'
import { Text } from '../../ui/text'
import { Explore, type ExploreCalls } from '../explore/Explore'
import { fill } from '../../ui/layout'
import { Library } from './Library'
import { Machines, type MachineCalls } from './Machines'

export type HomeTab = 'discover' | 'library' | 'machines'

const TABS = [{ id: 'discover', label: 'Discover' }, { id: 'library', label: 'Your work' }, { id: 'machines', label: 'Machines' }] as const

export function Home({ sidebar, onNewThread, onOpenThread, onProject, onAddProject, calls = machines, shared, browse, at, tab: first = 'discover' }: {
  sidebar: Sidebar
  onNewThread: () => void
  onOpenThread: (id: string, open: boolean) => void
  onProject: (folder: string) => void
  /** Asks for a folder and adds it as a project. */
  onAddProject?: () => void
  calls?: MachineCalls
  /** The shared projects' service. Nothing is asked of it until Discover is shown. */
  shared?: ExploreCalls
  browse?: (address: string) => void
  /** A shared project to open at. */
  at?: string
  tab?: HomeTab
}) {
  const [tab, setTab] = useState<HomeTab>(at ? 'discover' : first)
  // A folder to start a marketplace listing from, picked in Your work.
  const [publishing, setPublishing] = useState<string | undefined>()
  const publish = (folder: string) => {
    setPublishing(folder)
    setTab('discover')
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill }}>
      <div style={{ display: 'flex', flexDirection: 'row', flexShrink: 0, paddingLeft: 28, paddingTop: 8, paddingBottom: 12 }}>
        <Choice testId="home" options={TABS} value={tab} onPick={setTab} />
      </div>
      {tab === 'library' ? (
        <Library sidebar={sidebar} onNewThread={onNewThread} onOpenThread={onOpenThread} onProject={onProject} onAddProject={onAddProject} onPublish={publish} />
      ) : (
        <Scroll id={tab} width={1080} padding={28} gap={16}>
          {tab === 'machines' && <Text tone="muted">Other computers you reach over SSH, and what is running on them.</Text>}
          {tab === 'discover' && <Explore key={publishing ?? ''} embedded calls={shared} browse={browse} at={at} prepare={publishing} />}
          {tab === 'machines' && <Machines calls={calls} />}
        </Scroll>
      )}
    </div>
  )
}
