// Pictures of the Changes, Reviews and Issues pages over stand-ins, for design review. Skipped unless VIV_SHOTS names a
// folder to write them to. No GitHub, model or key is touched.
import { expect, test } from 'bun:test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { Found, IssueDetail, IssueRow, PullDetail, WorkingPane } from '../bridge'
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

const wait = 'diff --git a/crates/host/src/source/pulls.rs b/crates/host/src/source/pulls.rs\n--- a/crates/host/src/source/pulls.rs\n+++ b/crates/host/src/source/pulls.rs\n@@ -40,6 +40,9 @@ pub fn state_of(pr: &Value) -> State {\n     if !s(pr, "merged_at").is_empty() {\n         State::Merged\n-    } else if s(pr, "state") == "closed" {\n+    } else if s(pr, "state") == "closed" || flag(pr, "locked") {\n         State::Closed\n+    } else if flag(pr, "draft") {\n+        State::Draft\n     } else {\n         State::Open\n     }\n'
const extra = { added: 34, removed: 6, files: 3, checks: 'passing', decision: 'none', mergeable: 'yes', requested: false, mine: false } as const

test.skipIf(!out)('the Reviews page', async () => {
  const rows = [
    { number: 142, title: 'Read the pull request list in one request', state: 'open' as const, author: 'kim', updated: '2 hours ago', branch: 'pulls-graph', extra: { ...extra, requested: true, added: 214, removed: 31, files: 9 } },
    { number: 139, title: 'Keep a draft of a new issue when its box is closed', state: 'open' as const, author: 'vedant', updated: '5 hours ago', branch: 'issue-draft', extra: { ...extra, mine: true, checks: 'failing' as const, decision: 'changes' as const } },
    { number: 137, title: 'Fold lock files in the diff viewer', state: 'open' as const, author: 'vedant', updated: 'yesterday', branch: 'fold-locks', extra: { ...extra, mine: true, decision: 'approved' as const } },
    { number: 133, title: 'Show viewed ticks per file', state: 'open' as const, author: 'vedant', updated: '2 days ago', branch: 'viewed', extra: { ...extra, mine: true, decision: 'required' as const, checks: 'running' as const } },
    { number: 131, title: 'Rework the merge box', state: 'draft' as const, author: 'vedant', updated: '3 days ago', branch: 'merge-box', extra: { ...extra, mine: true } },
    { number: 128, title: 'Bump the toolchain', state: 'open' as const, author: 'ana', updated: '4 days ago', branch: 'toolchain', extra: { ...extra, added: 4, removed: 4, files: 2 } },
  ]
  const detail: PullDetail = {
    pull: { number: 139, title: rows[1]!.title, state: 'open', url: 'https://github.com/vedantxyx/vivianne/pull/139', author: 'vedant', opened: '1 day ago', commits: 4, head: 'issue-draft', sha: '0123456789abcdef0123456789abcdef01234567', base: 'main', added: 34, removed: 6, body: 'Keeps what was typed in a new issue when the box is closed.\n\nCloses #118', mergeState: 'clean' },
    verdict: { approved: [], changes: ['kim'] },
    reviews: { rows: [{ id: 1, who: 'kim', when: 'requested changes 3 hours ago', text: 'The draft is kept even after the issue is made. Clear it on create.' }], problem: null },
    files: { rows: [{ name: 'crates/host/src/source/pulls.rs', status: 'modified', added: 5, removed: 1, diff: wait }, { name: 'Cargo.lock', status: 'modified', added: 12, removed: 12, diff: 'diff --git a/Cargo.lock b/Cargo.lock\n--- a/Cargo.lock\n+++ b/Cargo.lock\n@@ -1 +1 @@\n-a\n+b\n' }], problem: null },
    checks: { rows: [{ id: 1, name: 'cargo test', status: 'completed', conclusion: 'failure', took: '4m 12s', url: 'https://github.com/vedantxyx/vivianne/runs/1' }, { id: 2, name: 'clippy', status: 'completed', conclusion: 'success', took: '2m', url: 'https://github.com/vedantxyx/vivianne/runs/2' }], problem: null },
  }
  const found: Found = { reviewer: 'reviewer-model', stale: false, standing: 'Reviewed by reviewer-model.', failed: null, findings: [
    { severity: 'High', location: 'crates/host/src/source/pulls.rs:44', text: 'A locked pull request is now shown as closed, so a locked one that is still open cannot be merged from the list.', path: 'crates/host/src/source/pulls.rs', line: 44 },
    { severity: 'Low', location: 'everywhere', text: 'The new states have no test.', path: null, line: null },
  ] }
  const repo = {
    pulls: async () => ({ rows, capped: false, viewer: 'vedant' }),
    pull: async () => detail,
    reviewPane: async () => ({ automatic: false, reviewerChosen: true, running: false, guides: true, found }),
  } as unknown as ReviewsRepository
  const screen = await mount(<Reviews repository={repo} developer={{ handover: async () => ({ text: '', said: '' }), submitReview: async () => '' }} memory={none} deliver={async () => {}} />, 1280, 820)
  await screen.shows('Needs your review (1)')
  await screen.press('pull-139')
  await screen.shows('Not ready to merge')
  await shot(screen, 'reviews-summary')
  await screen.press('tab-files')
  await screen.shows('A locked pull request is now shown as closed')
  await screen.press('pick-line-44')
  await screen.type('line-note', 'S h o u l d space t h i s space w a i t ?')
  await shot(screen, 'reviews-files')
  screen.unmount()
}, 90_000)

