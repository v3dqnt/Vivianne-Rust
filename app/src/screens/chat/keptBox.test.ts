// What is typed in the box, and its thinking level, is kept for the next launch and put back.
import { expect, test } from 'bun:test'
import { standIn } from './standIn'
import { createThreadStore } from './store'

test('a saved draft and thinking level come back into an empty box', () => {
  const { chat } = standIn()
  chat.restoreComposer = () => ({ draft: 'half a thought', thinking: 'high' })
  const store = createThreadStore(chat, async () => {})
  expect(store.snapshot().draft).toBe('half a thought')
  expect(store.snapshot().thinking).toBe('high')
})

test('a saved box that cannot be read is the same as none', () => {
  const { chat } = standIn()
  chat.restoreComposer = () => {
    throw new Error('damaged')
  }
  const store = createThreadStore(chat, async () => {})
  expect(store.snapshot().draft).toBe('')
  expect(store.snapshot().problem).toBeNull()
})

test('typing is kept after a rest, once for a burst of keys', async () => {
  const { chat, kept } = standIn()
  const store = createThreadStore(chat, async () => {})
  store.setDraft('a')
  store.setDraft('ab')
  store.setDraft('abc')
  expect(kept).toHaveLength(0)
  await Bun.sleep(700)
  expect(kept).toEqual([['rememberComposer', 'abc', 'medium', false]])
})

test('a thinking level is kept at once, as chosen', () => {
  const { chat, kept } = standIn()
  const store = createThreadStore(chat, async () => {})
  store.setThinking('low')
  expect(kept).toEqual([['rememberComposer', '', 'low', true]])
})

test('a sent message is not kept as a draft', () => {
  const { chat, kept } = standIn()
  const store = createThreadStore(chat, async () => {})
  store.setDraft('send me')
  store.send()
  expect(store.snapshot().draft).toBe('')
  expect(kept.at(-1)).toEqual(['rememberComposer', '', 'medium', false])
})
