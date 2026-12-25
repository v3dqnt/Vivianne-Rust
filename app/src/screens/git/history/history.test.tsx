// The History page over real repositories in temporary folders. With `VIV_SHOTS` it also takes pictures.
import { expect, test } from 'bun:test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { gitHistory, type GitDetails, type GitHistory } from '../../../bridge'
import { mount } from '../../../ui/harness'
import { emptyWords } from './CommitView'
import { roomIn } from './Commits'
import { History, historyFor } from './History'
import { readable } from '../../../ui/names'
import { createHistoryStore } from './store'
import { dayWords } from './when'

const out = process.env.VIV_SHOTS

function repository() {
  const root = mkdtempSync(join(tmpdir(), 'viv-history-'))
  let tick = 0
  const git = (...args: string[]) => {
    const date = `${1_770_000_000 + 60 * tick++} +0000`
    const run = Bun.spawnSync(['git', '-c', 'user.name=Ann', '-c', 'user.email=ann@example.com', ...args], { cwd: root, env: { ...process.env, GIT_AUTHOR_DATE: date, GIT_COMMITTER_DATE: date } })
    if (run.exitCode !== 0) throw new Error(run.stderr.toString())
    return run.stdout.toString().trim()
  }
  const commit = (file: string, text: string, message: string) => {
    writeFileSync(join(root, file), text)
    git('add', '-A')
    git('commit', '-q', '-m', message)
    return git('rev-parse', 'HEAD')
  }
  git('init', '-q', '-b', 'main')
  return { root, git, commit }
}

/** Two branches merged, a third still open, a tag. */
function branches() {
  const repo = repository()
  repo.commit('main.ts', 'const a = 1\n', 'Start the project')
  repo.git('checkout', '-q', '-b', 'timer')
  repo.commit('timer.ts', 'export const wait = 5\n', 'Add a timer')
  repo.git('checkout', '-q', '-b', 'colours', 'main')
  repo.commit('colours.ts', 'export const red = 1\n', 'Choose the colours')
  repo.git('checkout', '-q', 'main')
  repo.commit('main.ts', 'const a = 2\n', 'Count from two')
  repo.git('merge', '-q', '--no-ff', '-m', 'Merge the timer', 'timer')
  repo.git('tag', 'v1.0')
  repo.commit('main.ts', 'const a = 2\n\nconst b = a  +  1\n', 'Keep b beside a\n\nIt is always one more.')
  repo.git('merge', '-q', '--no-ff', '-m', 'Merge the colours', 'colours')
  repo.git('checkout', '-q', '-b', 'later')
  repo.commit('later.ts', 'export {}\n', 'Something for later')
  repo.git('checkout', '-q', 'main')
  return repo
}

test('commits are listed, one is read with its files, and a new commit appears by itself', async () => {
  const repo = branches()
  const store = createHistoryStore(gitHistory(repo.root))
  const screen = await mount(<History store={store} />, 1180, 760)
  await screen.shows('Something for later')
  await screen.shows('v1.0')
  const kept = store.rows(0, 50).find(row => row.subject === 'Keep b beside a')!
  await screen.press(`commit-${kept.oid.slice(0, 7)}`)
  await screen.shows('It is always one more.')
  await screen.until(() => store.get().patch?.text.includes('+const b = a') ?? false)
  await screen.press('containing')
  await screen.shows('later')
  if (out) await screen.window.screenshot({ path: join(out, 'history-commit.png') })
  await screen.press('ref-later')
  await screen.until(() => store.get().scope.of === 'ref')
  await store.show({ of: 'all' })

  // A merge can be compared with either parent.
  const merge = store.rows(0, 50).find(row => row.subject === 'Merge the timer')!
  await screen.press(`commit-${merge.oid.slice(0, 7)}`)
  await screen.until(() => store.get().details?.files[0]?.path === 'timer.ts')
  await screen.press('parent-1')
  await screen.until(() => store.get().details?.files[0]?.path === 'main.ts')

  repo.commit('main.ts', 'const a = 3\n', 'Made while the page is open')
  await screen.shows('Made while the page is open')
  screen.unmount()
}, 120_000)

