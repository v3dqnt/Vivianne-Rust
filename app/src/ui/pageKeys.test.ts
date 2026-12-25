import { expect, test } from 'bun:test'
import { actionOf } from './pageKeys'

test('the page keys are plain letters, and a held modifier makes them something else', () => {
  expect(actionOf({ key: 'j' })).toBe('next')
  expect(actionOf({ key: 'k' })).toBe('previous')
  expect(actionOf({ key: 'enter' })).toBe('open')
  expect(actionOf({ key: 'v' })).toBe('viewed')
  expect(actionOf({ key: '/' })).toBe('search')
  expect(actionOf({ key: '?' })).toBe('help')
  expect(actionOf({ key: '/', modifiers: { shift: true } as never })).toBe('help')
  expect(actionOf({ key: 'j', modifiers: { ctrl: true } as never })).toBeNull()
  expect(actionOf({ key: 'v', modifiers: { cmd: true } as never })).toBeNull()
  expect(actionOf({ key: 'x' })).toBeNull()
})
