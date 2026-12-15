// Reading a project's pages ahead: after it, each page opens with what was read, before anything answers again.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Issues, type IssuesRepository } from '../issues/Issues'
import { Reviews } from '../reviews/Reviews'
import type { ReviewsRepository } from '../reviews/store'
import { preload } from './preload'

test('a project read ahead opens its pull requests and issues at once', async () => {
  const folder = '/work/ahead'
  let reads = 0
  const once = <T,>(value: T) => (++reads <= 2 ? Promise.resolve(value) : new Promise<T>(() => {}))
  const pull = { number: 7, title: 'Fix the login timeout', state: 'open', author: 'sam', updated: 'today', branch: 'fix' }
  const issue = { number: 3, title: 'The timer drifts', open: true, author: 'sam', comments: 0, updated: 'today', labels: [] }
  const repo = {
    pulls: () => once({ rows: [pull], capped: false }),
    issues: () => once({ rows: [issue], capped: false }),
  } as unknown as ReviewsRepository & IssuesRepository
  let refreshed = 0
  await preload(folder, { repository: () => repo, changes: () => ({ refresh: async () => void refreshed++ }) })
  expect(refreshed).toBe(1)

  const reviews = await mount(<Reviews repository={repo} keep={folder} deliver={async () => {}} />)
  expect(await reviews.there('pull-7')).toBe(true)
  reviews.unmount()
  const linear = { connected: async () => false, assigned: async () => ({ issues: [], more: false }) }
  const issues = await mount(<Issues repository={repo} linear={linear} keep={folder} />)
  expect(await issues.there('issue-3')).toBe(true)
  issues.unmount()
}, 120_000)
