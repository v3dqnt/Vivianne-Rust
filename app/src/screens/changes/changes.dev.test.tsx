// The Changes page's review before a commit, drawn offscreen over a real repository in a temporary folder and a
// stand-in for the reviewer, the scan and the thread. No model is asked, and no key or token is read.
import { expect, test } from 'bun:test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { Found, WorkingPane } from '../../bridge'
import { createKeys } from '../shell/keys'
import { mount } from '../../ui/harness'
import { Changes } from './Changes'
import type { Developer, Memory } from './store'

function repositoryWithChanges() {
  const root = mkdtempSync(join(tmpdir(), 'viv-changes-dev-'))
  const git = (...args: string[]) => expect(Bun.spawnSync(['git', ...args], { cwd: root }).exitCode).toBe(0)
  git('init', '-q', '-b', 'main')
  git('config', 'user.name', 'Test')
  git('config', 'user.email', 'test@example.com')
  writeFileSync(join(root, 'a.txt'), 'first line\n')
  git('add', '-A')
  git('commit', '-q', '-m', 'Start')
  writeFileSync(join(root, 'a.txt'), 'second line\n')
  writeFileSync(join(root, 'new.txt'), 'fresh\n')
  return root
}

const found: Found = {
  reviewer: 'demo',
  standing: 'Reviewed by demo.',
  failed: null,
  findings: [
    { severity: 'High', location: 'a.txt:1', text: 'The second line is wrong.', path: 'a.txt', line: 1 },
    { severity: 'Low', location: 'everywhere', text: 'A general remark.', path: null, line: null },
  ],
}

function standIn() {
  const calls: unknown[][] = []
  let pane: WorkingPane = { reviewerChosen: true, running: false, found: null, outOfDate: [], files: [], reviewed: {} }
  let marks: Record<string, string> = { 'a.txt': 'm1', 'new.txt': 'm2' }
  const dev: Developer = {
    workingPane: async () => pane,
    workingReview: async (files, thread) => {
      calls.push(['workingReview', files, thread])
      pane = { ...pane, found, files: files.length ? files : ['a.txt', 'new.txt'], reviewed: { ...marks } }
    },
    workingStop: async () => {},
    inspect: async () => ({ marks: { ...marks }, scan: { debug: [{ path: 'a.txt', line: 1, kind: 'a console.log' }], secrets: [{ path: 'new.txt', line: 1, kind: 'an access token or key' }], more: false } }),
    handover: async ask => (calls.push(['handover', ask]), { text: `A message about ${ask.kind}\n> quoted`, said: 'Sent it.' }),
  }
  const kept = new Map<string, unknown>()
  const memory: Memory = { get: <T,>(scope: string) => (kept.get(scope) as T | undefined) ?? null, put: (scope, value) => void (value === null ? kept.delete(scope) : kept.set(scope, value)) }
  const sent: unknown[][] = []
  const send = { current: 't-now', to: async (target: 'current' | 'new', text: string, plan?: boolean) => void sent.push([target, text, plan]) }
  return { dev, memory, calls, sent, send, kept, setMarks: (next: Record<string, string>) => void (marks = next) }
}

test('only the ticked files are reviewed, findings are grouped by severity, and a finding goes to Vivianne only after the person chooses', async () => {
  const root = repositoryWithChanges()
  const { dev, memory, calls, sent, send } = standIn()
  const screen = await mount(<Changes root={root} onOpenPull={() => {}} developer={dev} memory={memory} send={send} />)
  await screen.shows('new.txt')
  await screen.press('tick-a.txt')
  await screen.press('review-open')
  await screen.until(() => screen.there('group-High'))
  expect(calls.find(call => call[0] === 'workingReview')).toEqual(['workingReview', ['a.txt'], 't-now'])
  expect(screen.said()).toContain('High (1)')
  expect(screen.said()).toContain('Low (1)')
  expect(screen.said()).toContain('The second line is wrong.')

  // The diff shows the finding under its line.
  await screen.press('work-a.txt')
  await screen.until(() => screen.there('finding-d0'))
  await screen.press('fix-all')
  await screen.shows('This is what will be sent.')
  expect(sent).toEqual([])
  expect([...calls].reverse().find(call => call[0] === 'handover')?.[1]).toMatchObject({ kind: 'findings', subject: 'the uncommitted changes', reviewer: 'demo' })
  await screen.press('send-go')
  await screen.until(() => sent.length === 1)
  expect(sent[0]).toEqual(['current', 'A message about findings\n> quoted', undefined])
  screen.unmount()
}, 90_000)

