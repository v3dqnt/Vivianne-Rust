// Pictures of the Changes, Reviews and Issues pages in the states the main pictures do not show: history, empty,
// failed, signed out, long words, many rows and a narrow window. Skipped unless VIV_SHOTS names a folder. No GitHub,
// model or key is touched.
import { expect, test } from 'bun:test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { IssueDetail, IssueRow, PullDetail } from '../bridge'
import { mount } from '../ui/harness'
import { Changes } from './changes/Changes'
import { Issues } from './issues/Issues'
import { Reviews } from './reviews/Reviews'
import type { ReviewsRepository } from './reviews/store'

const out = process.env.VIV_SHOTS
const none = { get: () => null, put: () => {} }
const shot = async (screen: Awaited<ReturnType<typeof mount>>, name: string) => {
  await Bun.sleep(500)
  screen.renderer.flush()
  await screen.window.screenshot({ path: join(out!, `${name}.png`) })
}
const extra = { added: 34, removed: 6, files: 3, checks: 'passing', decision: 'none', mergeable: 'yes', requested: false, mine: false } as const
const noDev = { handover: async () => ({ text: '', said: '' }), submitReview: async () => '' }

function repository(commits: number, files: number) {
  const root = mkdtempSync(join(tmpdir(), 'viv-shot-states-'))
  const git = (...args: string[]) => expect(Bun.spawnSync(['git', ...args], { cwd: root }).exitCode).toBe(0)
  git('init', '-q', '-b', 'main')
  git('config', 'user.name', 'Test')
  git('config', 'user.email', 'test@example.com')
  for (let i = 0; i < commits; i++) {
    writeFileSync(join(root, `file${i}.txt`), `line ${i}\n`)
    git('add', '-A')
    git('commit', '-q', '-m', i === 0 ? 'A very long subject for a commit that goes on and on about the refactor of the way the sign-in timeout is read from the settings file' : `Commit number ${i}`)
  }
  for (let i = 0; i < files; i++) writeFileSync(join(root, `file${i % Math.max(commits, 1)}-changed-${i}.txt`), `new ${i}\n`)
  return root
}

const quiet = {
  workingPane: async () => ({ reviewerChosen: false, running: false, found: null, outOfDate: [], files: [], reviewed: {} }),
  workingReview: async () => {},
  workingStop: async () => {},
  inspect: async () => ({ marks: {}, scan: { debug: [], secrets: [], more: false } }),
  handover: async () => ({ text: 'x', said: 'x' }),
}

test.skipIf(!out)('Changes: history, many files, narrow, and nothing changed', async () => {
  const busy = repository(4, 24)
  let screen = await mount(<Changes root={busy} onOpenPull={() => {}} developer={quiet as never} memory={none} send={{ current: null, to: async () => {} }} />, 1280, 820)
  await screen.shows('Working tree')
  await shot(screen, 'changes-feed-many')
  await screen.press('lens-timeline')
  await shot(screen, 'changes-timeline')
  screen.unmount()
  screen = await mount(<Changes root={busy} onOpenPull={() => {}} developer={quiet as never} memory={none} send={{ current: null, to: async () => {} }} />, 760, 700)
  await screen.shows('Working tree')
  await shot(screen, 'changes-narrow')
  screen.unmount()
  const clean = repository(2, 0)
  screen = await mount(<Changes root={clean} onOpenPull={() => {}} developer={quiet as never} memory={none} send={{ current: null, to: async () => {} }} />, 1280, 820)
  await screen.shows('Commit number 1')
  await shot(screen, 'changes-clean')
  screen.unmount()
}, 120_000)

