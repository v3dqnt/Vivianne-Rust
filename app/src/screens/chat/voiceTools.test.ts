import { expect, test } from 'bun:test'
import { createTools, findModel, type SkillHit } from './voiceTools'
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

const skill = (name: string, on = true): SkillHit => ({ name, category: 'Testing & QA', description: `${name} things`, on })

function withSkills(found: (query: string) => SkillHit[]) {
  const asked: string[] = []
  const store = { snapshot: () => ({ running: false, items: [], controls: { mode: 'ask', team: null }, thinking: 'low', model: 'm' }), ask: async (text: string) => { asked.push(text); return 'done' }, models: () => [{}] } as never
  const tools = createTools(store, { findSkills: async (query: string) => found(query), setAdvisor: async () => '', changeCouncil: async () => '' }, () => {})
  return { asked, tools }
}

test('use_skill hands the agent one skill and its task, and starts nothing when it is unclear or off', async () => {
  const { asked, tools } = withSkills(query => (query === 'tdd' ? [skill('tdd')] : query === 'test' ? [skill('tdd'), skill('e2e-testing')] : query === 'old' ? [skill('old', false)] : []))
  expect(await tools.run('use_skill', { name: 'tdd', task: 'fix the parser' })).toStartWith('Started')
  expect(asked).toHaveLength(1)
  expect(asked[0]).toContain('"tdd"')
  expect(asked[0]).toContain('fix the parser')
  expect(await tools.run('use_skill', { name: 'test' })).toContain('several skills fit')
  expect(await tools.run('use_skill', { name: 'old' })).toContain('switched off')
  expect(await tools.run('use_skill', { name: 'nothing' })).toStartWith('Not started')
  expect(asked).toHaveLength(1)
})

test('find_skill lists the best matches with their category', async () => {
  const { tools } = withSkills(() => [skill('tdd'), skill('old', false)])
  const text = await tools.run('find_skill', { query: 'tests' })
  expect(text).toContain('tdd [Testing & QA]')
  expect(text).toContain('(switched off)')
})