test('the strip says where a secret looks to be and what it looks like, and the commit button stays', async () => {
  const root = repositoryWithChanges()
  const { dev, memory } = standIn()
  const screen = await mount(<Changes root={root} onOpenPull={() => {}} developer={dev} memory={memory} />)
  await screen.until(() => screen.there('ready-secrets'))
  expect(screen.said()).toContain('new.txt:1, an access token or key')
  expect(screen.said()).toContain('1 line of debugging left behind')
  expect(screen.said()).toContain('This only warns. You can still commit.')
  expect(await screen.there('commit-open')).toBe(true)
  screen.unmount()
}, 60_000)

test('editing a reviewed file marks its findings out of date, and a dismissed finding is not open', async () => {
  const root = repositoryWithChanges()
  const { dev, memory, setMarks, kept } = standIn()
  const screen = await mount(<Changes root={root} onOpenPull={() => {}} developer={dev} memory={memory} />)
  await screen.shows('new.txt')
  await screen.press('review-open')
  await screen.until(() => screen.there('finding-0'))
  expect(screen.said()).not.toContain('Out of date')
  // The file is edited: git sees it change, and the review is read against the new diff.
  setMarks({ 'a.txt': 'm1b', 'new.txt': 'm2' })
  writeFileSync(join(root, 'a.txt'), 'third line\n')
  await screen.until(() => screen.said().includes('Out of date'))
  await screen.press('finding-dismiss-0')
  await screen.until(async () => !(await screen.there('finding-0')))
  expect(kept.get(`dismissed changes ${root}`)).toHaveLength(1)
  screen.unmount()
}, 90_000)

test('a line of the diff is asked about with a note, and the note is the person\'s own words in the message', async () => {
  const root = repositoryWithChanges()
  const { dev, memory, calls, sent, send } = standIn()
  const screen = await mount(<Changes root={root} onOpenPull={() => {}} developer={dev} memory={memory} send={send} />)
  await screen.shows('new.txt')
  await screen.press('work-a.txt')
  await screen.press('pick-line-1')
  await screen.type('ask-note', 'w h y')
  await screen.press('ask-send')
  await screen.shows('This is what will be sent.')
  expect([...calls].reverse().find(call => call[0] === 'handover')?.[1]).toEqual({ kind: 'line', path: 'a.txt', line: 1, code: 'second line', note: 'why' })
  await screen.press('send-target-new')
  await screen.press('send-go')
  await screen.until(() => sent.length === 1)
  expect(sent[0]![0]).toBe('new')
  screen.unmount()
}, 90_000)

test('v marks the picked file viewed, the count says so, and keys leave a box that is being typed in alone', async () => {
  const root = repositoryWithChanges()
  const { dev, memory, kept } = standIn()
  const keys = createKeys()
  const screen = await mount(<Changes root={root} onOpenPull={() => {}} developer={dev} memory={memory} keys={keys} />, 1100, 800, { onKeyDown: keys.press })
  await screen.until(() => screen.said().includes('0 of 2 viewed'))
  await screen.press('work-a.txt')
  keys.press({ key: 'v' } as never)
  await screen.until(() => screen.said().includes('1 of 2 viewed'))
  expect(kept.get(`viewed changes ${root}`)).toEqual({ 'a.txt': 'm1' })
  // Typing a v in the filter is a letter.
  await screen.type('file-filter', 'v')
  keys.press({ key: 'v' } as never)
  await Bun.sleep(150)
  expect(kept.get(`viewed changes ${root}`)).toEqual({ 'a.txt': 'm1' })
  screen.unmount()
}, 90_000)
