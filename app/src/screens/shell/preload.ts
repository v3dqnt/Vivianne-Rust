// Reads a project's commits, pull requests, issues and changes before they are asked for, so the first visit to each page is
// as quick as coming back to it. Each read is kept where its page looks first (see `ui/kept.ts`); one that fails is
// left for the page to read and show.
import type { repository } from '../../bridge'
import { issuesFor } from '../issues/Issues'
import { reviewsFor } from '../reviews/Reviews'

type Repository = Pick<ReturnType<typeof repository>, 'pulls' | 'issues'> & Parameters<typeof reviewsFor>[1] & Parameters<typeof issuesFor>[1]

export interface PreloadCalls {
  repository: (folder: string) => Repository
  changes: (folder: string) => { refresh: () => Promise<unknown> }
  history?: (folder: string) => { start: () => Promise<unknown> }
}

/** Starts reading `folder`'s pages; done when every read has come back or failed. */
export async function preload(folder: string, calls: PreloadCalls) {
  const repo = calls.repository(folder)
  await Promise.allSettled([
    reviewsFor(folder, repo, async () => {}).store.readList(),
    issuesFor(folder, repo).store.readList(),
    calls.changes(folder).refresh(),
    calls.history?.(folder).start(),
  ])
}
