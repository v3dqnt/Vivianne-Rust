// Reads a project's pull requests, issues and changes before they are asked for, so the first visit to each page is
// as quick as coming back to it. Each read is kept where its page looks first (see `ui/kept.ts`); one that fails is
// left for the page to read and show.
import type { repository } from '../../bridge'
import { reviewsFor } from '../reviews/Reviews'
import { remember } from '../../ui/kept'

type Repository = Pick<ReturnType<typeof repository>, 'pulls' | 'issues'> & Parameters<typeof reviewsFor>[1]

export interface PreloadCalls {
  repository: (folder: string) => Repository
  changes: (folder: string) => { refresh: () => Promise<unknown> }
}

/** Starts reading `folder`'s pages; done when every read has come back or failed. */
export async function preload(folder: string, calls: PreloadCalls) {
  const repo = calls.repository(folder)
  await Promise.allSettled([
    reviewsFor(folder, repo, async () => {}).store.readList(),
    // The name `Issues` reads its open issues under: its `keep`, then its key.
    Promise.resolve(repo.issues(false)).then(value => remember(`issues ${folder} false`, value)),
    calls.changes(folder).refresh(),
  ])
}
