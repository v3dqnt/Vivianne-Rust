import { expect, test } from 'bun:test'
import { countViewed, fingerprint, isViewed, matchesFilter, startsFolded, step, stillHeld, viewedWords } from './diffFiles'

test('a fingerprint is steady and changes with the diff', () => {
  expect(fingerprint('+a\n')).toBe(fingerprint('+a\n'))
  expect(fingerprint('+a\n')).not.toBe(fingerprint('+b\n'))
  expect(fingerprint('')).toHaveLength(16)
})

test('lock files and generated files start folded, source files do not', () => {
  for (const path of ['Cargo.lock', 'app/bun.lock', 'web/dist/app.js', 'a.min.js', 'x/api.pb.go', 'node_modules/a/b.js']) expect(startsFolded(path)).toBe(true)
  for (const path of ['src/lock.rs', 'src/distance.ts', 'README.md']) expect(startsFolded(path)).toBe(false)
})

test('the filter wants every word, in any case', () => {
  expect(matchesFilter('crates/host/src/Pulls.rs', 'host pulls')).toBe(true)
  expect(matchesFilter('crates/host/src/Pulls.rs', 'host issues')).toBe(false)
  expect(matchesFilter('a.rs', '  ')).toBe(true)
})

test('next and previous stop at the ends and start from the first or last when nothing is current', () => {
  const paths = ['a', 'b', 'c']
  expect(step(paths, 'a', 1)).toBe('b')
  expect(step(paths, 'c', 1)).toBe('c')
  expect(step(paths, 'a', -1)).toBe('a')
  expect(step(paths, null, 1)).toBe('a')
  expect(step(paths, null, -1)).toBe('c')
  expect(step(paths, 'gone', 1)).toBe('a')
  expect(step([], 'a', 1)).toBeNull()
})

test('a viewed tick clears when that file changes or leaves the change, and the others keep theirs', () => {
  const before = { 'a.rs': fingerprint('one'), 'b.rs': fingerprint('two'), 'c.rs': fingerprint('three') }
  const ticks = { ...before }
  expect(countViewed(ticks, before)).toBe(3)
  const after = { 'a.rs': fingerprint('one'), 'b.rs': fingerprint('two edited') }
  expect(isViewed(ticks, 'b.rs', after['b.rs'])).toBe(false)
  expect(countViewed(ticks, after)).toBe(1)
  expect(stillHeld(ticks, after)).toEqual({ 'a.rs': before['a.rs'] })
  expect(viewedWords(4, 11)).toBe('4 of 11 viewed')
})