test.skipIf(!out)('the Changes page', async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-shot-changes-'))
  const git = (...args: string[]) => expect(Bun.spawnSync(['git', ...args], { cwd: root }).exitCode).toBe(0)
  git('init', '-q', '-b', 'main')
  git('config', 'user.name', 'Test')
  git('config', 'user.email', 'test@example.com')
  writeFileSync(join(root, 'login.rs'), 'fn wait() {\n    sleep(60);\n}\n')
  writeFileSync(join(root, 'config.rs'), 'const NAME: &str = "app";\n')
  git('add', '-A')
  git('commit', '-q', '-m', 'Start')
  writeFileSync(join(root, 'login.rs'), 'fn wait() {\n    console_log("waiting");\n    sleep(5);\n}\n')
  writeFileSync(join(root, 'config.rs'), 'const NAME: &str = "app";\nconst TOKEN: &str = "placeholder";\n')
  writeFileSync(join(root, 'notes.md'), '# Notes\n')
  const found: Found = { reviewer: 'reviewer-model', standing: 'Reviewed by reviewer-model.', failed: null, findings: [
    { severity: 'High', location: 'login.rs:3', text: 'A wait of 5 seconds is shorter than the server needs, so a slow login times out.', path: 'login.rs', line: 3 },
    { severity: 'Medium', location: 'config.rs:2', text: 'A token written into the source will be committed.', path: 'config.rs', line: 2 },
    { severity: 'Low', location: 'everywhere', text: 'The notes file has no content yet.', path: null, line: null },
  ] }
  const pane: WorkingPane = { reviewerChosen: true, running: false, found, outOfDate: [], files: ['login.rs', 'config.rs', 'notes.md'], reviewed: { 'login.rs': 'a', 'config.rs': 'b', 'notes.md': 'c' } }
  const dev = {
    workingPane: async () => pane,
    workingReview: async () => {},
    workingStop: async () => {},
    inspect: async () => ({ marks: { 'login.rs': 'a', 'config.rs': 'b', 'notes.md': 'c' }, scan: { debug: [{ path: 'login.rs', line: 2, kind: 'a console.log' }], secrets: [{ path: 'config.rs', line: 2, kind: 'a password or key written into the code' }], more: false } }),
    handover: async () => ({ text: 'x', said: 'x' }),
  }
  const screen = await mount(<Changes root={root} onOpenPull={() => {}} developer={dev} memory={none} send={{ current: null, to: async () => {} }} />, 1280, 820)
  await screen.shows('notes.md')
  await screen.press('work-login.rs')
  await screen.until(() => screen.there('finding-d0'))
  await shot(screen, 'changes')
  await screen.press('pick-line-2')
  await screen.type('ask-note', 'W h y space c o n s o l e ?')
  await shot(screen, 'changes-ask')
  screen.unmount()
}, 90_000)

