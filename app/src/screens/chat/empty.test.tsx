// A thread nothing has been said in yet, against the offline provider.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { mount } from '../../ui/harness'
import { App } from '../shell/App'
import { createSession } from '../shell/session'

test('a new thread asks what to work on, and a starting point fills the box and leaves the caret there', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'viv-empty-'))
  const session = createSession(folder)
  const screen = await mount(<App session={session} />)
  await screen.press('new-thread')
  await screen.shows('What are we working on?')
  await screen.shows(`Ask about ${basename(folder)}, or have the agent change something in it.`)
  for (const words of ['Summarise this project', 'Find and fix a bug', 'Write tests for a module']) expect(screen.said()).toContain(words)
  const [row] = (await session.app.sidebar()).open
  const store = session.thread(row!.id)!

  await screen.press('start-1')
  expect(store.snapshot().draft).toBe('Find and fix a bug')
  screen.renderer.simulateKeystrokes('enter')
  await screen.shows('lay of the land')
  expect(screen.said()).not.toContain('What are we working on?')
  expect(await screen.there('start-1')).toBe(false)
  screen.unmount()
}, 120_000)
