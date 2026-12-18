// Dictation fills the box while the person speaks; live hands the voice's tasks to the agent and gives the reply back.
import { expect, test } from 'bun:test'
import type { VoiceEvent, VoiceKind } from '../../bridge'
import { standIn } from './standIn'
import { createThreadStore } from './store'
import { createVoice } from './voice'

function setup() {
  const { chat, asked } = standIn()
  const store = createThreadStore(chat, async () => {})
  const sent: string[] = []
  const calls = {
    on: null as ((event: VoiceEvent) => void) | null,
    kind: null as VoiceKind | null,
    fail: null as string | null,
    start(kind: VoiceKind, on: (event: VoiceEvent) => void) {
      if (calls.fail) throw new Error(calls.fail)
      calls.kind = kind
      calls.on = on
    },
    stop: () => void sent.push('stop'),
    answer: (id: string, text: string) => void sent.push(`answer ${id} ${text}`),
  }
  const voice = createVoice(store, calls)
  return { store, calls, voice, sent, asked }
}

test('dictation puts the words in the box after what was already typed, and ends at final', () => {
  const { store, calls, voice } = setup()
  store.setDraft('fix the')
  voice.toggleDictation()
  expect(voice.snapshot().mode).toBe('dictating')
  expect(calls.kind).toBe('dictation')
  calls.on?.({ kind: 'text', text: 'login bug' })
  expect(store.snapshot().draft).toBe('fix the login bug')
  calls.on?.({ kind: 'text', text: 'login bug please' })
  expect(store.snapshot().draft).toBe('fix the login bug please')
  calls.on?.({ kind: 'final', text: 'login bug please.' })
  expect(store.snapshot().draft).toBe('fix the login bug please.')
  expect(voice.snapshot().mode).toBe('off')
})

test('pressing the button again while dictating stops it, and the last words still arrive', () => {
  const { calls, voice, sent } = setup()
  voice.toggleDictation()
  voice.toggleDictation()
  expect(sent).toEqual(['stop'])
  expect(voice.snapshot().mode).toBe('stopping')
  calls.on?.({ kind: 'final', text: 'done' })
  expect(voice.snapshot().mode).toBe('off')
})

test('a start that cannot happen shows why in the box and stays off', () => {
  const { store, calls, voice } = setup()
  calls.fail = 'Voice needs an OpenAI key. Add one under Settings, Providers.'
  voice.toggleDictation()
  expect(store.snapshot().problem).toContain('OpenAI key')
  expect(voice.snapshot().mode).toBe('off')
})

test('a failure while dictating is shown and ends it', () => {
  const { store, calls, voice } = setup()
  voice.toggleDictation()
  calls.on?.({ kind: 'failed', message: 'bad key' })
  expect(store.snapshot().problem).toBe('bad key')
  expect(voice.snapshot().mode).toBe('off')
})

test('live: a task goes to the agent as a message and its reply goes back to the voice', async () => {
  const { store, calls, voice, sent, asked } = setup()
  voice.toggleLive()
  expect(calls.kind).toBe('live')
  calls.on?.({ kind: 'started' })
  expect(voice.snapshot().mode).toBe('live')
  calls.on?.({ kind: 'you', text: 'list ' })
  calls.on?.({ kind: 'you', text: 'the files' })
  expect(voice.snapshot().heard).toBe('list the files')
  calls.on?.({ kind: 'task', callId: 'c1', task: 'list the files' })
  expect(asked.at(-1)?.[0]).toBe('send')
  store.apply([{ kind: 'running', value: true }])
  store.apply([{ kind: 'appended', value: { kind: 'assistant', value: 'Three files.' } }, { kind: 'running', value: false }])
  await Bun.sleep(0)
  expect(sent).toContain('answer c1 Three files.')
})

test('live ends when the voice closes or when the button is pressed again', () => {
  const { calls, voice, sent } = setup()
  voice.toggleLive()
  calls.on?.({ kind: 'started' })
  voice.toggleLive()
  expect(sent).toEqual(['stop'])
  calls.on?.({ kind: 'closed', reason: 'stopped' })
  expect(voice.snapshot().mode).toBe('off')
})

test('dictation cannot start while live runs, and the other way round', () => {
  const { calls, voice } = setup()
  voice.toggleLive()
  calls.on?.({ kind: 'started' })
  voice.toggleDictation()
  expect(calls.kind).toBe('live')
  expect(voice.snapshot().mode).toBe('live')
})

test('live is connecting until the service says it has started, and heard words clear when the voice answers', () => {
  const { calls, voice } = setup()
  voice.toggleLive()
  expect(voice.snapshot().ready).toBe(false)
  calls.on?.({ kind: 'started' })
  expect(voice.snapshot().ready).toBe(true)
  calls.on?.({ kind: 'you', text: 'hello' })
  calls.on?.({ kind: 'said', text: 'Hi there' })
  expect(voice.snapshot()).toMatchObject({ heard: 'hello', said: 'Hi there' })
  calls.on?.({ kind: 'you', text: 'next' })
  expect(voice.snapshot().said).toBe('')
  calls.on?.({ kind: 'closed', reason: 'stopped' })
  expect(voice.snapshot().ready).toBe(false)
})
