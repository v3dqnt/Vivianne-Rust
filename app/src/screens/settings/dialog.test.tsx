// The Settings box as the old app laid it out: its list of pages, and what each page says it is. The words are the
// old ones.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { Settings } from './Settings'

const folder = () => mkdtempSync(join(tmpdir(), 'viv-settings-'))

const ORDER = [
  'account', 'appearance', 'layout',
  'providers', 'reliability', 'memory', 'skills', 'automations',
  'computer', 'web', 'connections', 'source-control',
  'diagnostics', 'components', 'updates',
]

test('it opens on Account, and lists every page in order under its section', async () => {
  const screen = await mount(<Settings folder={folder()} api={backend} />, 1100, 900)
  await screen.shows('Your name and pictures.')
  const tops: number[] = []
  for (const id of ORDER) tops.push((await screen.window.getByTestId(`settings-${id}`).bounds()).y)
  expect(tops).toEqual([...tops].sort((a, b) => a - b))
  for (const section of ['Agents', 'Tools', 'App']) await screen.shows(section)
  screen.unmount()
}, 120_000)

test('the search narrows the list to the pages that match, and shows the first', async () => {
  const screen = await mount(<Settings folder={folder()} api={backend} />, 1100, 900)
  await screen.type('settings-search', 'reliability')
  await screen.until(async () => !(await screen.there('settings-account')))
  expect(await screen.window.getByTestId('settings-title').textContent()).toBe('Reliability')
  await screen.shows('When a model fails')
  screen.unmount()
}, 120_000)

test('a page that cannot install says so, and Updates says the version', async () => {
  const screen = await mount(<Settings folder={folder()} api={backend} />, 1100, 900)
  await screen.press('settings-components')
  await screen.press('component-docker')
  await screen.shows('Installing from this page is not available yet.')
  await screen.press('settings-updates')
  await screen.shows('Vivianne 0.0.1')
  screen.unmount()
}, 120_000)

const service = (user: string | null) => {
  const page = { connected: true, address: 'x', defaultAddress: true, connecting: false, account: { user, shown: user, signInHost: null, waiting: null } } as never
  return () => ({ page: () => page, run: async () => page, question: () => null, crowd: () => ({ signedIn: false, handle: null, projects: [], friends: { handle: null, friends: [], asked_me: [], i_asked: [] }, friendsMissing: false, onlineMissing: false, problem: null }) })
}

test('Account shows no profile until you have signed in, then shows it', async () => {
  const out = await mount(<Settings folder={folder()} api={{ ...backend, explore: service(null) }} />, 1100, 900)
  await out.shows('Sign in to Vivianne')
  expect(await out.there('avatar')).toBe(false)
  out.unmount()
  const signedIn = await mount(<Settings folder={folder()} api={{ ...backend, explore: service('ada') }} />, 1100, 900)
  await signedIn.shows('Sign out')
  expect(await signedIn.there('avatar')).toBe(true)
  signedIn.unmount()
}, 120_000)
