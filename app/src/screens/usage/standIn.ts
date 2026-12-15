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


/** A made-up page as full as a few months of use make it: two months of days, a table row per model and per day, a
 * year of the heatmap, two agents. The frame test draws this, since an empty page costs nothing to draw. */
export const busy = (): UsagePage => {
  const said = (value: number) => (value >= 1e6 ? `${(value / 1e6).toFixed(1)}M` : `${Math.round(value / 1e3)}K`)
  const points = Array.from({ length: 58 }, (_, at) => {
    const processed = ((at * 7919) % 97) * 40_000
    const cached = Math.round(processed * 0.8)
    const cost = processed / 2_000_000
    return { label: `${(at % 30) + 1} Oct`, processed, cached, cost, said: { processed: said(processed), cached: said(cached), cost: `$${cost.toFixed(2)}` } }
  })
  const headers = (first: string) => [first, 'Requests', 'Input', 'Cache read', 'Cache write', 'Output', 'Processed', 'Est. cost']
  const row = (name: string, at: number) => [name, String(at * 3 + 1), said(at * 91_000), said(at * 820_000), said(at * 40_000), said(at * 9_000), said(at * 960_000), `$${(at * 0.37).toFixed(2)}`]
  const figure = (label: string) => ({ label, value: '12.3M' })
  const days = Array.from({ length: 371 }, (_, at) => {
    const date = new Date(Date.UTC(2025, 11, 1) + at * 86_400_000).toISOString().slice(0, 10)
    const value = (at * 37) % 11 < 4 ? 0 : (at * 37) % 11
    return { date, requests: value, tokens: value * 1000, value, tip: `${date}: ${value} requests` }
  })
  return page({
    totals: [['Processed tokens', 'Input (uncached)', 'Cache read', 'Cache write'].map(figure), ['Output tokens', 'Estimated cost', 'Saved by caching', 'Requests'].map(figure)],
    agents: [
      { id: 'claude-acp', name: 'Claude Code', signIn: 'account', unreported: null, reported: '4d ago', spent: '2 requests', limits: [{ name: '5-hour limit', share: 0, state: 'Reset' }, { name: 'Weekly limit', share: 0.06, state: '6% used' }], used: true, liveProblem: null, figures: [], models: [] },
      { id: 'codex-acp', name: 'Codex', signIn: null, unreported: 'Signed in, as last found.', reported: null, spent: '2 requests', limits: [], used: true, liveProblem: null, figures: [], models: [] },
    ],
    quiet: false,
    points,
    axes: { tokens: [4e6, 3e6, 2e6, 1e6, 0].map(value => ({ value, label: said(value) })), cost: [2, 1.5, 1, 0.5, 0].map(value => ({ value, label: `$${value}` })) },
    models: { headers: headers('Model'), rows: Array.from({ length: 14 }, (_, at) => row(`provider/model-${at + 1}`, at + 1)) },
    days: { headers: headers('Day'), rows: Array.from({ length: 31 }, (_, at) => row(`${at + 1} Oct`, at + 1)) },
    year: { figures: ['Active days', 'Longest streak', 'Current streak', 'Busiest day'].map(figure), days, most: 10, months: Array.from({ length: 12 }, (_, at) => ({ week: at * 4 + 1, name: ['Dec', 'Jan', 'Feb', 'Mar', 'Apr', 'May', 'Jun', 'Jul', 'Aug', 'Sep', 'Oct', 'Nov'][at]! })) },
  })
}
