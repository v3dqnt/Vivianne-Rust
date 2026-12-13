// Your work, in the same language as Discover: the projects on this computer in a card down the left; on the right a
// header card for the open project (its tile, name and folder on its colour, or under its picture; New thread and a
// search bar) over a card of its threads.
import { useState, type ReactNode } from 'react'
import type { Sidebar, ThreadRow } from '../../bridge'
import { IconButton, PressButton, Row } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { fill } from '../../ui/layout'
import { raised } from '../../ui/raised'
import { SearchBar } from '../../ui/search'
import { Clipped, Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Tile } from '../explore/Market'
import { Arrive, useDrawn } from '../shell/motion'
import { Spinner } from '../../ui/spinner'

const LIST = 264
const COVER = 88

/** A card of the page: one surface, the large corners, no edge. */
function Card({ children, grow, testId }: { children: ReactNode; grow?: boolean; testId?: string }) {
  const { colors, dark } = useLook()
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', ...(grow ? fill : { flexShrink: 0 }), borderRadius: radius.composer, backgroundColor: colors.surface1, boxShadow: raised(dark) }}>
      {children}
    </div>
  )
}

/** A list that scrolls. Its padding sits on the inside, or the box would count it as overflow and always show a bar. */
function List({ children }: { children: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', overflowY: 'scroll', ...fill, scrollbarColor: colors.hairlineStrong }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 2, paddingLeft: 8, paddingRight: 8, paddingBottom: 8 }}>{children}</div>
    </div>
  )
}

function Label({ children, count }: { children: string; count?: number }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, flexShrink: 0, height: 40, paddingLeft: 10, paddingTop: 4 }}>
      <Text size="label" tone="subtle" weight={500}>{children}</Text>
      {count !== undefined && <Text size="label" tone="subtle">{String(count)}</Text>}
    </div>
  )
}

/** "Working", as a soft amber badge: running is amber across the app. */
function Working() {
  const { colors, scale } = useLook()
  return (
    <div style={{ display: 'flex', alignItems: 'center', flexShrink: 0, height: 20, paddingLeft: 8, paddingRight: 8, borderRadius: 999, backgroundColor: `${colors.warning}24` }}>
      <text style={{ color: colors.warning, fontSize: 12 * scale, fontWeight: 500 }}>Working</text>
    </div>
  )
}

/** `fresh` says the list has been drawn before, so a row that mounts now is new to it and eases in. */
function Threads({ title, threads, fresh, onOpenThread }: { title: string; threads: ThreadRow[]; fresh: boolean; onOpenThread: (id: string, open: boolean) => void }) {
  const { colors, scale } = useLook()
  if (threads.length === 0) return null
  return (
    <>
      <Label count={threads.length}>{title}</Label>
      {threads.map((thread, at) => (
        <Arrive key={thread.id} fresh={fresh} at={at}>
        <Row key={thread.id} testId={`home-thread-${thread.id}`} label={thread.title} onPress={() => onOpenThread(thread.id, thread.open)}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexGrow: 1, minWidth: 0, paddingTop: 6, paddingBottom: 6 }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: 30 * scale, height: 30 * scale, borderRadius: radius.control, backgroundColor: thread.open ? `${colors.accent}24` : 'transparent' }}>
              {thread.running ? <Spinner color={colors.warning} /> : <Icon name="chatBubble" size={15 * scale} color={thread.open ? colors.accentText : colors.inkSubtle} />}
            </div>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Clipped tone={thread.open ? 'ink' : 'muted'}>{thread.title}</Clipped>
            </div>
            {thread.running && <Working />}
          </div>
        </Row>
        </Arrive>
      ))}
    </>
  )
}

