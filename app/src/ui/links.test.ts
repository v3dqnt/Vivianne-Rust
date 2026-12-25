import { expect, test } from 'bun:test'
import { safeLink } from './links'

test('only https github.com and linear.app addresses open', () => {
  expect(safeLink('https://github.com/o/r/pull/7')).toBe('https://github.com/o/r/pull/7')
  expect(safeLink('https://linear.app/team/issue/ENG-1')).toBe('https://linear.app/team/issue/ENG-1')
  expect(safeLink('https://www.github.com/o/r')).toBe('https://www.github.com/o/r')
})

test('look-alikes, other schemes, credentials and ports do not open', () => {
  for (const bad of [
    'http://github.com/o/r',
    'https://github.com@evil.com/x',
    'https://evilgithub.com/x',
    'https://github.com.evil.com/x',
    'https://notlinear.app/x',
    'javascript:alert(1)',
    'file:///etc/passwd',
    'https://user:pw@github.com/x',
    'https://github.com:8443/x',
    '//github.com/x',
    'github.com/o/r',
    '',
    null,
    undefined,
  ]) {
    expect(safeLink(bad as string)).toBeNull()
  }
})