test.skipIf(!out)('Reviews: empty, signed out, many rows with long words, narrow', async () => {
  const mk = (rows: unknown[], fail?: string) => ({
    pulls: async () => {
      if (fail) throw new Error(fail)
      return { rows, capped: rows.length > 100, viewer: 'vedant' }
    },
    pull: async () => { throw new Error('GitHub did not answer.') },
    reviewPane: async () => ({ automatic: false, reviewerChosen: false, running: false, guides: false, found: null }),
  }) as unknown as ReviewsRepository
  let screen = await mount(<Reviews repository={mk([])} developer={noDev} memory={none} deliver={async () => {}} />, 1280, 820)
  await screen.shows('No open pull requests')
  await shot(screen, 'reviews-empty')
  screen.unmount()
  screen = await mount(<Reviews repository={mk([], 'You are signed out of GitHub. Sign in under Settings, Source control.')} developer={noDev} memory={none} deliver={async () => {}} />, 1280, 820)
  await screen.shows('signed out')
  await shot(screen, 'reviews-signed-out')
  screen.unmount()
  const rows = Array.from({ length: 120 }, (_, i) => ({
    number: 200 - i,
    title: i % 7 === 0 ? 'A pull request with a title that is far too long to fit on one line of the list, and then goes on some more' : `Change number ${i}`,
    state: i % 11 === 0 ? ('draft' as const) : ('open' as const),
    author: i % 3 === 0 ? 'vedant' : 'kim',
    updated: `${i + 1} hours ago`,
    branch: i % 5 === 0 ? 'feature/a-really-long-branch-name-that-keeps-going-and-going-for-no-good-reason' : `branch-${i}`,
    extra: { ...extra, mine: i % 3 === 0, checks: i % 4 === 0 ? ('failing' as const) : ('passing' as const), decision: i % 6 === 0 ? ('changes' as const) : ('none' as const) },
  }))
  screen = await mount(<Reviews repository={mk(rows)} developer={noDev} memory={none} deliver={async () => {}} />, 1280, 820)
  await screen.shows('Change number')
  await shot(screen, 'reviews-many')
  screen.unmount()
  const detail: PullDetail = {
    pull: { number: 200, title: rows[0]!.title, state: 'merged', url: 'https://github.com/o/r/pull/200', author: 'vedant', opened: '1 day ago', commits: 1, head: rows[0]!.branch, sha: '0123456789abcdef0123456789abcdef01234567', base: 'main', added: 1, removed: 0, body: '', mergeState: 'clean' },
    verdict: { approved: [], changes: [] },
    reviews: { rows: [], problem: null },
    files: { rows: [{ name: 'assets/logo.png', status: 'added', added: 0, removed: 0, diff: null }], problem: null },
    checks: { rows: [], problem: null },
  }
  const one = { ...mk(rows), pull: async () => detail } as unknown as ReviewsRepository
  screen = await mount(<Reviews repository={one} developer={noDev} memory={none} deliver={async () => {}} at={200} />, 760, 700)
  await screen.shows('No description')
  await shot(screen, 'reviews-narrow-merged')
  await screen.press('tab-files')
  await shot(screen, 'reviews-narrow-binary')
  screen.unmount()
}, 120_000)

test.skipIf(!out)('Issues: empty, failed, many rows picking several, a closed issue with long words, narrow', async () => {
  const label = (name: string) => ({ name, color: '0e8a16' })
  const row = (number: number, title: string, over: Partial<IssueRow> = {}): IssueRow => ({ number, title, open: true, author: 'kim', comments: 2, updated: '3 hours ago', labels: [label('enhancement')], assignees: [], createdAt: '2026-01-01T00:00:00Z', updatedAt: '2026-02-01T00:00:00Z', linked: { pulls: [], branches: [] }, ...over })
  const dev = { handover: async () => ({ text: '', said: '' }), createIssueWith: async () => 1, editIssue: async () => {}, labels: async () => [label('enhancement'), label('bug')], assignable: async () => ['vedant', 'kim'], makeLabel: async () => {}, branchName: (n: number) => `issue-${n}`, startBranch: async () => '' }
  const linear = { connected: async () => false, assigned: async () => ({ issues: [], more: false }) }
  const repoOf = (rows: IssueRow[], fail?: string) => ({
    issues: async () => {
      if (fail) throw new Error(fail)
      return { rows, capped: false, viewer: 'vedant' }
    },
    issue: async (n: number): Promise<IssueDetail> => ({ row: rows.find(r => r.number === n)!, url: `https://github.com/o/r/issues/${n}`, opened: '2 days ago', body: 'x'.repeat(400), comments: [], problem: null, linked: { pulls: [], branches: [] } }),
    createIssue: async () => 1,
    setIssueOpen: async () => {},
    comment: async () => {},
  })
  let screen = await mount(<Issues repository={repoOf([]) as never} developer={dev as never} linear={linear} memory={none} />, 1280, 820)
  await screen.shows('No open issues')
  await shot(screen, 'issues-empty')
  screen.unmount()
  screen = await mount(<Issues repository={repoOf([], 'GitHub did not answer. Check the network.') as never} developer={dev as never} linear={linear} memory={none} />, 1280, 820)
  await screen.shows('did not answer')
  await shot(screen, 'issues-error')
  screen.unmount()
  const many = Array.from({ length: 140 }, (_, i) => row(500 - i, i % 9 === 0 ? 'An issue whose title runs on and on far beyond the width of the list so that it has to be cut with an ellipsis' : `Issue number ${i}`, { labels: i % 2 ? [label('bug')] : [label('enhancement'), label('priority: high')], assignees: i % 4 === 0 ? ['vedant'] : [] }))
  screen = await mount(<Issues repository={repoOf(many) as never} developer={dev as never} linear={linear} memory={none} />, 1280, 820)
  await screen.shows('Issue number 1')
  await screen.press('issue-select')
  await screen.press('tick-issue-500')
  await shot(screen, 'issues-many-picking')
  screen.unmount()
  const closed = [row(7, 'Closed: ' + 'long '.repeat(30), { open: false, assignees: ['vedant'] })]
  screen = await mount(<Issues repository={repoOf(closed) as never} developer={dev as never} linear={linear} memory={none} at={7} />, 760, 700)
  await screen.shows('Reopen issue')
  await shot(screen, 'issues-narrow-closed')
  screen.unmount()
}, 120_000)
