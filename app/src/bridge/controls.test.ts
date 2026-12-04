// What a thread is set to, and what the message box offers, from TypeScript.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { openChat, type ChatUpdate } from './index'

const workspace = () => mkdtempSync(join(tmpdir(), 'viv-ws-'))

async function until(done: () => boolean) {
  const end = Date.now() + 60_000
  while (!done()) {
    if (Date.now() > end) throw new Error('timed out')
    await Bun.sleep(20)
  }
}

test('a slash command is offered and does what it says', async () => {
  const chat = openChat(workspace(), () => {})
  const offered = await chat.suggest('/pla', 4)
  expect(offered[0]?.command).toBe('/plan')
  expect(chat.command('/plan')).toBeNull()
  expect(chat.controls().mode).toBe('plan')
  expect(chat.command('/new')).toEqual({ kind: 'new_thread' })
})

test('a setting that does not exist is refused', () => {
  const chat = openChat(workspace(), () => {})
  chat.setSandbox('read-only')
  expect(() => chat.setSandbox('wide-open')).toThrow('no such file access mode')
  expect(() => chat.setMode('reckless' as never)).toThrow()
  expect(chat.controls().sandbox).toBe('read-only')
})

test('a finished reply brings the figures beside the message box', async () => {
  const seen: ChatUpdate[] = []
  const chat = openChat(workspace(), batch => seen.push(...batch))
  chat.runAutomation('Nightly', 'hi', [{ prompt: 'go on', askFirst: true }], 'off')
  await until(() => seen.some(u => u.kind === 'figures') && seen.some(u => u.kind === 'draft'))
  expect(seen).toContainEqual({ kind: 'title', value: 'Nightly' })
  expect(seen).toContainEqual({ kind: 'draft', value: 'go on' })
}, 90_000)
