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
    report: (text: string) => void sent.push(`report ${text}`),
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
  calls.on?.({ kind: 'call', callId: 'c1', name: 'ask_vivianne', args: { task: 'list the files' } })
  await Bun.sleep(0)
  expect(asked.at(-1)?.[0]).toBe('send')
  // Answered at once, so the conversation goes on while the agent works.
  expect(sent.some(line => line.startsWith('answer c1 Started'))).toBe(true)
  store.apply([{ kind: 'running', value: true }])
  store.apply([{ kind: 'appended', value: { kind: 'assistant', value: 'Three files.' } }, { kind: 'running', value: false }])
  await Bun.sleep(0)
  expect(sent.some(line => line.startsWith('report ') && line.includes('Three files.'))).toBe(true)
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

test('loudness is kept apart from the call, scaled to 0 to 1, and goes quiet when the call ends', () => {
  const { calls, voice } = setup()
  voice.toggleLive()
  const before = voice.snapshot()
  calls.on?.({ kind: 'level', level: 40, voice: true })
  expect(voice.loudness.snapshot().level).toBeCloseTo(0.4)
  expect(voice.loudness.snapshot().voice).toBe(true)
  expect(voice.snapshot()).toBe(before)
  calls.on?.({ kind: 'level', level: 400, voice: false })
  expect(voice.loudness.snapshot().level).toBe(1)
  calls.on?.({ kind: 'closed', reason: 'stopped' })
  expect(voice.loudness.snapshot().level).toBe(0)
})

test('what the person says after a reply is a new sentence, not the end of the last one', () => {
  const { calls, voice } = setup()
  voice.toggleLive()
  calls.on?.({ kind: 'you', text: 'Hey, how ' })
  calls.on?.({ kind: 'you', text: 'are you' })
  expect(voice.snapshot().heard).toBe('Hey, how are you')
  calls.on?.({ kind: 'said', text: 'Good.' })
  calls.on?.({ kind: 'you', text: ' Bye' })
  expect(voice.snapshot()).toMatchObject({ heard: 'Bye', said: '' })
})

test('a finished call is kept with the thread: its words, its tasks and its recording', async () => {
  const { calls, voice, asked } = setup()
  voice.toggleLive()
  calls.on?.({ kind: 'started' })
  calls.on?.({ kind: 'you', text: 'hello ' })
  calls.on?.({ kind: 'you', text: 'there' })
  calls.on?.({ kind: 'said', text: 'Hi.' })
  calls.on?.({ kind: 'call', callId: 'c1', name: 'set_reasoning', args: { level: 'high' } })
  await Bun.sleep(0)
  // The recording is kept first, then the call ends: the thread is told once, with both.
  calls.on?.({ kind: 'recorded', id: 'rec-1', seconds: 61 })
  calls.on?.({ kind: 'closed', reason: 'done' })
  const saved = asked.filter(entry => entry[0] === 'saveCall')
  expect(saved).toHaveLength(1)
  const call = saved[0]![1] as { id: string; seconds: number; lines: { who: string; text: string }[]; tasks: { name: string; summary: string }[] }
  expect(call.id).toBe('rec-1')
  expect(call.seconds).toBe(61)
  expect(call.lines).toEqual([{ who: 'you', text: 'hello there' }, { who: 'vivianne', text: 'Hi.' }])
  expect(call.tasks[0]).toMatchObject({ name: 'set_reasoning', summary: 'high' })
})

test('a call that failed to connect leaves nothing in the thread', () => {
  const { calls, voice, asked } = setup()
  voice.toggleLive()
  calls.on?.({ kind: 'failed', message: 'no key' })
  expect(asked.some(entry => entry[0] === 'saveCall')).toBe(false)
})
