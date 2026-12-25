// The sidebar's marks: a running thread's shards and the dot for a run stopped on you, and the pull request line.
import { expect, test } from 'bun:test'
import { join } from 'node:path'
import type { RepositoryOverview } from '../../bridge'
import { mount } from '../../ui/harness'
import type { ThreadState, ThreadStore } from '../chat/store'
import { PullMark, pullWords, usePull } from './PullChip'
import { ThreadMark } from './ThreadMark'

type Pull = NonNullable<RepositoryOverview['github']['pr']>
const pull = (over: Partial<Pull> = {}): Pull => ({ number: 23, state: 'open', draft: false, url: 'u', checks: 'none', failing: [], ...over })
const overview = (pr: Pull | null) => ({ github: { pr } }) as unknown as RepositoryOverview

test('a pull request is told by its number and one state, with the checks only while it is open', () => {
  expect(pullWords(pull())).toBe('#23 open')
  expect(pullWords(pull({ checks: 'running' }))).toBe('#23 · checks running')
  expect(pullWords(pull({ checks: 'passing' }))).toBe('#23 · checks passing')
  expect(pullWords(pull({ checks: 'failing', failing: ['lint', 'test'] }))).toBe('#23 · 2 failing')
  expect(pullWords(pull({ checks: 'failing' }))).toBe('#23 · checks failing')
  expect(pullWords(pull({ draft: true, checks: 'passing' }))).toBe('#23 draft')
  expect(pullWords(pull({ state: 'merged' }))).toBe('#23 merged')
  expect(pullWords(pull({ state: 'closed', checks: 'failing' }))).toBe('#23 closed')
})

function Probe({ read, folder }: { read: (folder: string) => Promise<RepositoryOverview | null>; folder: string }) {
  const pr = usePull(folder, read)
  return pr ? <PullMark pr={pr} /> : null
}

test('the pull request shows as an icon on the thread, and is not there without one', async () => {
  const shown = await mount(<Probe folder="/work/a" read={async () => overview(pull({ checks: 'passing' }))} />, 200, 60)
  await shown.until(() => shown.there('thread-pull'))
  shown.unmount()

  // No pull request, no repository, no sign-in or no network: nothing is drawn, and nothing is said about it.
  for (const read of [async () => overview(null), async () => null, async () => Promise.reject(new Error('offline'))]) {
    const none = await mount(<Probe folder="/work/b" read={read} />, 200, 60)
    await Bun.sleep(150)
    none.renderer.flush()
    expect(await none.there('thread-pull')).toBe(false)
    none.unmount()
  }
})

const store = (items: unknown[], retry: ThreadState['retry'] = null): ThreadStore =>
  ({ subscribe: () => () => {}, snapshot: () => ({ items, retry }) as unknown as ThreadState }) as unknown as ThreadStore

test('a running thread shows its mark, and a dot beside it only while the run waits on you', async () => {
  const running = store([{ kind: 'user' }, { kind: 'tool', value: { name: 'read_file', output: null } }])
  const a = await mount(<ThreadMark store={running} />, 200, 60)
  expect(await a.there('thread-mark')).toBe(true)
  expect(await a.there('thread-asking')).toBe(false)
  a.unmount()

  const asking = store([{ kind: 'user' }, { kind: 'approval', value: { answer: null } }])
  const b = await mount(<ThreadMark store={asking} />, 200, 60)
  expect(await b.there('thread-asking')).toBe(true)
  if (process.env.VIV_SHOTS) await b.window.screenshot({ path: join(process.env.VIV_SHOTS, 'thread-mark-asking.png') })
  b.unmount()
})
