// Home and the Inbox, drawn offscreen. The other machines are a stand-in.
import { expect, test } from 'bun:test'
import type { Sidebar } from '../../bridge'
import { mount } from '../../ui/harness'
import { Inbox } from '../inbox/Inbox'
import { Home } from './Home'
import type { MachineCalls } from './Machines'

test('a thread is found by its title and opened, and an approval on another machine is answered', async () => {
  const sidebar = {
    workspace: '/work/sample', name: 'sample', banner: null, hue: 0.4, avatar: null, person: '', folders: [],
    open: [{ id: 't1', title: 'Fix the login', open: true }],
    saved: [{ id: 't2', title: 'Write the docs', open: false }],
  } as unknown as Sidebar
  const opened: unknown[][] = []
  const answered: unknown[][] = []
  const machines = {
    list: () => [{ id: 'm1', label: 'Build box', badge: '', status: 'Connected', cached: false, threads: [], runs: [{ threadId: 'r1', text: 'working', waiting: { id: 'a1', title: 'Run the tests?' } }], panes: [] }],
    answer: (...what: unknown[]) => void answered.push(what),
    onScreen: () => {},
  } as unknown as MachineCalls
  const screen = await mount(<Home sidebar={sidebar} calls={machines} tab="library" onNewThread={() => {}} onProject={() => {}} onOpenThread={(id, open) => void opened.push([id, open])} />)
  await screen.shows('Write the docs')
  // The search box has the keyboard: arrows move, Enter opens.
  await screen.type('home-search', 'down')
  screen.renderer.simulateKeystrokes('down enter')
  await screen.until(() => opened.length === 1)
  expect(opened.pop()).toEqual(['t2', false])
  await screen.type('home-search', 'd o c s')
  expect(await screen.there('home-thread-t1')).toBe(false)
  await screen.press('home-thread-t2')
  expect(opened).toEqual([['t2', false]])

  await screen.press('home-machines')
  await screen.shows('Run the tests?')
  await screen.press('allow-a1')
  await screen.until(() => answered.length === 1)
  expect(answered[0]).toEqual(['m1', 'r1', 'a1', true])
  screen.unmount()

  const inbox = await mount(<Inbox />)
  await inbox.shows('Nothing here yet')
  inbox.unmount()
}, 120_000)

test('a project is added from Your work', async () => {
  const sidebar = {
    workspace: '/work/sample', name: 'sample', banner: null, hue: 0.4, avatar: null, person: '', folders: [],
    open: [], saved: [],
  } as unknown as Sidebar
  let added = 0
  const screen = await mount(<Home sidebar={sidebar} tab="library" onNewThread={() => {}} onProject={() => {}} onOpenThread={() => {}} onAddProject={() => void added++} />)
  await screen.press('library-add-project')
  expect(added).toBe(1)
  screen.unmount()
}, 120_000)
