import { expect, test } from 'bun:test'
import { elapsed, lit, spent } from './loader'

test('a cell rises, falls and rests dim, every cycle', () => {
  expect(lit(0)).toBeCloseTo(0.15)
  expect(lit(160)).toBeCloseTo(1)
  expect(lit(600)).toBeCloseTo(0.15)
  expect(lit(650 + 160)).toBeCloseTo(1)
  expect(lit(-490)).toBeCloseTo(1)
})

test('times read in tenths, then minutes; a finished step in words', () => {
  expect(elapsed(0)).toBe('0.0s')
  expect(elapsed(12_345)).toBe('12.3s')
  expect(elapsed(125_100)).toBe('2m 05.1s')
  expect(spent(400)).toBe('1 second')
  expect(spent(4_200)).toBe('4 seconds')
  expect(spent(130_000)).toBe('2 minutes')
})
