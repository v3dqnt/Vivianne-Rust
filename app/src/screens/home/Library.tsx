// Your work, on the layout grid: the projects on this computer in 3 of 12 columns, the open project in the other 9 (its
// tile, name and folder, New thread and a search, then its threads). No cards: space and type do the grouping.
import { useEffect, useRef, useState, type ReactNode } from 'react'
import { motion } from '@gpuix/react'
import { threadInfo, type Sidebar, type ThreadRow } from '../../bridge'
import { IconButton, PressButton, Row } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { fill } from '../../ui/layout'
import { FRAME, useGrid } from '../../ui/grid'
import { SearchBar } from '../../ui/search'
import { Clipped, Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Tile } from '../explore/Market'
import { Finished, Working as Travel } from '../shell/motion'
import { Spinner } from '../../ui/spinner'

const COVER = 88
/** A folder as a person reads it: without Windows' long-path prefix, the home folder as ~. */
const readable = (path: string) => path.replace(/^\\\\\?\\/, '').replace(/^([A-Za-z]:\\Users\\[^\\]+|\/(home|Users)\/[^/]+)/, '~')
/** How long the pointer rests on a thread before it unfolds: long enough that passing over moves nothing. */
const REST = 600
const EASE_OUT: [number, number, number, number] = [0.23, 1, 0.32, 1]

/** What a thread last said and what it ran on, unfolded under its row. */
function Preview({ id }: { id: string }) {
  const { colors, reducedMotion, scale } = useLook()
  const [info] = useState(() => threadInfo(id))
  if (!info) return null
  const when = new Date(info.updatedAt * 1000).toLocaleString([], { dateStyle: 'medium', timeStyle: 'short' })
  return (
    <motion.div
      testId={`home-preview-${id}`}
      initial={reducedMotion ? false : { opacity: 0, top: -4 }}
      animate={{ opacity: 1, top: 0 }}
      transition={{ duration: 0.18, ease: EASE_OUT }}
      style={{ display: 'flex', flexDirection: 'column', position: 'relative', gap: 4, flexShrink: 0, paddingLeft: 50 * scale, paddingRight: 8, paddingBottom: 10, borderBottomWidth: 1, borderColor: colors.hairline }}
    >
      {info.last && <Text size="sm" tone="muted">{info.last.length >= 180 ? `${info.last}…` : info.last}</Text>}
      <Text size="xs" tone="subtle" oneLine>{`${info.model} · ${info.turns} message${info.turns === 1 ? '' : 's'} from you · ${info.mode} mode · ${when}`}</Text>
    </motion.div>
  )
}

/** A thread's line, which unfolds when the pointer rests on it or the keyboard is on it. */
function Unfolds({ id, at, children }: { id: string; at: boolean; children: ReactNode }) {
  const { scale } = useLook()
  const [rested, setRested] = useState(false)
  const timer = useRef<ReturnType<typeof setTimeout> | undefined>(undefined)
  useEffect(() => () => clearTimeout(timer.current), [])
  return (
    <div
      onMouseEnter={() => void (timer.current = setTimeout(() => setRested(true), REST))}
      onMouseLeave={() => (clearTimeout(timer.current), setRested(false))}
      style={{ display: 'flex', flexDirection: 'column', position: 'relative', flexShrink: 0, ...(rested || at ? {} : { height: 42 * scale }) }}
    >
      {children}
      {(rested || at) && <Preview id={id} />}
    </div>
  )
}

/** A block of the page: a column of it, with nothing drawn behind. */
function Block({ children, grow, testId }: { children: ReactNode; grow?: boolean; testId?: string }) {
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', ...(grow ? fill : { flexShrink: 0 }) }}>
      {children}
    </div>
  )
}

/** A list that scrolls. Its padding sits on the inside, or the box would count it as overflow and always show a bar. */
function List({ children }: { children: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', overflowY: 'scroll', ...fill, scrollbarColor: colors.hairlineStrong }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 2, paddingBottom: 8 }}>{children}</div>
    </div>
  )
}

function Label({ children, count }: { children: string; count?: number }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, flexShrink: 0, height: 40, paddingLeft: 8 }}>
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

function Threads({ title, threads, cursor, onOpenThread }: { title: string; threads: ThreadRow[]; cursor?: string; onOpenThread: (id: string, open: boolean) => void }) {
  const { colors, scale } = useLook()
  if (threads.length === 0) return null
  return (
    <>
      <Label count={threads.length}>{title}</Label>
      {threads.map(thread => (
        <Unfolds key={thread.id} id={thread.id} at={cursor === thread.id}>
        {/* The sidebar's two marks, so a thread looks the same at work wherever it is listed. */}
        <Finished running={thread.running} color={colors.success} />
        <Row testId={`home-thread-${thread.id}`} label={thread.title} selected={cursor === thread.id} onPress={() => onOpenThread(thread.id, thread.open)}>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexGrow: 1, minWidth: 0, height: 42 * scale }}>
            <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: 30 * scale, height: 30 * scale, borderRadius: radius.control, backgroundColor: thread.open ? `${colors.accent}24` : 'transparent' }}>
              {thread.running ? <Spinner color={colors.warning} /> : <Icon name="chatBubble" size={15 * scale} color={thread.open ? colors.accentText : colors.inkSubtle} />}
            </div>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Clipped tone={thread.open ? 'ink' : 'muted'}>{thread.title}</Clipped>
            </div>
            {thread.running && <Working />}
          </div>
        </Row>
        {thread.running && <Travel color={colors.warning} />}
        </Unfolds>
      ))}
    </>
  )
}

