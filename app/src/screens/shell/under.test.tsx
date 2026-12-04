// The terminal under the page, and the dev server in the strip over it.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import type { DevServer } from '../../bridge'
import { mount } from '../../ui/harness'
import { App } from './App'
import { createSession } from './session'

const session = () => createSession(mkdtempSync(join(tmpdir(), 'viv-under-')))

test('the strip shows and hides a terminal under the page, and the shell is kept while hidden', async () => {
  const screen = await mount(<App session={session()} />)
  await screen.until(() => screen.there('workspace'))
  expect(await screen.there('terminal')).toBe(false)

  await screen.press('toggle-terminal')
  await screen.shows('TERMINAL')
  await screen.until(() => screen.said().includes('viv-under-'))
  await screen.type('terminal', 'e c h o space k e p t - h e r e enter')
  await screen.until(() => screen.said().split('kept-here').length > 2)

  await screen.press('terminal-close')
  expect(await screen.there('terminal')).toBe(false)

  await screen.press('toggle-terminal')
  await screen.until(() => screen.said().split('kept-here').length > 2)
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  screen.unmount()
}, 120_000)

test('a folder with a dev server is started from the strip, shows its address, and is stopped', async () => {
  let now: DevServer = { command: 'npm run dev', state: 'stopped' }
  const opened: string[] = []
  const server = {
    state: () => now,
    toggle: () => {
      now = now.state === 'stopped' ? { command: 'npm run dev', state: 'running', url: 'http://localhost:5173' } : { command: 'npm run dev', state: 'stopped' }
    },
  }
  const screen = await mount(<App session={session()} devServer={server} openAddress={address => void opened.push(address)} />)
  await screen.shows('Start dev server')

  await screen.press('dev-server')
  await screen.shows('http://localhost:5173')
  await screen.press('dev-open')
  expect(opened).toEqual(['http://localhost:5173'])

  expect(await screen.window.getByTestId('dev-server').textContent()).toBe('Stop')
  await screen.press('dev-server')
  await screen.until(async () => (await screen.window.getByTestId('dev-server').textContent()) === 'Start dev server')

  now = { command: 'npm run dev', state: 'crashed', error: 'exit 1' }
  await screen.shows('Dev server failed')
  now = { command: 'npm run dev', state: 'starting' }
  await screen.shows('Stop dev server')
  screen.unmount()
}, 120_000)