test('a search narrows the list, and a branch can be picked', async () => {
  const repo = branches()
  const store = createHistoryStore(gitHistory(repo.root))
  const screen = await mount(<History store={store} />, 1180, 760)
  await screen.shows('Something for later')
  await screen.type('history-search', 't i m e r')
  await screen.shows('2 found')
  await store.search('')
  await screen.press('scope')
  await screen.until(() => screen.there('scope-refs/heads/timer'))
  await screen.press('scope-refs/heads/timer')
  await screen.until(() => store.get().extent?.shown === 2)
  expect(store.rows(0, 9).map(row => row.subject)).toEqual(['Add a timer', 'Start the project'])
  screen.unmount()
}, 120_000)

test('a folder that is no repository, and one with no commits, say so', async () => {
  const none = createHistoryStore(gitHistory(mkdtempSync(join(tmpdir(), 'viv-none-'))))
  const first = await mount(<History store={none} />)
  await first.shows('This folder is not a Git repository.')
  first.unmount()
  const empty = createHistoryStore(gitHistory(repository().root))
  const second = await mount(<History store={empty} />)
  await second.shows('No commits yet')
  second.unmount()
}, 120_000)

test('only the last commit asked for is shown, whatever order the answers come in', async () => {
  const answers = new Map<string, (details: GitDetails) => void>()
  const git = { details: (oid: string) => new Promise<GitDetails>(done => answers.set(oid, done)), patch: async () => ({ text: '', cut: false }) } as unknown as GitHistory
  const store = createHistoryStore(git, 0)
  const details = (oid: string) => ({ oid, parents: [], files: [] }) as unknown as GitDetails
  store.pick('one')
  store.pick('two')
  answers.get('two')!(details('two'))
  await Bun.sleep(1)
  answers.get('one')!(details('one'))
  await Bun.sleep(1)
  expect(store.get().details?.oid).toBe('two')
})

test('a diff with no lines says why, and days read as days', () => {
  expect(emptyWords('diff --git a/a b/a\n@@ -1 +1 @@\n-a\n+b\n', false)).toBeNull()
  expect(emptyWords('diff --git a/a b/a\nBinary files a/a and b/a differ\n', false)).toContain('binary')
  expect(emptyWords('', true)).toContain('spaces')
  const now = new Date(2026, 5, 1)
  expect(dayWords('2026-01-31', now)).toBe('31 Jan')
  expect(dayWords('2024-12-01', now)).toBe('1 Dec 2024')
})

test('a narrow list gives the subject its room, and a name cannot turn its own direction', () => {
  expect(roomIn(700, 1)).toEqual({ author: true, day: true, refs: 2 })
  expect(roomIn(460, 1)).toEqual({ author: true, day: true, refs: 1 })
  expect(roomIn(460, 1.2)).toEqual({ author: false, day: true, refs: 1 })
  expect(roomIn(300, 1)).toEqual({ author: false, day: false, refs: 1 })
  expect(readable('a\u202etxt.exe')).toBe('a\ufffdtxt.exe')
})

test('a file of one very long line does not hold the window up', async () => {
  const { root, git } = repository()
  writeFileSync(join(root, 'min.js'), 'var a=1;'.repeat(50_000))
  git('add', '-A')
  git('commit', '-qm', 'Minified')
  const store = createHistoryStore(gitHistory(root), 0)
  const screen = await mount(<History store={store} />, 1180, 760)
  await screen.until(() => (store.get().extent?.shown ?? 0) > 0)
  store.step(1)
  while (store.get().patch === null) await Bun.sleep(10)
  // The worst of many, since its colours arrive after it is first drawn.
  let took = 0
  for (let at = 0; at < 30; at++) {
    const start = performance.now()
    screen.renderer.flush()
    await new Promise(done => setImmediate(done))
    took = Math.max(took, performance.now() - start)
    await Bun.sleep(20)
  }
  expect(screen.said()).toContain('var')
  if (out) console.log(`long line drawn in ${took.toFixed(0)} ms, ${store.get().patch!.text.length} characters`)
  expect(took).toBeLessThan(200)
  screen.unmount()
})

