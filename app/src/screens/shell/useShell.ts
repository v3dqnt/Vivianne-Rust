// What the window shows, and what the sidebar can do about it.
import { autoImport } from '../../bridge'
import { useCallback, useEffect, useRef, useState } from 'react'
import { useGpuix } from '@gpuix/react'
import type { Sidebar } from '../../bridge'
import type { Page } from './page'
import type { Session } from './session'

export function useShell(session: Session, at: Page = { name: 'home', tab: 'library' }) {
  const { app } = session
  const { renderer } = useGpuix()
  const [sidebar, setSidebar] = useState<Sidebar | null>(null)
  const [page, setPage] = useState<Page>(at)
  const [problem, setProblem] = useState<string | null>(null)
  const asked = useRef(0)
  const lastThread = useRef<string | null>(null)
  if (page.name === 'thread') lastThread.current = page.id

  const read = useCallback(() => {
    const mine = ++asked.current
    app.sidebar().then(
      // An older read that finishes late says nothing.
      next => mine === asked.current && setSidebar(next),
      error => mine === asked.current && setProblem(String(error.message ?? error)),
    )
  }, [app])

  useEffect(() => {
    const stop = session.onUpdate(update => {
      if (update.kind === 'show') setPage({ name: 'thread', id: update.value })
      read()
    })
    read()
    return stop
  }, [session, read])

  // Other agents' sessions for the open project are brought in once, and then listed with its own threads.
  const workspace = sidebar?.workspace
  useEffect(() => {
    if (workspace) autoImport(workspace).then(made => made > 0 && read(), () => {})
  }, [workspace, read])

  useEffect(
    () =>
      session.onFront(id => {
        setPage({ name: 'thread', id })
        renderer?.activateWindow?.()
      }),
    [session, renderer],
  )

  /** Does `work`; what it refuses is shown rather than thrown away. */
  const attempt = (work: () => void) => {
    try {
      setProblem(null)
      work()
    } catch (error) {
      setProblem(error instanceof Error ? error.message : String(error))
    }
    read()
  }

  return {
    session,
    /** The thread last looked at, which may since have been closed. */
    lastThread: () => lastThread.current,
    sidebar,
    page,
    problem,
    dismiss: () => setProblem(null),
    report: setProblem,
    /** Keeps this picture as the project's banner, or takes it away. Why it was refused, if it was. */
    keepBanner: (picture: string | null): string | null => {
      try {
        app.setBanner(picture)
        read()
        return null
      } catch (error) {
        return error instanceof Error ? error.message : String(error)
      }
    },
    go: setPage,
    /** Back to the thread last looked at, or Home when there is none or it was closed. */
    back: () => {
      const id = lastThread.current
      setPage(id && session.thread(id) ? { name: 'thread', id } : { name: 'home', tab: 'library' })
    },
    newThread: () => attempt(() => setPage({ name: 'thread', id: app.newThread() })),
    openThread: (id: string, open: boolean) =>
      attempt(() => {
        if (open) app.goTo(id)
        setPage({ name: 'thread', id: open ? id : app.openSaved(id) })
      }),
    closeThread: (id: string) =>
      attempt(() => {
        const open = sidebar?.open ?? []
        const place = open.findIndex(thread => thread.id === id)
        const left = open.filter(thread => thread.id !== id)
        const beside = left[Math.min(Math.max(place, 0), left.length - 1)]
        session.close(id)
        setPage(current => {
          if ((current.name !== 'thread' && current.name !== 'trace') || current.id !== id) return left.length === 0 && current.name === 'thread' ? { name: 'home', tab: 'library' } : current
          return beside ? { name: 'thread', id: beside.id } : { name: 'home', tab: 'library' }
        })
      }),
    /** Starts a thread in another project; the one it was chosen from makes way if nothing was said in it. */
    switchProject: (folder: string) =>
      attempt(() => setPage({ name: 'thread', id: app.switchProject(folder, page.name === 'thread' ? page.id : undefined) })),
    showFolder: (folder: string) =>
      attempt(() => {
        app.browse(folder)
        setPage({ name: 'home', tab: 'library' })
      }),
  }
}

export type Shell = ReturnType<typeof useShell>
