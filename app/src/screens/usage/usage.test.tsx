// The Usage page drawn offscreen over stand-in figures.
import { expect, test } from 'bun:test'
import type { UsageAsk } from '../../bridge'
import { mount } from '../../ui/harness'
import { Usage, type UsageCalls } from './Usage'

test('the figures are drawn and a longer range is asked for', async () => {
  const asked: UsageAsk[] = []
  const table = { headers: ['Model', 'Tokens'], rows: [['sample-model', '1,200']] }
  const calls: UsageCalls = {
    version: () => 1,
    page: async ask => {
      asked.push(ask)
      return { totals: [[{ label: 'Requests', value: '12' }]], note: 'From this computer.', agents: [], quiet: false, points: [{ label: 'Mon', processed: 900, cached: 300, cost: 0 }], models: table, days: table, year: { figures: [], days: [{ date: '2026-01-01', requests: 1, tokens: 5, value: 5 }], most: 5, months: [] } }
    },
  }
  const screen = await mount(<Usage calls={calls} />)
  await screen.shows('sample-model')
  if (process.env.SHOT) await screen.window.screenshot({ path: process.env.SHOT })
  await screen.press('range-all')
  await screen.until(() => asked.at(-1)?.range === 'all')
  expect(asked[0]!.range).toBe('month')
  screen.unmount()
}, 120_000)
