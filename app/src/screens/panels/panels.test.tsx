// The side panel drawn offscreen over a real folder and a real shell.
import { expect, test } from 'bun:test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { SidePanel } from './SidePanel'

test('a file is opened from the tree, and what is typed reaches the shell', async () => {
  const folder = mkdtempSync(join(tmpdir(), 'viv-panel-'))
  writeFileSync(join(folder, 'notes.txt'), 'the first line\n')
  const screen = await mount(<SidePanel folder={folder} thread={null} activity={null} onClose={() => {}} />, 500, 700)

  await screen.press('file-notes.txt')
  await screen.shows('the first line')
  await screen.press('file-back')

  await screen.press('panel-terminal')
  const text = async () => (await screen.window.getByTestId('terminal').count()) ? screen.said() : ''
  // The shell has drawn its prompt.
  await screen.until(async () => (await text()).includes('viv-panel-'))
  await screen.type('terminal', 'e c h o space v i v - t y p e d enter')
  await screen.until(() => screen.said().split('viv-typed').length > 2)
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })

  await screen.press('panel-activity')
  await screen.shows('Open a thread to see what it runs.')
  await screen.press('panel-trace')
  await screen.shows('Open a thread to see its trace.')
  await screen.press('panel-run')
  await screen.shows('This folder has no dev server to start.')
  expect(await screen.window.getByTestId('problem').count()).toBe(0)
  screen.unmount()
}, 120_000)
