// Every call the app declares on the add-on must be one the add-on exports, or a page ships without its other half.
import { expect, test } from 'bun:test'
import { readFileSync } from 'node:fs'
import { join } from 'node:path'
import { native } from './native'

test('the add-on has every function the app calls on it', () => {
  const source = readFileSync(join(import.meta.dir, 'native.ts'), 'utf8')
  const start = source.indexOf('export const native = require(')
  const declared = [...source.slice(start, source.indexOf('\n}', start)).matchAll(/^ {2}(\w+)\(/gm)].map(found => found[1]!)
  expect(declared.length).toBeGreaterThan(100)
  expect(declared.filter(name => typeof (native as unknown as Record<string, unknown>)[name] !== 'function')).toEqual([])
})
