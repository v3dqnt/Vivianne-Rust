// Settings as a page, and what the keyboard shortcuts do.
import { afterAll, expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { settings } from '../../bridge'
import { mount } from '../../ui/harness'
import { App } from './App'
import { createSession } from './session'

async function open() {
  const session = createSession(mkdtempSync(join(tmpdir(), 'viv-keys-')))
  const screen = await mount(<App session={session} />, 1100, 800, { onKeyDown: session.keys.press })
  await screen.until(() => screen.there('workspace'))
  const keys = (chord: string) => {
    screen.renderer.simulateKeystrokes(chord)
    screen.renderer.flush()
  }
  return { ...screen, session, keys }
}

afterAll(() => settings.resetShortcut('sidebar.toggle'))

test('Settings opens as a box over the window, and closes back to the project', async () => {
  const screen = await open()
  await screen.press('page-inbox')
  await screen.press('page-settings')
  // A box with its own list of pages; the project's sidebar stays behind it.
  expect(await screen.there('settings-dialog')).toBe(true)
  expect(await screen.there('settings-account')).toBe(true)
  await screen.press('settings-memory')
  expect(await screen.there('settings-title')).toBe(true)

  await screen.press('settings-close')
  await screen.until(async () => !(await screen.there('settings-dialog')))
  expect(await screen.there('page-inbox')).toBe(true)

  screen.keys('ctrl-,')
  await screen.until(() => screen.there('settings-account'))
  screen.keys('escape')
  await screen.until(async () => !(await screen.there('settings-account')))
  screen.keys('ctrl-,')
  await screen.until(() => screen.there('settings-account'))
  screen.keys('ctrl-,')
  await screen.until(async () => !(await screen.there('settings-account')))
  screen.unmount()
}, 120_000)

test('the shortcuts show and hide the sidebar and the terminal, start a chat and switch project', async () => {
  const screen = await open()
  screen.keys('ctrl-b')
  await screen.until(async () => !(await screen.there('workspace')))
  screen.keys('ctrl-b')
  await screen.until(() => screen.there('workspace'))

  screen.keys('ctrl-j')
  await screen.until(() => screen.there('terminal'))
  await screen.press('terminal-close')

  screen.keys('ctrl-shift-n')
  await screen.until(() => screen.there('composer'))

  await screen.press('page-inbox')
  screen.keys('ctrl-1')
  await screen.shows('Search threads')
  screen.unmount()
}, 120_000)

test('Focus the message box puts typing there, starting a chat when none is open', async () => {
  const screen = await open()
  screen.keys('ctrl-l')
  await screen.until(() => screen.there('composer'))
  const [thread] = (await screen.session.app.sidebar()).open
  const store = screen.session.thread(thread!.id)!
  screen.keys('o k')
  await screen.until(() => store.snapshot().draft === 'ok')

  // Away from the box, then back by the key.
  await screen.press('page-usage')
  await screen.press(`thread-${thread!.id}`)
  screen.keys('ctrl-l')
  screen.keys('!')
  await screen.until(() => store.snapshot().draft.includes('!'))
  screen.unmount()
}, 120_000)

test('a shortcut the person changed is the one that works', async () => {
  settings.setShortcut('sidebar.toggle', 'Mod+Shift+Y')
  const screen = await open()
  screen.keys('ctrl-b')
  expect(await screen.there('workspace')).toBe(true)
  screen.keys('ctrl-shift-y')
  await screen.until(async () => !(await screen.there('workspace')))
  screen.unmount()
}, 120_000)

test('Escape on a box inside Settings closes only the box', async () => {
  const screen = await open()
  await screen.press('page-settings')
  await screen.press('settings-memory')
  await screen.until(() => screen.there('erase'))
  await screen.press('erase')
  expect(await screen.there('confirm-no')).toBe(true)
  screen.keys('escape')
  await screen.until(async () => !(await screen.there('confirm-no')))
  expect(await screen.there('settings-account')).toBe(true)
  screen.unmount()
}, 120_000)
