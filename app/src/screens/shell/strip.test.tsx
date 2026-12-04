// The strip over the page, and the sidebar it can bring back.
import { expect, test } from 'bun:test'
import { existsSync, mkdtempSync, readdirSync } from 'node:fs'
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

/** A thread with one answered message, so there is something saved. */
async function answered(screen: Awaited<ReturnType<typeof mount>>) {
  await screen.press('new-thread')
  await screen.type('composer', 'h i')
  screen.renderer.simulateKeystrokes('enter')
  await screen.shows('lay of the land')
}

test('the conversation menu exports the thread, under its title, to the folder the person picks', async () => {
  const picked = workspace()
  const screen = await mount(<App session={createSession(workspace())} pickFolder={async () => picked} />)
  await answered(screen)

  await screen.press('conversation-menu')
  await screen.shows('Export with attachments (ZIP)…')
  await screen.press('menu-export-markdown')
  await screen.shows('Exported to')
  expect(readdirSync(picked)).toEqual(['i-ll-look-around-the-project.md'])

  // A second export does not write over the first.
  await screen.press('conversation-menu')
  await screen.press('menu-export-markdown')
  await screen.until(() => existsSync(join(picked, 'i-ll-look-around-the-project (2).md')))
  screen.unmount()
}, 120_000)

test('Show trace opens the trace, named in the strip, with a way back to the chat', async () => {
  const screen = await mount(<App session={createSession(workspace())} />)
  await answered(screen)

  await screen.press('conversation-menu')
  await screen.press('menu-trace')
  expect(await screen.window.getByTestId('strip-name').textContent()).toBe('Trace')
  expect(await screen.there('composer')).toBe(false)

  await screen.press('trace-back')
  await screen.until(() => screen.there('composer'))
  expect(await screen.there('strip-name')).toBe(false)
  screen.unmount()
}, 120_000)

test("Pair's back arrow returns to the thread last looked at, and to Home when there is none", async () => {
  const screen = await mount(<App session={createSession(workspace())} />)
  await screen.press('page-pair')
  await screen.press('pair-back')
  await screen.until(() => screen.there('home-new'))

  await screen.press('new-thread')
  await screen.until(() => screen.there('composer'))
  await screen.press('page-pair')
  await screen.press('pair-back')
  await screen.until(() => screen.there('composer'))
  screen.unmount()
}, 120_000)
