// The Apps page drawn offscreen over a stand-in: no micro-app is asked.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import type { AppInfo, AppPanel } from '../../bridge/panels'
import { Apps } from './Apps'

const kanban: AppInfo = {
  id: 'kanban',
  name: 'Kanban',
  version: '0.1.0',
  status: 'approved',
  icon: 'dashboard',
  requested: ['tools', 'panels', 'network'],
  granted: ['tools', 'panels'],
  folders: ['C:\\work\\site'],
  dailyTokens: 100_000,
  spentToday: 1_234,
}
const notes: AppInfo = { ...kanban, id: 'notes', name: 'Notes', icon: null, status: 'pending', granted: [], requested: [], folders: [] }
const board: AppPanel = {
  app: 'kanban',
  title: 'Sprint board',
  text: '',
  columns: [
    { title: 'Todo', cards: [{ id: '3', title: 'Show panels', actions: ['Doing'] }] },
    { title: 'Doing', cards: [] },
  ],
}

test('with no apps the page says how one gets here', async () => {
  const screen = await mount(<Apps list={async () => []} read={async () => []} />)
  await screen.shows('No apps yet')
  screen.unmount()
}, 120_000)

test('apps are listed as tiles, then rows; one opens to its board, whose button is pressed for the app', async () => {
  const pressed: string[][] = []
  const screen = await mount(<Apps list={async () => [kanban, notes]} read={async () => [board]} press={async (...args) => void pressed.push(args)} />)
  await screen.shows('Kanban')
  await screen.shows('Waiting for your approval')
  await screen.press('apps-rows')
  await screen.shows('Notes')
  await screen.press('app-tile-kanban')
  await screen.shows('Sprint board')
  await screen.press('card-3-Doing')
  await screen.until(() => pressed.length === 1)
  expect(pressed[0]).toEqual(['kanban', '3', 'Doing'])
  await screen.press('apps-back')
  await screen.shows('2 apps')
  screen.unmount()
}, 120_000)

test('a right click on a tile tells what the app may do and what it asked for in vain', async () => {
  const screen = await mount(<Apps list={async () => [kanban]} read={async () => []} />)
  await screen.shows('Kanban')
  const box = await screen.window.getByTestId('app-tile-kanban').bounds()
  screen.renderer.nativeSimulateMouseDown(box.x + box.width / 2, box.y + box.height / 2, 2)
  screen.renderer.flush()
  await screen.shows('Asked for, not given')
  await screen.shows('1,234 of 100,000 tokens')
  expect(await screen.there('app-open-kanban')).toBe(true)
  screen.unmount()
}, 120_000)
