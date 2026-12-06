// The Usage page from TypeScript, in a home of its own. No agent is started.
import { expect, test } from 'bun:test'
import { usage } from './index'

test('the page has its totals, a card for the two main agents and a year of days', async () => {
  const page = await usage.page({ range: 'month', mode: 'daily' })
  expect(page.totals.map(row => row.length)).toEqual([4, 4])
  expect(page.agents.map(agent => agent.id)).toEqual(expect.arrayContaining(['claude-acp', 'codex-acp']))
  expect(page.year.days).toHaveLength(53 * 7)
  expect(page.models.headers[0]).toBe('Model')
  expect(JSON.stringify(page)).not.toMatch(/"email"|"plan"|"organization"/)
  expect(typeof usage.version()).toBe('number')
})
