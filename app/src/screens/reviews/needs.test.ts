import { expect, test } from 'bun:test'
import type { PullExtra, PullRow } from '../../bridge'
import { groupPulls, needOf, sizeWords, standingWords } from './needs'

const row = (number: number, extra: Partial<PullExtra> | null, state: PullRow['state'] = 'open'): PullRow => ({
  number, title: `t${number}`, state, author: 'a', updated: 'now', branch: 'b',
  extra: extra && { added: 3, removed: 1, files: 2, checks: 'passing', decision: 'none', mergeable: 'yes', requested: false, mine: false, ...extra },
})

test('each pull request is in the one group its need puts it in, by the order of the rules', () => {
  expect(needOf(row(1, { mine: true, checks: 'failing' }))).toBe('fix')
  expect(needOf(row(2, { mine: true, decision: 'changes' }))).toBe('fix')
  expect(needOf(row(3, { mine: true, mergeable: 'no' }))).toBe('fix')
  expect(needOf(row(4, { mine: true }))).toBe('ready')
  expect(needOf(row(5, { mine: true, decision: 'approved', checks: 'none' }))).toBe('ready')
  expect(needOf(row(6, { mine: true, decision: 'required' }))).toBe('waiting')
  expect(needOf(row(7, { mine: true, checks: 'running' }))).toBe('waiting')
  expect(needOf(row(8, { mine: true, mergeable: 'unknown' }))).toBe('waiting')
  expect(needOf(row(9, { requested: true }))).toBe('review')
  expect(needOf(row(10, {}))).toBe('others')
  // A draft is a draft, even yours with failing checks or one that asks for you.
  expect(needOf(row(11, { mine: true, checks: 'failing' }, 'draft'))).toBe('drafts')
  expect(needOf(row(12, { requested: true }, 'draft'))).toBe('drafts')
  // Someone else's with failing checks is not yours to fix.
  expect(needOf(row(13, { checks: 'failing', requested: true }))).toBe('review')
})

test('groups come in order, none is empty, and every row is in exactly one', () => {
  const rows = [row(1, { mine: true }), row(2, { requested: true }), row(3, {}), row(4, { mine: true, checks: 'failing' }), row(5, {}, 'draft')]
  const groups = groupPulls(rows)
  expect(groups.map(g => g.need)).toEqual(['review', 'fix', 'ready', 'drafts', 'others'])
  expect(groups.flatMap(g => g.rows.map(r => r.number)).sort()).toEqual([1, 2, 3, 4, 5])
})

test('a list without standing is one flat group, not guessed at', () => {
  const groups = groupPulls([row(1, null), row(2, null)])
  expect(groups.map(g => [g.need, g.rows.length])).toEqual([['all', 2]])
  expect(standingWords(row(1, null))).toEqual([])
  expect(sizeWords(row(1, null))).toBe('')
})

test('a row says its standing in words', () => {
  expect(standingWords(row(1, { checks: 'failing', decision: 'changes', mergeable: 'no' }))).toEqual(['checks failing', 'changes requested', 'conflicts'])
  expect(sizeWords(row(1, { files: 1 }))).toBe('+3 −1 · 1 file')
})
