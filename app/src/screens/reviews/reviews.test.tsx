// The Reviews page drawn offscreen over a stand-in repository: GitHub, and the saved token, are never touched.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Reviews } from './Reviews'
import type { ReviewsDeveloper, ReviewsRepository } from './store'

function standIn() {
  const asked: unknown[][] = []
  const row = { number: 7, title: 'Fix the login timeout', state: 'open' as const, author: 'sam', updated: '2 hours ago', branch: 'fix-login' }
  const repo: ReviewsRepository = {
    pulls: async closed => ({ rows: closed ? [] : [row], capped: false }),
    pull: async () => ({
      pull: { ...row, url: 'https://example.com/7', opened: 'yesterday', commits: 1, head: 'fix-login', sha: 'abc', base: 'main', added: 1, removed: 1, body: 'It waited too long.' },
      reviews: { rows: [{ id: 1, who: 'kim', when: 'today', text: 'Looks close.' }], problem: null },
      files: { rows: [{ name: 'login.rs', status: 'modified', added: 1, removed: 1, diff: 'diff --git a/login.rs b/login.rs\n--- a/login.rs\n+++ b/login.rs\n@@ -1 +1 @@\n-wait(60)\n+wait(5)\n' }], problem: null },
      checks: { rows: [{ id: 2, name: 'unit-tests', status: 'completed', conclusion: 'success', took: '2m', url: '' }], problem: null },
    }),
    checkOut: async (branch, pr) => (asked.push(['checkOut', branch, pr]), 'Checked out fix-login.'),
    setPullOpen: async (id, open) => void asked.push(['setPullOpen', id, open]),
    comment: async (id, text) => void asked.push(['comment', id, text]),
    prepareMerge: async () => ({ headline: 'Fix the login timeout (#7)', body: 'Shorter wait.', removed: 1, leftAlone: null }),
    merge: async (id, headline, body, auto) => (asked.push(['merge', id, headline, body, auto]), 'Merged.'),
    reviewPane: async () => ({ automatic: false, reviewerChosen: true, running: false, guides: false, found: { standing: 'Reviewed by demo.', failed: null, findings: [{ severity: 'High', location: 'login.rs:1', text: 'The wait is too short.' }] } }),
    startReview: async id => void asked.push(['startReview', id]),
    stopReview: async () => {},
    sendFindings: async (id, chosen) => (asked.push(['sendFindings', id, chosen]), { thread: 't1', text: 'Please fix', said: 'Sent 1 finding to the thread.' }),
    explain: async () => 'It shortens the wait.',
  }
  const dev: ReviewsDeveloper = {
    handover: async ask => (asked.push(['handover', ask]), { text: 'Please fix', said: 'Sent 1 finding.' }),
    submitReview: async () => 'done',
  }
  return { repo, asked, dev }
}

test('a pull request is read, commented on, reviewed and merged only after its message is shown', async () => {
  const { repo, asked, dev } = standIn()
  const delivered: unknown[][] = []
  const send = { current: null, to: async (target: 'current' | 'new', text: string) => void delivered.push([target, text]) }
  const screen = await mount(<Reviews repository={repo} developer={dev} send={send} deliver={async () => {}} />)

  await screen.press('pull-7')
  await screen.until(() => screen.said().includes('It waited too long.') && screen.said().includes('Looks close.'))

  await screen.type('comment-box', 'o k')
  await screen.press('comment-send')
  await screen.until(() => asked.some(call => call[0] === 'comment'))
  expect(asked.at(-1)).toEqual(['comment', 7, 'ok'])

  await screen.press('tab-files')
  // A pull request of one small file opens it.
  await screen.until(() => screen.said().includes('Line 1') && screen.said().includes('wait'))

  await screen.press('tab-talk')
  await screen.until(() => screen.said().includes('unit-tests') && screen.said().includes('The wait is too short.'))
  // A finding that points at no line of a changed file stays in the summary; the person sees what will be sent first.
  await screen.press('finding-fix-g0')
  await screen.shows('This is what will be sent.')
  expect(delivered).toEqual([])
  await screen.press('send-go')
  await screen.until(() => screen.said().includes('Sent 1 finding'))
  expect(delivered).toEqual([['new', 'Please fix']])

  await screen.press('more')
  await screen.press('menu-merge')
  await screen.until(() => screen.said().includes('1 agent credit line was taken out'))
  expect(asked.some(call => call[0] === 'merge')).toBe(false)
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  await screen.press('merge-go')
  await screen.until(() => screen.said().includes('Merged.'))
  expect(asked.find(call => call[0] === 'merge')).toEqual(['merge', 7, 'Fix the login timeout (#7)', 'Shorter wait.', false])

  await screen.press('more')
  await screen.press('menu-checkout')
  await screen.until(() => screen.said().includes('Checked out fix-login.'))
  expect(await screen.there('problem')).toBe(false)
  screen.unmount()
}, 60_000)

test('coming back to the page shows its pull requests at once, before GitHub answers again', async () => {
  const { repo } = standIn()
  let reads = 0
  const slow: ReviewsRepository = { ...repo, pulls: closed => (++reads === 1 ? repo.pulls(closed) : new Promise(() => {})) }
  const first = await mount(<Reviews repository={slow} keep="/work/kept" deliver={async () => {}} />)
  await first.until(() => first.there('pull-7'))
  first.unmount()
  const again = await mount(<Reviews repository={slow} keep="/work/kept" deliver={async () => {}} />)
  expect(await again.there('pull-7')).toBe(true)
  expect(reads).toBe(2)
  again.unmount()
}, 120_000)
