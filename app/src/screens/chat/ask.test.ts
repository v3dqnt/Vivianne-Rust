// A message said for the voice: sent as an ordinary message, and the agent's last reply comes back when the run ends.
import { expect, test } from 'bun:test'
import { standIn } from './standIn'
import { createThreadStore } from './store'

test('the reply comes back once the run that began ends', async () => {
  const { chat, asked } = standIn()
  const store = createThreadStore(chat, async () => {})
  const reply = store.ask('list the files')
  expect(asked.at(-1)?.[0]).toBe('send')
  store.apply([{ kind: 'running', value: true }])
  store.apply([{ kind: 'appended', value: { kind: 'assistant', value: 'There are three files.' } }, { kind: 'running', value: false }])
  expect(await reply).toBe('There are three files.')
})

test('a question asked while a run is under way is not answered with that run', async () => {
  const { chat, taken } = standIn()
  const store = createThreadStore(chat, async () => {})
  store.apply([{ kind: 'running', value: true }])
  taken.next = 'words'
  const reply = store.ask('and then?')
  store.apply([{ kind: 'appended', value: { kind: 'assistant', value: 'Old answer.' } }, { kind: 'running', value: false }])
  store.apply([{ kind: 'running', value: true }])
  store.apply([{ kind: 'appended', value: { kind: 'assistant', value: 'Fresh answer.' } }, { kind: 'running', value: false }])
  expect(await reply).toBe('Fresh answer.')
})

test('a message the agent would not take is answered at once, and says so', async () => {
  const { chat, taken } = standIn()
  taken.next = 'nothing'
  const store = createThreadStore(chat, async () => {})
  expect(await store.ask('x')).toContain('could not')
})

test('a problem is shown in the box', () => {
  const { chat } = standIn()
  const store = createThreadStore(chat, async () => {})
  store.fail('no microphone')
  expect(store.snapshot().problem).toBe('no microphone')
})
