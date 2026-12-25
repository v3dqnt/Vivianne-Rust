// Shared projects: finding them, the ones you are in, and signing in to the service. What strangers wrote is drawn as
// plain text only. Anything that shows others something, or takes something away, is asked first.
import { useEffect, useRef, useState } from 'react'
import { explore, openAddress, type Crowd, type Directory, type ExploreCommand, type ExplorePage, type ProjectAction } from '../../bridge'
import { useConfirm } from '../../ui/controls'
import { Scroll } from '../../ui/page'
import { words } from '../../ui/resource'
import { Text } from '../../ui/text'
import { Account } from './Account'
import { useFront } from './Front'
import { ProjectForm } from './ProjectForm'
import { ProjectView } from './ProjectView'

export type ExploreCalls = ReturnType<typeof explore>

export interface Shared {
  page: ExplorePage
  /** The People search and the person open from it. */
  people: Directory
  /** Your friends and projects, as last read. */
  crowd: Crowd
  run: (command: ExploreCommand) => void
  /** Does something to the open project, after a question where one is due. */
  act: (action: ProjectAction) => void
  /** Opens an address in the person's browser. */
  browse: (address: string) => void
}

const NO_CROWD: Crowd = { signedIn: false, handle: null, projects: [], friends: { handle: null, friends: [], asked_me: [], i_asked: [] }, friendsMissing: false, onlineMissing: false, problem: null }
const NOBODY: Directory = { query: '', found: [], open: null, problem: null }

export function Explore({ calls, browse = openAddress, at, prepare, embedded }: {
  calls?: ExploreCalls
  browse?: (address: string) => void
  /** The project to open at. */
  at?: string
  /** A folder on this computer to start a listing from. */
  prepare?: string
  /** Drawn inside another page, which gives the title and the scrolling. */
  embedded?: boolean
}) {
  const [held] = useState(() => calls ?? explore())
  const [page, setPage] = useState(() => held.page())
  const readPeople = (): Directory => {
    const found = held.people?.() ?? NOBODY
    // A friend request that failed says so in the crowd, not in the search.
    return { ...found, problem: found.problem ?? held.crowd?.().problem ?? null }
  }
  const [people, setPeople] = useState(readPeople)
  const readCrowd = (): Crowd => held.crowd?.() ?? NO_CROWD
  const [crowd, setCrowd] = useState(readCrowd)
  const [busy, setBusy] = useState(false)
  const [problem, setProblem] = useState<string | null>(null)
  const confirm = useConfirm()
  const alive = useRef(true)

  const send = async (command: ExploreCommand) => {
    setProblem(null)
    // Waiting for the browser can take as long as the person does, and can be cancelled meanwhile.
    const waits = command.call === 'finishSignIn'
    if (!waits) setBusy(true)
    try {
      const next = await held.run(command)
      if (alive.current) {
        setPage(next)
        setPeople(readPeople())
        setCrowd(readCrowd())
      }
      return next
    } catch (error) {
      if (alive.current) setProblem(words(error))
      return null
    } finally {
      if (alive.current && !waits) setBusy(false)
    }
  }

  useEffect(() => {
    alive.current = true
    void send({ call: 'open' }).then(() => {
      if (!alive.current) return null
      // The service is told about this computer's projects after the page is up, not before it.
      void held.run({ call: 'syncProjects' }).catch(() => {})
      if (prepare) return send({ call: 'prepareFolder', path: prepare })
      return at ? send({ call: 'show', id: at }) : null
    })
    return () => {
      alive.current = false
    }
  }, [])

  const signIn = async () => {
    const next = await send({ call: 'beginSignIn' })
    const address = next?.account.waiting
    if (!address) return
    void send({ call: 'finishSignIn' })
    try {
      browse(address)
    } catch (error) {
      setProblem(words(error))
    }
  }

  const act = (action: ProjectAction) => {
    const question = held.question(action)
    if (!question) return void send({ call: 'act', action, confirmed: false })
    confirm.ask({ ...question, go: () => void send({ call: 'act', action, confirmed: true }) })
  }

  const open = (address: string) => {
    try {
      browse(address)
    } catch (error) {
      setProblem(words(error))
    }
  }
  const shared: Shared = { page, people, crowd, run: command => void send(command), act, browse: open }
  const account = <Account shared={shared} signIn={() => void signIn()} />
  // Signed in on the front, who you are sits in the page's header; otherwise the account comes first, on its own.
  const inHeader = !!page.account.user && page.connected && !page.form && !page.open
  const front = useFront({ shared, account: inHeader ? account : undefined })
  const body = (
    <>
      {!inHeader && account}
      {busy && !page.account.user && <Text size="xs" tone="subtle">Working…</Text>}
      {(problem ?? page.problem) && <Text testId="problem" tone="danger">{(problem ?? page.problem)!}</Text>}
      {page.notice && <Text testId="said" tone="muted">{page.notice}</Text>}
      {page.form ? (
        <ProjectForm key={String(page.form.editing)} form={page.form} shared={shared} />
      ) : page.open ? (
        <ProjectView project={page.open} shared={shared} />
      ) : (
        page.connected && front
      )}
      {confirm.box}
    </>
  )
  // Inside Home's scroller this is one block, so what is above the front (the account, a problem) needs room of its own.
  if (embedded) return <div style={{ display: 'flex', flexDirection: 'column', gap: 16, flexShrink: 0 }}>{body}</div>
  return (
    <Scroll span={10}>
      <Text testId="explore-title" size="lg" weight={500}>Explore</Text>
      {body}
    </Scroll>
  )
}
