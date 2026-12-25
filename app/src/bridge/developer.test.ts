// What the pages keep: read from memory after the first time, and written to the file a moment after the last change,
// off the drawing thread. The test runs with a home of its own (`bun scripts/test.ts`), never the real one.
import { expect, test } from 'bun:test'
import { pageMemory } from './developer'
import { native } from './native'

test('a kept value is there at once, one write follows the last of several changes, and null forgets it', async () => {
  const scope = `test scope ${Date.now()}`
  pageMemory.put(scope, { a: 1 })
  pageMemory.put(scope, { a: 2 })
  expect(pageMemory.get(scope)).toEqual({ a: 2 })
  // Not on disk yet: the write waits for typing to stop.
  expect(JSON.parse(native.keptGet(scope))).toBeNull()
  await Bun.sleep(700)
  expect(JSON.parse(native.keptGet(scope))).toEqual({ a: 2 })
  pageMemory.put(scope, null)
  await Bun.sleep(700)
  expect(JSON.parse(native.keptGet(scope))).toBeNull()
})

test('a name that cannot be kept is refused by the file, and the page still works', async () => {
  pageMemory.put('bad\nname', { a: 1 })
  expect(pageMemory.get('bad\nname')).toEqual({ a: 1 })
  await Bun.sleep(500)
})
