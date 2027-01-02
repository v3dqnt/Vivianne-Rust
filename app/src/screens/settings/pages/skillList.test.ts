import { expect, test } from 'bun:test'
import type { SkillRow } from '../../../bridge/types/skills'
import { groupByCategory } from './SkillList'

const row = (name: string, category: string): SkillRow => ({ name, description: '', origin: 'own', on: true, model_invocable: true, category })

test('skills are grouped by category, the biggest first and Other last', () => {
  const groups = groupByCategory([row('a', 'Other'), row('b', 'Security'), row('c', 'Testing & QA'), row('d', 'Testing & QA'), row('e', 'Other'), row('f', 'Other')])
  expect(groups.map(g => [g.category, g.rows.length])).toEqual([['Testing & QA', 2], ['Security', 1], ['Other', 3]])
})
