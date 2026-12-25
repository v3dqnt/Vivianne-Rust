// The Reviews page's developer pieces, drawn offscreen over a stand-in repository: pull requests by what they need, the
// one-line "can this merge?", findings on the diff, a pending review shown whole before it is posted, a failed check
// sent to Vivianne, and the page's keys. GitHub, a model and the disk are never touched.
import { expect, test } from 'bun:test'
import type { PullDetail } from '../../bridge'
import { createKeys } from '../shell/keys'
import { mount } from '../../ui/harness'
import { Reviews } from './Reviews'
import type { Memory, ReviewsDeveloper, ReviewsRepository } from './store'

const diff = 'diff --git a/login.rs b/login.rs\n--- a/login.rs\n+++ b/login.rs\n@@ -1 +1 @@\n-wait(60)\n+wait(5)\n'
const extra = { added: 1, removed: 1, files: 1, checks: 'passing', decision: 'none', mergeable: 'yes', requested: false, mine: false } as const

function standIn(over: { failing?: boolean } = {}) {
  const calls: unknown[][] = []
  const rows = [
    { number: 7, title: 'Fix the login timeout', state: 'open' as const, author: 'sam', updated: '2 hours ago', branch: 'fix-login', extra: { ...extra, requested: true } },
    { number: 8, title: 'Mine, with a failing check', state: 'open' as const, author: 'me', updated: '1 hour ago', branch: 'mine', extra: { ...extra, mine: true, checks: 'failing' as const } },
    { number: 9, title: 'A draft', state: 'draft' as const, author: 'me', updated: '1 day ago', branch: 'wip', extra: { ...extra, mine: true } },
  ]
  const detail = (number: number): PullDetail => ({
    pull: { number, title: rows.find(r => r.number === number)?.title ?? '', state: 'open', url: 'https://github.com/o/r/pull/7', author: 'sam', opened: 'yesterday', commits: 1, head: 'fix-login', sha: '0123456789abcdef0123456789abcdef01234567', base: 'main', added: 1, removed: 1, body: 'It waited too long. Closes #12', mergeState: 'clean' },
    verdict: { approved: [], changes: [] },
    reviews: { rows: [{ id: 1, who: 'kim', when: 'today', text: 'Looks close.' }], problem: null },
    files: { rows: [{ name: 'login.rs', status: 'modified', added: 1, removed: 1, diff }], problem: null },
    checks: { rows: [{ id: 2, name: 'unit-tests', status: 'completed', conclusion: over.failing === false ? 'success' : 'failure', took: '2m', url: 'https://github.com/o/r/runs/2' }], problem: null },
  })
  const repo = {
    pulls: async () => ({ rows, capped: false, viewer: 'me' }),
    pull: async (number: number) => detail(number),
    checkOut: async (branch: string) => (calls.push(['checkOut', branch]), 'Checked out.'),
    setPullOpen: async () => {},
    comment: async () => {},
    prepareMerge: async () => ({ headline: 'h', body: 'b', removed: 0, leftAlone: null }),
    merge: async () => 'Merged.',
    reviewPane: async () => ({ automatic: false, reviewerChosen: true, running: false, guides: true, found: { reviewer: 'demo', stale: false, standing: 'Reviewed by demo.', failed: null, findings: [{ severity: 'High', location: 'login.rs:1', text: 'The wait is too short.', path: 'login.rs', line: 1 }, { severity: 'Low', location: 'everywhere', text: 'General remark.', path: null, line: null }] } }),
    startReview: async () => {},
    stopReview: async () => {},
    sendFindings: async () => ({ thread: 't', text: 'x', said: 'x' }),
    explain: async () => 'It shortens the wait.',
  } as unknown as ReviewsRepository
  const dev: ReviewsDeveloper = {
    handover: async ask => (calls.push(['handover', ask]), { text: `Message for ${ask.kind}\n> quoted`, said: 'Sent it.' }),
    submitReview: async (id, review) => (calls.push(['submitReview', id, review]), 'Reviewed #7 with 1 line comment.'),
  }
  const kept = new Map<string, unknown>()
  const memory: Memory = { get: <T,>(scope: string) => (kept.get(scope) as T | undefined) ?? null, put: (scope, value) => void (value === null ? kept.delete(scope) : kept.set(scope, value)) }
  const sent: unknown[][] = []
  const send = { current: 't-now', to: async (target: 'current' | 'new', text: string, plan?: boolean) => void sent.push([target, text, plan]) }
  return { repo, dev, memory, calls, sent, send, kept }
}

test('pull requests are listed by what they need, and each row says its standing in words', async () => {
  const { repo, dev, memory } = standIn()
  const screen = await mount(<Reviews repository={repo} developer={dev} memory={memory} deliver={async () => {}} />)
  await screen.shows('Needs your review (1)')
  expect(screen.said()).toContain('Yours to fix (1)')
  expect(screen.said()).toContain('Drafts (1)')
  expect(screen.said()).toContain('checks failing')
  expect(screen.said()).toContain('+1 −1 · 1 file')
  screen.unmount()
}, 60_000)

