// A thread drawn offscreen, against the offline provider.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createTestRoot } from '@gpuix/react/testing'
import { connectTest } from '@gpuix/react/automation'
import { App } from '../shell/App'
import { createSession } from '../shell/session'

test('a typed message is sent, answered and kept when the thread is left and opened again', async () => {
  const session = createSession(mkdtempSync(join(tmpdir(), 'viv-chat-')))
  const { render, renderer, unmount } = createTestRoot({ width: 1100, height: 760 })
  render(<App session={session} />)
  const window = await connectTest(renderer)
  const until = async (done: () => boolean) => {
    const end = Date.now() + 60_000
    while (!done()) {
      if (Date.now() > end) throw new Error(`timed out: ${JSON.stringify(renderer.getAllText())}`)
      await Bun.sleep(30)
      renderer.flush()
    }
  }

  await until(() => renderer.getAllText().includes('No threads in this project yet. Start one from Home.'))
  await window.getByTestId('new-thread').click()
  renderer.flush()
  const [row] = (await session.app.sidebar()).open
  const store = session.thread(row!.id)!

  await window.getByTestId('composer').click()
  renderer.simulateKeystrokes('h i')
  await until(() => store.snapshot().draft === 'hi')
  renderer.simulateKeystrokes('enter')
  await until(() => !store.snapshot().running && store.snapshot().items.some(item => item.kind === 'assistant'))
  expect(store.snapshot().draft).toBe('')
  expect(store.snapshot().items[0]).toEqual({ kind: 'user', value: 'hi' })
  await until(() => renderer.getAllText().includes('hi') && renderer.getPaintedText().length > 8)
  // What was said sits in the same column as the message box, whatever its length. Only the question and the first
  // words of the reply are kept for measuring: the rest of the run pushes them out of sight.
  store.apply([{ kind: 'reset', value: store.snapshot().items.slice(0, 2) }])
  await until(() => !renderer.getAllText().includes('Overview'))
  const box = await window.getByTestId('composer-column').bounds()
  for (const index of [0, 1]) {
    const entry = await window.getByTestId(`entry-${index}`).bounds()
    expect([Math.round(entry.x), Math.round(entry.width)]).toEqual([Math.round(box.x), Math.round(box.width)])
  }
  if (process.env.SHOT) await window.screenshot({ path: process.env.SHOT })

  await until(() => renderer.getAllText().some(words => words.startsWith('Ask for approval')))
  await window.getByTestId('access').click()
  renderer.flush()
  await window.getByTestId('menu-mode-plan').click()
  await until(() => store.snapshot().controls.mode === 'plan')

  await window.getByTestId('page-inbox').click()
  renderer.flush()
  expect(await window.getByTestId('composer').count()).toBe(0)
  await window.getByTestId(`thread-${row!.id}`).click()
  await until(() => renderer.getAllText().includes('hi'))
  unmount()
}, 120_000)
