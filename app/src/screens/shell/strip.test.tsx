// The strip over the page, and the sidebar it can bring back.
import { expect, test } from 'bun:test'
import { existsSync, mkdtempSync, readdirSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { tree } from '../../ui/looked'
import { App } from './App'
import { createSession } from './session'

const workspace = () => mkdtempSync(join(tmpdir(), 'viv-strip-'))

test('the sidebar folds to a rail from its own button and opens again from the rail', async () => {
  const screen = await mount(<App session={createSession(workspace())} />)
  await screen.until(() => screen.there('workspace'))

  await screen.press('toggle-sidebar')
  await screen.until(async () => !(await screen.there('workspace')))
  expect(await screen.there('rail')).toBe(true)
  expect(await screen.there('page-inbox')).toBe(true)

  await screen.press('rail-threads')
  await screen.until(() => screen.there('rail-peek'))
  await screen.press('rail-threads')

  await screen.press('toggle-sidebar')
  await screen.until(() => screen.there('workspace'))
  screen.unmount()
}, 120_000)

test('the strip names Inbox, and leaves Changes, Pair and Usage to their own headings', async () => {
  const screen = await mount(<App session={createSession(workspace())} />)
  const name = () => screen.window.getByTestId('strip-name').textContent()

  await screen.press('page-inbox')
  expect(await name()).toBe('Inbox')
  await screen.press('page-git')
  await screen.press('git-changes')
  expect(await screen.there('strip-name')).toBe(false)
  // The tabs start level with the sidebar's panel, and the list right under them.
  const list = await screen.window.getByTestId('pane-list').bounds()
  expect(list.y).toBe(50)
  await screen.press('page-pair')
  expect(await screen.there('strip-name')).toBe(false)
  await screen.press('page-usage')
  expect(await screen.there('strip-name')).toBe(false)
  screen.unmount()
}, 120_000)

/** Right-clicks the first thread's row. */
async function menu(screen: Awaited<ReturnType<typeof mount>>) {
  const row = tree(screen.renderer).map(({ node }) => node.testId).find(id => id?.startsWith('thread-'))!
  const box = await screen.window.getByTestId(row).bounds()
  screen.renderer.nativeSimulateClick(box.x + box.width / 2, box.y + box.height / 2, 2)
  screen.renderer.flush()
}

/** A thread with one answered message, so there is something saved. */
async function answered(screen: Awaited<ReturnType<typeof mount>>) {
  await screen.press('new-thread')
  await screen.type('composer', 'h i')
  screen.renderer.simulateKeystrokes('enter')
  await screen.shows('lay of the land')
}

test("a thread's right click exports it, under its title, to the folder the person picks", async () => {
  const picked = workspace()
  const screen = await mount(<App session={createSession(workspace())} pickFolder={async () => picked} />)
  await answered(screen)

  await menu(screen)
  await screen.shows('Export with attachments (ZIP)…')
  await screen.press('menu-export-markdown')
  await screen.shows('Exported to')
  expect(readdirSync(picked)).toEqual(['i-ll-look-around-the-project.md'])

  // A second export does not write over the first.
  await menu(screen)
  await screen.press('menu-export-markdown')
  await screen.until(() => existsSync(join(picked, 'i-ll-look-around-the-project (2).md')))
  screen.unmount()
}, 120_000)

test('Show trace opens the trace, named in the strip, with a way back to the chat', async () => {
  const screen = await mount(<App session={createSession(workspace())} />)
  await answered(screen)

  await menu(screen)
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

test('resting the pointer on a thread says where it came from and what it ran on', async () => {
  const screen = await mount(<App session={createSession(workspace())} />)
  await answered(screen)
  const row = tree(screen.renderer).map(({ node }) => node.testId).find(id => id?.startsWith('thread-'))!
  await screen.hover(row)
  await screen.shows('Created in Vivianne')
  await screen.shows('1 message from you')
  screen.unmount()
}, 120_000)