/** The open project's header: its colour (or chosen picture) across the top with its tile, then who it is and what to do. */
function Header({ sidebar, count, onNewThread, onSearch, onPublish }: { sidebar: Sidebar; count: number; onNewThread: () => void; onSearch: (text: string) => void; onPublish?: () => void }) {
  const { scale, dark } = useLook()
  const hue = Math.round(sidebar.hue * 360)
  const top = { borderTopLeftRadius: radius.composer, borderTopRightRadius: radius.composer } as const
  // The project's own colour, deep or pale with the theme so the words on it stay readable.
  const tint = dark ? `hsl(${hue}, 26%, 19%)` : `hsl(${hue}, 45%, 91%)`
  return (
    <Card testId="library-name">
      {sidebar.banner && (
        <div style={{ display: 'flex', flexShrink: 0, height: COVER * scale }}>
          <img src={sidebar.banner} objectFit="cover" style={{ width: '100%', height: COVER * scale, ...top }} />
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 14, flexShrink: 0, padding: 20, ...(sidebar.banner ? {} : { ...top, backgroundColor: tint }) }}>
        <Tile name={sidebar.name} seed={sidebar.workspace} size={48} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 4 }}>
          <Text size="title" weight={600} oneLine>{sidebar.name}</Text>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, minWidth: 0 }}>
            <div style={{ display: 'flex', flexShrink: 1, minWidth: 0 }}>
              <Clipped size="xs" tone="muted" mono>{sidebar.workspace}</Clipped>
            </div>
            <Text size="xs" tone="muted">{count === 1 ? '1 thread' : `${count} threads`}</Text>
          </div>
        </div>
        {onPublish && <PressButton testId="home-publish" onPress={onPublish}>Publish to marketplace</PressButton>}
        <PressButton testId="home-new" kind="primary" onPress={onNewThread}>New thread</PressButton>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', padding: 12 }}>
        <SearchBar testId="home-search" label="Search threads" placeholder={`Search threads in ${sidebar.name}`} onChange={onSearch} />
      </div>
    </Card>
  )
}

export function Library({ sidebar, onNewThread, onOpenThread, onProject, onPublish, onAddProject }: {
  sidebar: Sidebar
  onNewThread: () => void
  onOpenThread: (id: string, open: boolean) => void
  onProject: (folder: string) => void
  /** Starts a marketplace listing from this folder. */
  onPublish?: (folder: string) => void
  /** Asks for a folder and adds it as a project. */
  onAddProject?: () => void
}) {
  const { colors, scale } = useLook()
  const [wanted, setWanted] = useState('')
  const drawn = useDrawn()
  const matches = (thread: ThreadRow) => thread.title.toLowerCase().includes(wanted.trim().toLowerCase())
  const open = sidebar.open.filter(matches)
  const saved = sidebar.saved.filter(matches).slice(0, Math.max(0, 100 - open.length))
  return (
    <div style={{ display: 'flex', flexDirection: 'row', ...fill, gap: 16, paddingLeft: 28, paddingRight: 28, paddingTop: 4, paddingBottom: 20 }}>
      <div style={{ display: 'flex', flexDirection: 'column', width: LIST, flexShrink: 0, minHeight: 0 }}>
        <Card grow testId="library-projects">
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, paddingRight: 8, paddingBottom: 2 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Label count={sidebar.folders.length}>Projects</Label>
            </div>
            {onAddProject && <IconButton testId="library-add-project" icon="plus" label="Add project" onPress={onAddProject} />}
          </div>
          <List>
            {sidebar.folders.map(folder => (
              <Row key={folder.path} testId={`folder-${folder.name}`} label={folder.working ? `${folder.name}, working` : folder.name} selected={folder.current} onPress={() => void (folder.current || onProject(folder.path))}>
                <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, flexGrow: 1, minWidth: 0, paddingTop: 6, paddingBottom: 6 }}>
                  <Tile name={folder.name} seed={folder.path} size={28} />
                  <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                    <Clipped weight={folder.current ? 500 : 400} tone={folder.current ? 'ink' : 'muted'}>{folder.name}</Clipped>
                  </div>
                  {folder.working && <Working />}
                </div>
              </Row>
            ))}
          </List>
        </Card>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, gap: 16 }}>
        <Header sidebar={sidebar} count={sidebar.open.length + sidebar.saved.length} onNewThread={onNewThread} onSearch={setWanted} onPublish={onPublish && (() => onPublish(sidebar.workspace))} />
        <Card grow testId="library-threads">
          {open.length + saved.length === 0 ? (
            <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', flexGrow: 1, gap: 10, padding: 24 }}>
              <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 40 * scale, height: 40 * scale, borderRadius: radius.surface, backgroundColor: colors.surface2 }}>
                <Icon name={wanted ? 'search' : 'chatBubble'} size={18 * scale} color={colors.inkSubtle} />
              </div>
              <Text weight={500}>{wanted ? 'No thread matches' : 'No threads yet'}</Text>
              <Text tone="subtle">{wanted ? 'Try other words.' : 'Start one with New thread.'}</Text>
            </div>
          ) : (
            <List>
              <Threads title="Open" threads={open} fresh={drawn.current} onOpenThread={onOpenThread} />
              <Threads title="Earlier" threads={saved} fresh={drawn.current} onOpenThread={onOpenThread} />
            </List>
          )}
        </Card>
      </div>
    </div>
  )
}
