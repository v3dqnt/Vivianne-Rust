// The strip over the page, and the sidebar it can bring back.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { App } from './App'
import { createSession } from './session'

const workspace = () => mkdtempSync(join(tmpdir(), 'viv-strip-'))

test('the sidebar is hidden from its own button and brought back from the strip over the page', async () => {
  const screen = await mount(<App session={createSession(workspace())} />)
  await screen.until(() => screen.there('workspace'))

  await screen.press('toggle-sidebar')
  expect(await screen.there('workspace')).toBe(false)

  await screen.press('toggle-sidebar')
  await screen.until(() => screen.there('workspace'))
  screen.unmount()
}, 120_000)

test('the strip names Inbox and Changes, and leaves Pair and Usage to their own headings', async () => {
  const screen = await mount(<App session={createSession(workspace())} />)
  const name = () => screen.window.getByTestId('strip-name').textContent()

  await screen.press('page-inbox')
  expect(await name()).toBe('Inbox')
  await screen.press('page-changes')
  expect(await name()).toBe('Changes')
  await screen.press('page-pair')
  expect(await screen.there('strip-name')).toBe(false)
  await screen.press('page-usage')
  expect(await screen.there('strip-name')).toBe(false)
  screen.unmount()
}, 120_000)
