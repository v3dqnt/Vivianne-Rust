// For tests: a Usage page's calls that answer from a made-up page and keep what was asked.
import type { UsageAsk, UsagePage } from '../../bridge'
import type { UsageCalls } from './Usage'

const empty = { headers: ['Model'], rows: [] }

export const page = (over: Partial<UsagePage> = {}): UsagePage => ({
  totals: [[{ label: 'Requests', value: '0' }]],
  note: 'From this computer.',
  agents: [],
  quiet: true,
  points: [],
  axes: { tokens: [], cost: [] },
  models: empty,
  days: empty,
  year: { figures: [{ label: 'Active days', value: '3' }], days: [], most: 1, months: [] },
  ...over,
})

export const standIn = (made: (ask: UsageAsk) => UsagePage) => {
  const asked: UsageAsk[] = []
  const calls: UsageCalls = { version: () => 1, page: async ask => (asked.push(ask), made(ask)) }
  return { calls, asked }
}