test('a diff of many thousand lines opens at once and can be read to its end', async () => {
  const { root, commit } = repository()
  commit('é ü.ts', Array.from({ length: 14_000 }, (_, at) => `const value${at} = call(${at})`).join('\n'), 'Long')
  const store = createHistoryStore(gitHistory(root), 0)
  const screen = await mount(<History store={store} />, 1180, 760)
  await screen.until(() => (store.get().extent?.shown ?? 0) > 0)
  let held = 0
  let last = performance.now()
  let on = true
  const tick = () => {
    const now = performance.now()
    if (store.get().patch) held = Math.max(held, now - last)
    last = now
    if (on) setImmediate(tick)
  }
  tick()
  store.step(1)
  while (!store.get().patch) await Bun.sleep(5)
  const frames: number[] = []
  for (let at = 0; at < 60; at++) {
    const start = performance.now()
    screen.renderer.nativeSimulateScrollWheel(900, 600, 0, -200)
    screen.renderer.flush()
    frames.push(performance.now() - start)
    await new Promise(done => setImmediate(done))
  }
  on = false
  frames.sort((a, b) => a - b)
  if (out) console.log(`14,000 lines: longest hold ${held.toFixed(0)} ms, frame ${frames[30]!.toFixed(1)} median, ${frames[57]!.toFixed(1)} at 95`)
  // Seconds, before only the rows in sight were made.
  expect(held).toBeLessThan(1000)
  for (let at = 0; at < 8; at++) {
    screen.renderer.nativeSimulateScrollWheel(900, 600, 0, -200_000)
    screen.renderer.flush()
    await Bun.sleep(20)
  }
  await screen.shows('13999')
  screen.unmount()
}, 30_000)

const big = process.env.BIG
test.skipIf(!big || !out)('pictures of a large history, in each mode', async () => {
  const { settings } = await import('../../../bridge')
  const before = settings.appearance()
  for (const dark of [true, false]) {
    const store = createHistoryStore(gitHistory(big!))
    settings.setAppearance({ ...before, mode: dark ? 'dark' : 'light' })
    const screen = await mount(<History store={store} />, 1180, 760)
    await screen.until(() => (store.get().extent?.shown ?? 0) > 0 && store.get().listed.length > 0)
    await Bun.sleep(300)
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `history-${dark ? 'dark' : 'light'}.png`) })
    store.step(1)
    store.step(1)
    await screen.until(() => store.get().patch !== null)
    await Bun.sleep(300)
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `history-picked-${dark ? 'dark' : 'light'}.png`) })
    screen.unmount()
  }
  settings.setAppearance(before)
}, 120_000)

test.skipIf(!big || !out)('pictures of the whole window over a large history, and with larger text', async () => {
  const { settings } = await import('../../../bridge')
  const { App } = await import('../../shell/App')
  const { createSession } = await import('../../shell/session')
  const before = settings.appearance()
  // The offscreen window is always the same size, so larger text stands in for a narrower one.
  for (const scale of [1, 1.4]) {
    settings.setAppearance({ ...before, scale })
    const session = createSession(big!)
    const screen = await mount(<App session={session} />)
    await screen.press('page-git')
    const store = historyFor((await session.app.sidebar()).workspace)
    await screen.until(() => (store.get().extent?.shown ?? 0) > 0)
    store.pick(null)
    store.step(1)
    store.step(1)
    await screen.until(() => store.get().patch !== null)
    await Bun.sleep(300)
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `history-window-${scale}.png`) })
    screen.unmount()
  }
  settings.setAppearance(before)
}, 60_000)