test.skipIf(!out)('the Issues page', async () => {
  const label = (name: string, color: string) => ({ name, color })
  const row = (number: number, title: string, over: Partial<IssueRow>): IssueRow => ({ number, title, open: true, author: 'kim', comments: 2, updated: '3 hours ago', labels: [], assignees: [], createdAt: '2026-01-01T00:00:00Z', updatedAt: `2026-02-0${number % 9}T00:00:00Z`, linked: { pulls: [], branches: [] }, ...over })
  const rows = [
    row(118, 'Keep a draft of a new issue when its box is closed', { labels: [label('enhancement', '0e8a16'), label('priority: high', 'b60205')], assignees: ['vedant'], linked: { pulls: [{ number: 139, title: 'Keep a draft', state: 'open' }], branches: ['issue-118-keep-a-draft'] } }),
    row(121, 'The pull request list is slow with many rows', { labels: [label('bug', 'd73a4a'), label('priority: urgent', 'b60205')], assignees: ['kim'] }),
    row(124, 'Fold lock files in the diff viewer', { labels: [label('enhancement', '0e8a16')], linked: { pulls: [{ number: 137, title: 'Fold lock files', state: 'open' }], branches: [] } }),
    row(126, 'Typo in the sign-in message', { labels: [label('docs', '0075ca'), label('priority: low', 'fbca04')] }),
    row(127, 'Release notes for 0.9', { open: false, labels: [label('docs', '0075ca')] }),
  ]
  const detail = (number: number): IssueDetail => ({ row: rows.find(r => r.number === number)!, url: `https://github.com/vedantxyx/vivianne/issues/${number}`, opened: '2 days ago', body: 'When the new issue box is closed, what was written is lost.\n\nIt should come back when the box is opened again.', comments: [{ id: 1, who: 'kim', when: 'yesterday', text: 'I can reproduce this on Windows.' }], problem: null, linked: rows.find(r => r.number === number)?.linked })
  const repo = { issues: async (closed: boolean) => ({ rows: rows.filter(r => r.open !== closed), capped: false, viewer: 'vedant' }), issue: async (n: number) => detail(n), createIssue: async () => 1, setIssueOpen: async () => {}, comment: async () => {} }
  const dev = { handover: async () => ({ text: '', said: '' }), createIssueWith: async () => 1, editIssue: async () => {}, labels: async () => [...new Map(rows.flatMap(r => r.labels).map(l => [l.name, l])).values()], assignable: async () => ['vedant', 'kim'], makeLabel: async () => {}, branchName: (n: number) => `issue-${n}-keep-a-draft`, startBranch: async () => '' }
  const linear = { connected: async () => true, assigned: async () => ({ issues: [{ identifier: 'ENG-31', title: 'Export the audit log', url: 'https://linear.app/team/issue/ENG-31', state: 'In progress', priority: 'High' }], more: false }) }
  const screen = await mount(<Issues repository={repo} developer={dev} linear={linear} memory={none} />, 1280, 820)
  await screen.shows('Keep a draft of a new issue')
  await screen.press('issue-118')
  await screen.shows('Linked pull requests')
  await shot(screen, 'issues-list')
  await screen.press('issues-view-board')
  await screen.press('back-to-board')
  await screen.shows('In progress (')
  await shot(screen, 'issues-board')
  screen.unmount()
}, 90_000)
