// Issues drawn offscreen over a stand-in: GitHub and Linear are never asked.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Issues, type IssuesRepository } from './Issues'

test('an issue is read and commented on', async () => {
  const said: unknown[][] = []
  const row = { number: 3, title: 'The timer drifts', open: true, author: 'sam', comments: 0, updated: 'today', labels: [] }
  const repo: IssuesRepository = {
    issues: async () => ({ rows: [row], capped: false }),
    issue: async () => ({ row, url: 'https://example.com/3', opened: 'yesterday', body: 'It loses a second.', comments: [], problem: null }),
    createIssue: async () => 4,
    setIssueOpen: async () => {},
    comment: async (id, text) => void said.push([id, text]),
  }
  const screen = await mount(<Issues repository={repo} linear={{ connected: async () => false, assigned: async () => ({ issues: [], more: false }) }} />)
  await screen.press('issue-3')
  await screen.shows('It loses a second.')
  await screen.type('issue-comment', 'm e')
  await screen.press('issue-comment-keep')
  await screen.until(() => said.length === 1)
  expect(said[0]).toEqual([3, 'me'])
  screen.unmount()
}, 120_000)

test('coming back shows the issues and the one that was open at once, before GitHub answers again', async () => {
  const row = { number: 3, title: 'The timer drifts', open: true, author: 'sam', comments: 0, updated: 'today', labels: [] }
  let reads = 0
  const once = <T,>(value: T) => (++reads <= 2 ? Promise.resolve(value) : new Promise<T>(() => {}))
  const repo: IssuesRepository = {
    issues: () => once({ rows: [row], capped: false }),
    issue: () => once({ row, url: 'https://example.com/3', opened: 'yesterday', body: 'It loses a second.', comments: [], problem: null }),
    createIssue: async () => 4,
    setIssueOpen: async () => {},
    comment: async () => {},
  }
  const linear = { connected: async () => false, assigned: async () => ({ issues: [], more: false }) }
  const first = await mount(<Issues repository={repo} linear={linear} keep="/work/kept" />)
  await first.press('issue-3')
  await first.shows('It loses a second.')
  first.unmount()
  const again = await mount(<Issues repository={repo} linear={linear} keep="/work/kept" />)
  expect(await again.there('issue-3')).toBe(true)
  await again.press('issue-3')
  expect(again.said()).toContain('It loses a second.')
  again.unmount()
}, 120_000)