/** The open project's header: its chosen picture if it has one, then who it is, what to do, and the search. */
function Header({ sidebar, onNewThread, onSearch, onMove, onEnter, onPublish }: { sidebar: Sidebar; onNewThread: () => void; onSearch: (text: string) => void; onMove: (by: number) => void; onEnter: () => void; onPublish?: () => void }) {
  const { scale, reducedMotion } = useLook()
  return (
    <Block testId="library-name">
      {sidebar.banner && (
        <div style={{ display: 'flex', flexShrink: 0, height: COVER * scale, marginBottom: 16 }}>
          <img src={sidebar.banner} objectFit="cover" style={{ width: '100%', height: COVER * scale, borderRadius: radius.surface }} />
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 16, flexShrink: 0, paddingLeft: 8 }}>
        <Tile name={sidebar.name} seed={sidebar.workspace} size={48} />
        {/* A change of project brings its name in from above, as its threads follow. */}
        <motion.div key={sidebar.workspace} initial={reducedMotion ? false : { opacity: 0, top: -8 }} animate={{ opacity: 1, top: 0 }} transition={{ duration: 0.24, ease: EASE_OUT }} style={{ display: 'flex', flexDirection: 'column', position: 'relative', flexGrow: 1, minWidth: 0, gap: 4 }}>
          <Text size="title" weight={600} oneLine>{sidebar.name}</Text>
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, minWidth: 0 }}>
            <div style={{ display: 'flex', flexShrink: 1, minWidth: 0 }}>
              <Clipped size="xs" tone="muted" mono>{readable(sidebar.workspace)}</Clipped>
            </div>
          </div>
        </motion.div>
        {onPublish && <PressButton testId="home-publish" kind="quiet" onPress={onPublish}>Publish to marketplace</PressButton>}
        <PressButton testId="home-new" kind="primary" onPress={onNewThread}>New thread</PressButton>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', paddingTop: 16 }}>
        <SearchBar testId="home-search" label="Search threads" placeholder={`Search threads in ${sidebar.name}`} onChange={onSearch} autoFocus onMove={onMove} onEnter={onEnter} />
      </div>
    </Block>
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
  const grid = useGrid()
  const [wanted, setWanted] = useState('')
  const matches = (thread: ThreadRow) => thread.title.toLowerCase().includes(wanted.trim().toLowerCase())
  // Where the arrow keys are; none until one is pressed, so nothing unfolds by itself.
  const [at, setAt] = useState(-1)
  useEffect(() => (setAt(-1)), [sidebar.workspace])
  const open = sidebar.open.filter(matches)
  const saved = sidebar.saved.filter(matches).slice(0, Math.max(0, 100 - open.length))
  const listed = [...open, ...saved]
  const cursor = listed[at]
  const move = (by: number) => setAt(now => Math.max(0, Math.min(listed.length - 1, now + by)))
  const enter = () => {
    const thread = cursor ?? (wanted.trim() ? listed[0] : undefined)
    if (thread) onOpenThread(thread.id, thread.open)
  }
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', ...fill }}>
    <div style={{ display: 'flex', flexDirection: 'row', ...fill, maxWidth: FRAME, gap: grid.gutter, paddingLeft: grid.margin, paddingRight: grid.margin, paddingBottom: grid.gutter }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 3, flexBasis: 0, minWidth: 180, minHeight: 0 }}>
        <Block grow testId="library-projects">
          <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, paddingRight: 8, paddingBottom: 2 }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Label count={sidebar.folders.length}>Projects</Label>
            </div>
            {onAddProject && <IconButton testId="library-add-project" icon="plus" label="Add project" onPress={onAddProject} />}
          </div>
          <List>
            {sidebar.folders.map((folder, place) => (
              <Row key={folder.path} testId={`folder-${folder.name}`} label={folder.working ? `${folder.name}, working` : folder.name} selected={folder.current} onPress={() => void (folder.current || onProject(folder.path))}>
                <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, flexGrow: 1, minWidth: 0, height: 40 * scale }}>
                  <Tile name={folder.name} seed={folder.path} size={28} />
                  <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                    <Clipped weight={folder.current ? 500 : 400} tone={folder.current ? 'ink' : 'muted'}>{folder.name}</Clipped>
                  </div>
                  {folder.working && <Working />}
                  {place < 9 && <Text size="xs" tone="subtle">{`Ctrl ${place + 1}`}</Text>}
                </div>
              </Row>
            ))}
          </List>
        </Block>
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 9, flexBasis: 0, minWidth: 0, minHeight: 0, gap: grid.gutter }}>
        <Header sidebar={sidebar} onNewThread={onNewThread} onSearch={text => (setWanted(text), setAt(-1))} onMove={move} onEnter={enter} onPublish={onPublish && (() => onPublish(sidebar.workspace))} />
        <Block grow testId="library-threads">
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
              <Threads title="Open" threads={open} cursor={cursor?.id} onOpenThread={onOpenThread} />
              <Threads title="Earlier" threads={saved} cursor={cursor?.id} onOpenThread={onOpenThread} />
            </List>
          )}
        </Block>
      </div>
    </div>
    </div>
  )
}
