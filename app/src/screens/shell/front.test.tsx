// A notification clicked while the window is elsewhere brings its thread back.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { App } from './App'
import { createSession } from './session'

test('a thread that asks to come to the front is the one shown', async () => {
  const session = createSession(mkdtempSync(join(tmpdir(), 'viv-front-')))
  const first = session.app.newThread()
  const screen = await mount(<App session={session} />)
  await screen.press('page-inbox')
  await screen.until(async () => !(await screen.there('composer')))

  // What the app is told when the person clicks the thread's notification.
  session.thread(first)!.apply([{ kind: 'front' }])
  await screen.until(() => screen.there('composer'))
  expect(await screen.there('page-title')).toBe(false)
  screen.unmount()
}, 120_000)
