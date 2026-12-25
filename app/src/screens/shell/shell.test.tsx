// The window drawn offscreen, against the offline provider and the temporary home `bun run test` gives.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { createTestRoot } from '@gpuix/react/testing'
import { connectTest } from '@gpuix/react/automation'
import { App } from './App'
import { createSession } from './session'

test('the sidebar names the project, opens a thread, closes it and goes to a page', async () => {
  const workspace = mkdtempSync(join(tmpdir(), 'viv-shell-'))
  const session = createSession(workspace)
  const { render, renderer, unmount } = createTestRoot({ width: 1000, height: 700 })
  render(<App session={session} />)
  const window = await connectTest(renderer)
  const shown = async (text: string) => {
    const end = Date.now() + 60_000
    for (;;) {
      renderer.flush()
      if (renderer.getAllText().includes(text)) return
      if (Date.now() > end) throw new Error(`never showed ${text}: ${JSON.stringify(renderer.getAllText())}`)
      await Bun.sleep(30)
    }
  }
  await shown(basename(workspace))
  await shown('No threads in this project yet.')

  await window.getByTestId('new-thread').click()
  renderer.flush()
  const [thread] = (await session.app.sidebar()).open
  expect(thread).toBeDefined()
  await shown(thread!.title)
  expect(await window.getByTestId('composer').count()).toBe(1)

  // The title can show over the page before the sidebar has read its new row.
  for (const end = Date.now() + 20_000; Date.now() < end && (await window.getByTestId(`close-${thread!.id}`).count()) === 0; await Bun.sleep(30)) renderer.flush()
  await window.getByTestId(`close-${thread!.id}`).click()
  await shown('No threads in this project yet.')
  expect(await window.getByTestId('home-library').count()).toBe(1)
  // The press went to the button alone, not also to the row it sits on.
  expect(await window.getByTestId('problem').count()).toBe(0)

  await window.getByTestId('page-inbox').click()
  renderer.flush()
  expect(await window.getByTestId('page-title').textContent()).toBe('Nothing here yet')

  // Every page that asks nothing of the keychain or the network opens without a problem.
  await window.getByTestId('page-usage').click()
  await window.getByTestId('workspace-search').click()
  await window.getByTestId('page-git').click()
  renderer.flush()
  await window.getByTestId('git-changes').click()
  await window.getByTestId('page-inbox').click()
  renderer.flush()
  if (process.env.SHOT) await window.screenshot({ path: process.env.SHOT })
  unmount()
}, 120_000)
