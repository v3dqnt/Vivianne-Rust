// Projects and threads, from TypeScript.
import { expect, test } from 'bun:test'
import { mkdtempSync, readFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { basename, join } from 'node:path'
import { openApp, type AppUpdate, type ChatUpdate } from './index'

const folder = () => mkdtempSync(join(tmpdir(), 'viv-app-'))

async function until(done: () => boolean) {
  const end = Date.now() + 60_000
  while (!done()) {
    if (Date.now() > end) throw new Error('timed out')
    await Bun.sleep(20)
  }
}

test('a thread is opened, followed, listed, exported, closed and opened again', async () => {
  const workspace = folder()
  const lists: AppUpdate[] = []
  const app = openApp(workspace, batch => lists.push(...batch))
  const id = app.newThread()
  const seen: ChatUpdate[] = []
  expect(app.listen(id, batch => seen.push(...batch))).toBe(true)
  expect(app.listen(id, () => {})).toBe(false)
  app.thread(id)!.send({ text: 'hello from the app', quotes: [], attachments: [], thinking: 'off' })
  await until(() => seen.some(u => u.kind === 'running' && u.value === false))
  await until(() => lists.some(u => u.kind === 'lists'))

  const sidebar = await app.sidebar()
  expect(sidebar.name).toBe(basename(workspace))
  expect(sidebar.open.map(row => row.id)).toEqual([id])

  const out = join(workspace, 'out.md')
  expect(app.exportTarget(id, false)!.name.endsWith('.md')).toBe(true)
  await app.export(id, out, false)
  expect(readFileSync(out, 'utf8')).toContain('hello from the app')

  expect(app.close(id)).toBe(true)
  expect(app.thread(id)).toBeNull()
  expect((await app.threadRows()).find(row => row.id === id)?.open).toBe(false)
  expect(app.openSaved(id)).toBe(id)
}, 90_000)

test('switching project starts a thread there', () => {
  const app = openApp(folder(), () => {})
  const other = folder()
  const first = app.newThread()
  const second = app.switchProject(other, first)
  expect(app.workspace()).toBe(other)
  expect(app.thread(first)).toBeNull()
  expect(app.thread(second)).not.toBeNull()
  expect(() => app.browse(join(other, 'nowhere'))).toThrow('not a folder')
})

test('a message for a conversation that is not there is refused', () => {
  const app = openApp(folder(), () => {})
  expect(app.handOver('no-such-thread', 'x')).rejects.toThrow('no conversation')
})
