import { expect, test } from 'bun:test'
import { findModel } from './voiceTools'
import { pick } from './voiceHelpers'

const models = [
  { provider: 'openai', id: 'gpt-5.5', name: 'GPT 5.5' },
  { provider: 'openai', id: 'gpt-5.5-mini', name: 'GPT 5.5 Mini' },
  { provider: 'anthropic', id: 'claude-opus-5-5', name: 'Claude Opus 5.5' },
] as never[]

test('a spoken model name picks the one model, and nothing when it is unclear', () => {
  expect(findModel(models, 'opus')?.id).toBe('claude-opus-5-5')
  expect(findModel(models, 'GPT 5.5 mini')?.id).toBe('gpt-5.5-mini')
  expect(findModel(models, 'gpt 5.5')?.id).toBe('gpt-5.5')
  expect(findModel(models, 'gpt')).toBeNull()
  expect(findModel(models, 'llama')).toBeNull()
  expect(findModel(models, '')).toBeNull()
})

test('a council member is found by a few of its words', () => {
  const members = [{ kind: 'api', value: 'a', name: 'Gemini 3 Pro' }, { kind: 'api', value: 'b', name: 'Gemini 3 Flash' }]
  expect(pick(members, 'gemini pro', m => m.name)?.value).toBe('a')
  expect(pick(members, 'gemini', m => m.name)).toBeNull()
})
