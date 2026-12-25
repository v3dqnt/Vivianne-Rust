import { expect, test } from 'bun:test'
import type { Found } from '../../bridge'
import { findingId } from '../../ui/findings'
import { heads, lines, standing } from './ready'

const finding = (severity: string, path: string | null, text = 'x') => ({ severity, location: path ? `${path}:1` : 'everywhere', text, path, line: path ? 1 : null })
const found = (...findings: ReturnType<typeof finding>[]): Found => ({ standing: 'Reviewed by m.', findings, failed: null })
const work = [{ path: 'a.rs', mark: 'M' }, { path: 'b.rs', mark: 'U' }, { path: 'c.rs', mark: 'A' }]

test('a finding stands until it is dismissed or its file is edited', () => {
  const review = found(finding('High', 'a.rs', 'one'), finding('High', 'c.rs', 'two'), finding('Low', null, 'three'))
  expect(standing(review, [], []).map(e => e.at)).toEqual([0, 1, 2])
  expect(standing(review, [findingId(review.findings[0]!)], []).map(e => e.at)).toEqual([1, 2])
  expect(standing(review, [], ['c.rs']).map(e => e.at)).toEqual([0, 2])
  expect(standing(null, [], [])).toEqual([])
})

test('the strip counts conflicts, serious findings, unviewed files, debugging and secrets and names where, never the text', () => {
  const inspect = {
    marks: {},
    scan: { debug: [{ path: 'a.rs', line: 4, kind: 'a console.log' }], secrets: [{ path: 'c.rs', line: 9, kind: 'an access token or key' }], more: false },
  }
  const h = heads({ work, found: found(finding('High', 'a.rs'), finding('Low', 'a.rs')), dismissed: [], outOfDate: [], viewed: path => path === 'a.rs', inspect })
  expect(h).toMatchObject({ conflicts: 1, serious: 1, unviewed: 2 })
  const said = lines(h, true)
  expect(said.map(l => l.id)).toEqual(['conflicts', 'secrets', 'serious', 'debug', 'unviewed'])
  expect(said.find(l => l.id === 'secrets')?.where).toEqual(['c.rs:9, an access token or key'])
  expect(said.find(l => l.id === 'conflicts')?.warn).toBe(true)
})

test('a review whose files were edited, or findings dismissed, no longer count as open', () => {
  const review = found(finding('High', 'a.rs'), finding('Medium', 'c.rs'))
  const h = heads({ work, found: review, dismissed: [], outOfDate: ['a.rs'], viewed: () => true, inspect: null })
  expect(h.serious).toBe(1)
  const none = heads({ work: [{ path: 'a.rs', mark: 'M' }], found: review, dismissed: review.findings.map(findingId), outOfDate: [], viewed: () => true, inspect: null })
  expect(lines(none, true)).toEqual([])
})
