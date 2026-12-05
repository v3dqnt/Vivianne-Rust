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
  'account', 'appearance', 'characters', 'layout',
  'providers', 'local', 'reliability', 'memory', 'skills', 'automations',
  'computer', 'web', 'connections', 'source-control', 'mods', 'vault', 'machines',
  'diagnostics', 'components', 'updates',
]

test('it opens on Account, and lists every page in order under its section', async () => {
  const screen = await mount(<Settings folder={folder()} api={backend} />, 1100, 900)
  await screen.shows('You. Usage, plans and spend are on the Usage page, beside Settings in the sidebar.')
  const tops: number[] = []
  for (const id of ORDER) tops.push((await screen.window.getByTestId(`settings-${id}`).bounds()).y)
  expect(tops).toEqual([...tops].sort((a, b) => a - b))
  for (const section of ['Agents', 'Tools', 'App']) await screen.shows(section)
  screen.unmount()
}, 120_000)

test('the search narrows the list to the pages that match, and shows the first', async () => {
  const screen = await mount(<Settings folder={folder()} api={backend} />, 1100, 900)
  await screen.type('settings-search', 'v a u l t')
  await screen.until(async () => !(await screen.there('settings-account')))
  expect(await screen.window.getByTestId('settings-title').textContent()).toBe('Vault')
  await screen.shows('Nothing saved yet.')
  screen.unmount()
}, 120_000)

test('the pages with nothing behind them yet say what the old app said', async () => {
  const screen = await mount(<Settings folder={folder()} api={backend} at="local" />, 1100, 900)
  for (const words of ['Hardware not checked yet.', 'No servers set up.', "Ollama has no models, or isn't running."]) await screen.shows(words)
  await screen.press('settings-components')
  await screen.press('component-docker')
  await screen.shows('Installing from this page is not available yet.')
  await screen.press('settings-updates')
  await screen.shows('Vivianne 0.0.1')
  await screen.press('update-check')
  await screen.shows('Checking for updates is not available yet.')
  screen.unmount()
}, 120_000)
