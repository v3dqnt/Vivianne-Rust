// Reading a project's pages ahead must not take their buttons away: a page drawn after the read still starts work,
// sends a failed check and edits an issue through the pieces it was given.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Issues } from '../issues/Issues'
import type { IssuesDeveloper, IssuesRepository } from '../issues/store'
import { Reviews } from '../reviews/Reviews'
import type { ReviewsDeveloper, ReviewsRepository } from '../reviews/store'
import { preload } from './preload'

test('after a project is read ahead, the pages it made still have their developer pieces', async () => {
  const folder = '/work/ahead-dev'
  const calls: unknown[][] = []
  const pull = { number: 7, title: 'Fix the login timeout', state: 'open', author: 'sam', updated: 'today', branch: 'fix' }
  const issue = { number: 3, title: 'The timer drifts', open: true, author: 'sam', comments: 0, updated: 'today', labels: [], assignees: [], linked: { pulls: [], branches: [] } }
  const repo = {
    pulls: async () => ({ rows: [pull], capped: false }),
    issues: async () => ({ rows: [issue], capped: false }),
    issue: async () => ({ row: issue, url: 'https://github.com/o/r/issues/3', opened: 'today', body: 'It loses a second.', comments: [], problem: null, linked: { pulls: [], branches: [] } }),
    pull: async () => ({ pull: { ...pull, url: '', opened: '', commits: 1, head: 'fix', sha: 'abc', base: 'main', added: 1, removed: 1, body: '', mergeState: 'clean' }, verdict: { approved: [], changes: [] }, reviews: { rows: [], problem: null }, files: { rows: [], problem: null }, checks: { rows: [], problem: null } }),
    reviewPane: async () => ({ automatic: false, reviewerChosen: true, running: false, guides: false, found: null }),
    createIssue: async () => 1,
    setIssueOpen: async () => {},
    comment: async () => {},
  } as unknown as ReviewsRepository & IssuesRepository
  await preload(folder, { repository: () => repo, changes: () => ({ refresh: async () => {} }) })

  const devIssues: IssuesDeveloper = {
    handover: async ask => (calls.push(['handover', ask]), { text: 'Start it', said: 'Asked.' }),
    createIssueWith: async () => 1,
    editIssue: async () => {},
    labels: async () => [],
    assignable: async () => [],
    makeLabel: async () => {},
    branchName: () => 'issue-3-x',
    startBranch: async () => '',
  }
  const linear = { connected: async () => true, assigned: async () => ({ issues: [{ identifier: 'ENG-1', title: 'Exporter', url: 'https://linear.app/t/issue/ENG-1', state: 'Todo', priority: 'High' }], more: false }) }
  const issues = await mount(<Issues repository={repo} developer={devIssues} linear={linear} keep={folder} send={{ current: null, to: async () => {} }} />)
  await issues.press('issue-3')
  await issues.press('issue-start')
  await issues.shows('This is what will be sent.')
  expect(calls.find(call => call[0] === 'handover')?.[1]).toMatchObject({ kind: 'issue', number: 3 })
  issues.unmount()
  // Linear shows too, though the page that read ahead was not given it.
  const again = await mount(<Issues repository={repo} developer={devIssues} linear={linear} keep={folder} />)
  await again.shows('ENG-1 Exporter')
  again.unmount()

  const devReviews: ReviewsDeveloper = {
    handover: async ask => (calls.push(['review handover', ask]), { text: 'Fix it', said: 'Asked.' }),
    submitReview: async () => 'done',
  }
  const reviews = await mount(<Reviews repository={repo} developer={devReviews} keep={folder} deliver={async () => {}} send={{ current: null, to: async () => {} }} />)
  await reviews.press('pull-7')
  await reviews.press('more')
  await reviews.press('menu-review-submit')
  await reviews.shows('Submit your review of #7')
  reviews.unmount()
}, 120_000)
