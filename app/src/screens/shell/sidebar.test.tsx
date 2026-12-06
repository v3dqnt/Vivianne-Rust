// The sidebar: the banner with the project's menu, search and new chat, then the pages and the threads.
import { expect, test } from 'bun:test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { ExplorePage } from '../../bridge'
import type { ExploreCalls } from '../explore/Explore'
import { mount } from '../../ui/harness'
import { App } from './App'
import { createSession } from './session'

const folder = () => mkdtempSync(join(tmpdir(), 'viv-side-'))
const session = () => createSession(folder())

test('the sidebar lists the pages of the GPUI Kit app, and Home is reached by its search button', async () => {
  const screen = await mount(<App session={session()} />)
  await screen.until(() => screen.there('workspace'))
  for (const page of ['inbox', 'issues', 'reviews', 'changes', 'pair']) expect(await screen.there(`page-${page}`)).toBe(true)
  for (const page of ['git', 'explore']) expect(await screen.there(`page-${page}`)).toBe(false)
  // Explore, at the foot, opens Home.
  expect(await screen.there('page-home')).toBe(true)
  await screen.shows('No threads in this project yet.')

  await screen.press('page-inbox')
  await screen.press('workspace-search')
  await screen.shows('Search threads')
  screen.unmount()
}, 120_000)

test('the project menu keeps a picture as the banner, refuses what is not one, and takes it away', async () => {
  const dir = folder()
  const words = join(dir, 'notes.txt')
  const picture = join(dir, 'banner.png')
  writeFileSync(words, 'not a picture')
  // One transparent pixel.
  writeFileSync(picture, Buffer.from('iVBORw0KGgoAAAANSUhEUgAAAAEAAAABCAYAAAAfFcSJAAAADUlEQVR4nGNgAAIAAAUAAXpeqz8AAAAASUVORK5CYII=', 'base64'))
  let picks = words
  const screen = await mount(<App session={createSession(dir)} pickPicture={async () => picks} />)

  await screen.press('workspace')
  await screen.shows('Explore projects')
  expect(await screen.there('menu-banner-remove')).toBe(false)
  await screen.press('menu-banner-choose')
  await screen.shows("That isn't a picture")
  await screen.shows('Choose a PNG, JPEG, WebP or GIF file.')
  await screen.press('notice-ok')
  expect(await screen.there('notice-ok')).toBe(false)
  expect(await screen.there('banner-picture')).toBe(false)

  picks = picture
  await screen.press('workspace')
  await screen.press('menu-banner-choose')
  await screen.until(() => screen.there('banner-picture'))

  await screen.press('workspace')
  await screen.press('menu-banner-remove')
  await screen.until(async () => !(await screen.there('banner-picture')))
  screen.unmount()
}, 120_000)

test('the project menu lists the shared projects you belong to, and opens the one picked', async () => {
  const asked: unknown[] = []
  const page = {
    connected: true, address: 'https://example.com', defaultAddress: true, connecting: false,
    account: { user: 'u1', shown: 'Sam', signInHost: null, waiting: null },
    front: { tab: 'discover', search: '', category: '', categories: [], looking: false, listings: [], more: false, yours: [{ id: 'p1', name: 'Tide tables', chips: [], accept: null }], requests: [] },
    open: null, form: null, problem: null, notice: null,
  } satisfies ExplorePage
  const shared: ExploreCalls = { page: () => page, run: async command => (asked.push(command), page), question: () => null }
  const screen = await mount(<App session={session()} shared={shared} />)
  await screen.until(() => asked.length > 0)
  expect(asked).toEqual([{ call: 'connectIfSignedIn' }])

  if (process.env.SHOT0) await screen.until(() => screen.there('page-settings'))
  if (process.env.SHOT0) await screen.window.screenshot({ path: process.env.SHOT0 })
  await screen.press('workspace')
  await screen.shows('Tide tables')
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  await screen.press('menu-project-p1')
  await screen.until(() => asked.some(command => (command as { call: string }).call === 'show'))
  expect(asked.slice(1)).toEqual([{ call: 'open' }, { call: 'show', id: 'p1' }])
  expect(await screen.there('home-library')).toBe(true)
  screen.unmount()
}, 120_000)
