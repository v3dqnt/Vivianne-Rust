// The one model picker: a rail of providers and agents, the models of the one in view, and an effort bar only where
// the caller asks for it.
import { expect, test } from 'bun:test'
import { mount } from './harness'
import { ModelPanel, seatsFrom, type Seat } from './modelPanel'

const seats: Seat[] = [
  ...seatsFrom([
    { provider: 'anthropic', id: 'opus', name: 'Opus' },
    { provider: 'anthropic', id: 'haiku', name: 'Haiku' },
    { provider: 'openai', id: 'gpt', name: 'GPT' },
  ]),
  { id: 'agent', name: 'Claude Code', kind: 'agent', mark: 'claude-code', models: [{ id: 'sonnet', name: 'Sonnet' }] },
]

test('the rail names each provider and agent, a press shows its models, and typing looks across all of them', async () => {
  const picked: string[][] = []
  const screen = await mount(<ModelPanel seats={seats} chosen={{ seat: 'anthropic', model: 'opus' }} onPick={(seat, id) => picked.push([seat, id])} />)
  // The chosen seat opens first.
  await screen.until(() => screen.there('model-anthropic-opus'))
  expect(await screen.there('model-openai-gpt')).toBe(false)
  await screen.press('seat-openai')
  await screen.until(() => screen.there('model-openai-gpt'))
  expect(await screen.there('model-anthropic-opus')).toBe(false)
  await screen.press('seat-agent')
  await screen.press('model-agent-sonnet')
  expect(picked.at(-1)).toEqual(['agent', 'sonnet'])
  // Typing is not held to the seat in view.
  await screen.type('model-search', 'h a i')
  await screen.until(() => screen.there('model-anthropic-haiku'))
  expect(await screen.there('model-agent-sonnet')).toBe(false)
  screen.unmount()
}, 120_000)

test('the effort bar is there only where effort is passed, and a press sets the level', async () => {
  const levels = [{ id: 'low', label: 'Low' }, { id: 'medium', label: 'Medium' }, { id: 'high', label: 'High' }]
  const set: string[] = []
  const without = await mount(<ModelPanel seats={seats} chosen={null} onPick={() => {}} />)
  await without.until(() => without.there('seat-rail'))
  expect(await without.there('effort-high')).toBe(false)
  without.unmount()

  const screen = await mount(<ModelPanel seats={seats} chosen={null} onPick={() => {}} effort={{ levels, value: 'medium', onChange: id => set.push(id) }} />)
  await screen.until(() => screen.there('effort-high'))
  expect(await screen.window.getByTestId('effort-label').textContent()).toBe('Medium')
  await screen.press('effort-high')
  expect(set).toEqual(['high'])
  screen.unmount()
}, 120_000)

test('a coding agent in the list shows its own models beside it, and one is picked from there or the agent on its default', async () => {
  const agents: Seat[] = seatsFrom([
    { provider: 'harness', id: 'claude-acp', name: 'Claude Code', agentModels: [{ id: 'sonnet-5-5', name: 'Sonnet 5.5' }, { id: 'opus-5-5', name: 'Opus 5.5' }] },
    { provider: 'harness', id: 'bare-acp', name: 'Bare Agent' },
  ])
  const picked: (string | undefined)[][] = []
  const screen = await mount(<ModelPanel seats={agents} chosen={null} onPick={(seat, id, sub) => picked.push([seat, id, sub])} />)
  await screen.until(() => screen.there('model-harness-claude-acp'))
  // An agent that has not offered models yet is picked on its own.
  await screen.press('model-harness-bare-acp')
  expect(picked.at(-1)).toEqual(['harness', 'bare-acp', undefined])
  // One that has opens its models beside it instead of being picked.
  expect(await screen.there('model-beside')).toBe(false)
  await screen.press('model-harness-claude-acp')
  await screen.until(() => screen.there('sub-harness-claude-acp-opus-5-5'))
  expect(picked).toHaveLength(1)
  await screen.shows('Coding agents › Claude Code')
  await screen.press('sub-harness-claude-acp-sonnet-5-5')
  expect(picked.at(-1)).toEqual(['harness', 'claude-acp', 'sonnet-5-5'])
  await screen.press('model-harness-claude-acp')
  await screen.press('sub-harness-claude-acp-default')
  expect(picked.at(-1)).toEqual(['harness', 'claude-acp', undefined])
  screen.unmount()
}, 120_000)