test('a failed check is on the merge line, and its next step sends it to Vivianne only after the person chooses', async () => {
  const { repo, dev, memory, calls, sent, send } = standIn()
  const screen = await mount(<Reviews repository={repo} developer={dev} memory={memory} send={send} deliver={async () => {}} />)
  await screen.press('pull-8')
  await screen.shows('Not ready to merge')
  expect(screen.said()).toContain('1 of 1 checks failed')
  expect(screen.said()).toContain('Fix the failed check with Vivianne')
  await screen.press('next-step')
  await screen.shows('This is what will be sent.')
  expect(calls.find(call => call[0] === 'handover')?.[1]).toMatchObject({ kind: 'check', number: 8, id: 2, name: 'unit-tests', conclusion: 'failure' })
  // Nothing is sent before the press, and the choice is the person's.
  expect(sent).toEqual([])
  await screen.press('send-target-new')
  await screen.press('send-go')
  await screen.until(() => sent.length === 1)
  expect(sent[0]).toEqual(['new', 'Message for check\n> quoted', undefined])
  await screen.shows('Sent it.')
  screen.unmount()
}, 60_000)

test('the reviewer\'s findings are under their lines in Files changed, a dismissal holds, and a finding that points nowhere stays in the summary', async () => {
  const { repo, dev, memory, kept } = standIn()
  const screen = await mount(<Reviews repository={repo} developer={dev} memory={memory} keep="/work/dev" deliver={async () => {}} />)
  await screen.press('pull-7')
  await screen.shows('General remark.')
  expect(screen.said()).not.toContain('The wait is too short.')
  await screen.press('tab-files')
  await screen.shows('The wait is too short.')
  await screen.press('finding-dismiss-login.rs-0')
  await screen.until(async () => !screen.said().includes('The wait is too short.'))
  expect([...kept.keys()]).toContain('dismissed pull /work/dev 7')
  screen.unmount()
}, 60_000)

test('comments on lines are held until the review is submitted, and the box shows them whole first', async () => {
  const { repo, dev, memory, calls, kept } = standIn()
  const screen = await mount(<Reviews repository={repo} developer={dev} memory={memory} keep="/work/pend" deliver={async () => {}} />)
  await screen.press('pull-7')
  await screen.press('tab-files')
  await screen.press('pick-line-1')
  await screen.type('line-note', 'w h y')
  await screen.press('line-hold')
  await screen.until(() => screen.there('pending-card'))
  expect(calls.some(call => call[0] === 'submitReview')).toBe(false)
  expect((kept.get('pending pull /work/pend 7') as { comments: unknown[] }).comments).toEqual([{ path: 'login.rs', line: 1, body: 'why' }])

  await screen.press('review-submit')
  await screen.shows('login.rs:1')
  expect(screen.said()).toContain('1 comment on lines')
  expect(screen.said()).toContain('It is posted as a comment')
  expect(calls.some(call => call[0] === 'submitReview')).toBe(false)
  await screen.press('submit-event-requestChanges')
  await screen.type('submit-body', 'f i x')
  await screen.press('submit-go')
  await screen.until(() => calls.some(call => call[0] === 'submitReview'))
  expect(calls.find(call => call[0] === 'submitReview')).toEqual(['submitReview', 7, { event: 'requestChanges', body: 'fix', head: '0123456789abcdef0123456789abcdef01234567', comments: [{ path: 'login.rs', line: 1, body: 'why' }] }])
  await screen.until(() => !kept.has('pending pull /work/pend 7'))
  screen.unmount()
}, 90_000)

test('a viewed tick holds only while the diff is the one looked at, and the count says how many', async () => {
  const { repo, dev, memory, kept } = standIn()
  let now = diff
  const changing = { ...repo, pull: async (n: number) => ({ ...(await repo.pull(n)), files: { rows: [{ name: 'login.rs', status: 'modified', added: 1, removed: 1, diff: now }], problem: null } }) } as ReviewsRepository
  const screen = await mount(<Reviews repository={changing} developer={dev} memory={memory} keep="/work/view" deliver={async () => {}} />)
  await screen.press('pull-7')
  await screen.press('tab-files')
  await screen.shows('0 of 1 viewed')
  await screen.press('viewed-login.rs')
  await screen.shows('1 of 1 viewed')
  expect(Object.keys(kept.get('viewed pull /work/view 7') as object)).toEqual(['login.rs'])
  // The file changes on GitHub; reading the pull request again takes the tick off.
  now = diff.replace('wait(5)', 'wait(6)')
  await screen.press('reread')
  await screen.press('tab-files')
  await screen.until(() => screen.said().includes('0 of 1 viewed'))
  screen.unmount()
}, 90_000)

test('the page\'s keys move, open and search, and do nothing while a box has the focus', async () => {
  const { repo, dev, memory } = standIn()
  const keys = createKeys()
  const screen = await mount(<Reviews repository={repo} developer={dev} memory={memory} keys={keys} deliver={async () => {}} />, 1100, 800, { onKeyDown: keys.press })
  await screen.shows('Needs your review (1)')
  // Typing in the search box: a j there is a letter, not a key of the page.
  await screen.type('pull-search', 'f')
  keys.press({ key: 'j' } as never)
  await Bun.sleep(150)
  expect(screen.said()).toContain('Pick a pull request.')
  // Pressing elsewhere takes the focus out of the box, and then j moves.
  await screen.press('refresh')
  keys.press({ key: 'j' } as never)
  await screen.shows('Not ready to merge')
  keys.press({ key: '?' } as never)
  await screen.shows('Keys on this page')
  screen.unmount()
}, 90_000)
