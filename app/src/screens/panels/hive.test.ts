import { expect, test } from 'bun:test'
import { hiveOf, tally } from './ActivityPanel'

const line = (id: string, under: string, more: { foreman?: boolean; squad?: string } = {}) => ({ id, title: id, under, stoppable: true, ...more })

test('subagents group under their foremen and the rest come last', () => {
  const lines = [
    line('w1', 'running · 3 tool calls · 5s', { squad: 'f1' }),
    line('f1', 'running · 1 tool calls · 9s', { foreman: true }),
    line('w2', 'waiting its turn · 0 tool calls · 1s', { squad: 'f1' }),
    line('loose', 'completed · 4 tool calls · 20s'),
  ]
  const hive = hiveOf(lines)
  expect(hive.map(g => g.lead?.id ?? null)).toEqual(['f1', null])
  expect(hive[0]!.squad.map(l => l.id)).toEqual(['w1', 'w2'])
  expect(hive[1]!.squad.map(l => l.id)).toEqual(['loose'])
  expect(tally(hive[0]!.squad)).toBe('1 running, 1 waiting')
})
