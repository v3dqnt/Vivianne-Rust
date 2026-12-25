// The Memory page from TypeScript, on an empty folder in the run's own home.
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { memory } from './index'

test("a project's memory is switched on, searched and erased", async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-memory-'))
  expect((await memory.facts(root)).remember).toBe(false)
  await memory.setSwitch(root, 'remember', true)
  await memory.setSwitch(root, 'extract', true)
  const facts = await memory.facts(root)
  expect(facts.remember && facts.extract).toBe(true)
  expect(facts.project.facts).toBe(0)
  expect(await memory.search(root, 'anything')).toEqual([])
  expect(memory.setSwitch(root, 'forget' as never, true)).rejects.toThrow('no memory switch')
  expect(memory.forget(root, 'nothing-has-this')).rejects.toThrow('no memory has that id')
  await memory.erase(root, 'project')
  expect((await memory.facts(root)).remember).toBe(false)
})
