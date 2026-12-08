// Settings, Appearance: the old words, and each choice kept as it is made.
import { afterAll, expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { backend } from './backend'
import { Settings } from './Settings'

const before = backend.settings.appearance()
afterAll(() => backend.settings.setAppearance(before))

test('the theme is picked from pictures, the chat from segments, and the interface size is stepped', async () => {
  backend.settings.setAppearance({ mode: 'dark', scale: 1, density: 'comfortable', width: 'normal', visuals: 'helps' })
  const screen = await mount(<Settings folder={mkdtempSync(join(tmpdir(), 'viv-look-'))} api={backend} at="appearance" />, 1100, 900)
  for (const words of ['Theme', 'Interface size', 'Room between messages', 'How wide the conversation is', 'Charts in chat, not descriptions', 'Speak each reply when it finishes', 'Companion', 'While working']) await screen.shows(words)

  await screen.press('mode-light')
  await screen.until(() => backend.settings.appearance().mode === 'light')

  await screen.press('width-wide')
  await screen.press('visuals-never')
  await screen.press('scale-more')
  await screen.until(() => Math.abs(backend.settings.appearance().scale - 1.05) < 0.001)
  expect(backend.settings.appearance()).toMatchObject({ mode: 'light', width: 'wide', visuals: 'never', density: 'comfortable' })
  screen.unmount()
}, 120_000)
