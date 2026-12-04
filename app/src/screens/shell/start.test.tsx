// What the window opens on, and where closing a thread leaves the person.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { App } from './App'
import { createSession } from './session'

const session = () => createSession(mkdtempSync(join(tmpdir(), 'viv-start-')))

test('the app opens on a new thread, and closing the only one leaves Home', async () => {
  const held = session()
  const screen = await mount(<App session={held} at={held.begin()} />)
  await screen.until(() => screen.there('composer'))
  const [thread] = (await held.app.sidebar()).open

  await screen.press(`close-${thread!.id}`)
  await screen.shows('Search threads')
  expect(await screen.there('composer')).toBe(false)
  screen.unmount()
}, 120_000)

test('closing the open thread goes to the one beside it', async () => {
  const held = session()
  const screen = await mount(<App session={held} />)
  await screen.press('new-thread')
  await screen.type('composer', 'h i')
  screen.renderer.simulateKeystrokes('enter')
  await screen.shows('lay of the land')
  const [first] = (await held.app.sidebar()).open

  await screen.press('new-thread')
  await screen.until(async () => (await held.app.sidebar()).open.length === 2)
  const second = (await held.app.sidebar()).open.find(thread => thread.id !== first!.id)!
  await screen.until(async () => !screen.said().includes('lay of the land'))

  await screen.press(`close-${second.id}`)
  await screen.shows('lay of the land')
  expect(await screen.there('composer')).toBe(true)
  screen.unmount()
}, 120_000)
