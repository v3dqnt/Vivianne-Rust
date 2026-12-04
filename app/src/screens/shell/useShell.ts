// What the window shows, and what the sidebar can do about it.
import { useCallback, useEffect, useRef, useState } from 'react'
import type { Sidebar } from '../../bridge'
import type { Page } from './page'
import type { Session } from './session'

export function useShell(session: Session) {
  const { app } = session
  const [sidebar, setSidebar] = useState<Sidebar | null>(null)
  const [page, setPage] = useState<Page>({ name: 'home' })
  const [problem, setProblem] = useState<string | null>(null)
  const asked = useRef(0)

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
      if (update.kind === 'opened') setPage({ name: 'thread', id: update.value })
      read()
    })
    read()
    return stop
  }, [session, read])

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
    newThread: () => attempt(() => setPage({ name: 'thread', id: app.newThread() })),
    openThread: (id: string, open: boolean) =>
      attempt(() => {
        if (open) app.goTo(id)
        setPage({ name: 'thread', id: open ? id : app.openSaved(id) })
      }),
    closeThread: (id: string) =>
      attempt(() => {
        session.close(id)
        setPage(current => (current.name === 'thread' && current.id === id ? { name: 'home' } : current))
      }),
    showFolder: (folder: string) =>
      attempt(() => {
        app.browse(folder)
        setPage({ name: 'home' })
      }),
  }
}

export type Shell = ReturnType<typeof useShell>
