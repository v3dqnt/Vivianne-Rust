// Home: the projects, the open one's threads, and the other machines.
import { useState } from 'react'
import { machines, type Sidebar } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Field } from '../../ui/field'
import { Scroll, Section } from '../../ui/page'
import { Clipped, Text } from '../../ui/text'
import { Machines, type MachineCalls } from './Machines'

export function Home({ sidebar, onNewThread, onOpenThread, onProject, calls = machines }: {
  sidebar: Sidebar
  onNewThread: () => void
  onOpenThread: (id: string, open: boolean) => void
  onProject: (folder: string) => void
  calls?: MachineCalls
}) {
  const [tab, setTab] = useState<'projects' | 'machines'>('projects')
  const [wanted, setWanted] = useState('')
  const threads = [...sidebar.open, ...sidebar.saved].filter(thread => thread.title.toLowerCase().includes(wanted.trim().toLowerCase()))
  return (
    <Scroll id={tab} width={760}>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 4 }}>
        <PressButton testId="home-projects" kind="quiet" selected={tab === 'projects'} onPress={() => setTab('projects')}>Projects</PressButton>
        <PressButton testId="home-machines" kind="quiet" selected={tab === 'machines'} onPress={() => setTab('machines')}>Machines</PressButton>
      </div>
      {tab === 'machines' ? (
        <Machines calls={calls} />
      ) : (
        <>
          <Section title="Projects">
            {sidebar.folders.map(folder => (
              <Row key={folder.path} testId={`folder-${folder.name}`} label={folder.path} selected={folder.current} onPress={() => onProject(folder.path)}>
                <Text>{folder.name}</Text>
                <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                  <Clipped size="xs" tone="subtle">{folder.path}</Clipped>
                </div>
                {folder.working && <Text size="xs" tone="accent">working</Text>}
              </Row>
            ))}
          </Section>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
            <div style={{ display: 'flex', flexGrow: 1 }}>
              <Text size="lg" weight={600}>{sidebar.name}</Text>
            </div>
            <PressButton testId="home-new" kind="primary" onPress={onNewThread}>New thread</PressButton>
          </div>
          <Field testId="home-search" label="Search threads" value={wanted} placeholder="Search threads" onChange={setWanted} />
          <div style={{ display: 'flex', flexDirection: 'column', gap: 1 }}>
            {threads.length === 0 && <Text tone="subtle">{wanted ? 'No thread matches.' : 'No threads in this project yet.'}</Text>}
            {threads.slice(0, 100).map(thread => (
              <Row key={thread.id} testId={`home-thread-${thread.id}`} label={thread.title} onPress={() => onOpenThread(thread.id, thread.open)}>
                <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                  <Clipped>{thread.title}</Clipped>
                </div>
                <Text size="xs" tone="subtle">{thread.running ? 'working' : thread.open ? 'open' : ''}</Text>
              </Row>
            ))}
          </div>
        </>
      )}
    </Scroll>
  )
}
