// The mini characters from TypeScript, drawn into a home of its own.
import { existsSync } from 'node:fs'
import { expect, test } from 'bun:test'
import { characters } from './index'

test('a listed character is drawn to pictures, and nothing else is looked up', async () => {
  const offered = characters.offered()
  expect(offered.names).toContain('robot')
  const loop = await characters.frames('robot', offered.animations[0])
  expect(loop.paths.length).toBeGreaterThan(0)
  expect(loop.paths.every(path => existsSync(path))).toBe(true)
  expect(characters.frames('../..', 'idle')).rejects.toThrow('no such character')
}, 60000)
