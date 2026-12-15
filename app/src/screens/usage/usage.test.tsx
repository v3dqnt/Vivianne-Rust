// The Usage page drawn offscreen over stand-in figures. The words are the old page's.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { page, standIn } from './standIn'
import { Usage } from './Usage'

test('an empty range says so, each agent is in the list and shows its account when picked, and a longer range is asked for', async () => {
  const agent = { id: 'claude-acp', name: 'Claude', signIn: 'account' as const, unreported: null, reported: '5m ago', spent: 'nothing', used: true, liveProblem: null, figures: [], models: [], limits: [{ name: '5 hour limit', share: 0.4, state: '40% used' }] }
  const other = { id: 'codex-acp', name: 'Codex', signIn: null, unreported: 'Sign-in not reported yet.', reported: null, spent: 'nothing', used: false, liveProblem: null, figures: [], models: [], limits: [] }
  const { calls, asked } = standIn(() => page({ agents: [agent, other] }))
  const screen = await mount(<Usage calls={calls} />)
  for (const words of [
    'Nothing recorded in this range. Graphs and tables fill in as you chat.',
    'Coding agents', 'Claude', 'Limits read live from its account', '5 hour limit', '40% used',
    'Codex', 'Not used in this range',
    'Activity over a year', 'Active days',
  ]) await screen.shows(words)
  expect(screen.said()).not.toContain('Tokens by day')
  expect(screen.said()).not.toContain('By model')
  expect(await screen.there('limit-claude-acp-0')).toBe(true)
  expect(asked[0]).toEqual({ range: 'month', mode: 'daily' })
  await screen.press('agent-codex-acp')
  for (const words of ['Sign-in not reported yet.', 'Session limits: none reported by this agent.']) await screen.shows(words)
  await screen.press('range-all')
  await screen.until(() => asked.at(-1)?.range === 'all')
  screen.unmount()
}, 120_000)
