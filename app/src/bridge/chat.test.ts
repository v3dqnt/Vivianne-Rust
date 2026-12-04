// A conversation from TypeScript, through the add-on, against the offline provider. `bun run test` builds the add-on
// and gives it a temporary home.
import { expect, test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { openChat, type ChatUpdate } from './index'

async function until(done: () => boolean) {
  const end = Date.now() + 60_000
  while (!done()) {
    if (Date.now() > end) throw new Error('timed out')
    await Bun.sleep(20)
  }
}

test('a message streams back and ends', async () => {
  const seen: ChatUpdate[] = []
  const chat = openChat(mkdtempSync(join(tmpdir(), 'viv-ws-')), batch => seen.push(...batch))
  chat.send({ text: 'hi', quotes: [], attachments: [], thinking: 'off' })
  await until(() => seen.some(u => u.kind === 'running' && u.value === false))
  expect(chat.items()[0]).toEqual({ kind: 'user', value: 'hi' })
  expect(seen.filter(u => u.kind === 'appended').length).toBeGreaterThan(8)
}, 90_000)

test('a bad workspace or message is an error, not a crash', () => {
  const chat = openChat(mkdtempSync(join(tmpdir(), 'viv-ws-')), () => {})
  expect(() => chat.sendRaw('not json')).toThrow()
  expect(chat.items()).toEqual([])
  expect(chat.work()).toBeNull()
  expect(() => chat.stopJob('nothing')).toThrow()
})

test('a sign-in run in a terminal is reported in the conversation', async () => {
  const chat = openChat(mkdtempSync(join(tmpdir(), 'viv-ws-')), () => {})
  chat.signedIn('Codex')
  await until(() => JSON.stringify(chat.items()).includes('Codex is signed in. Send your message again.'))
}, 90_000)
