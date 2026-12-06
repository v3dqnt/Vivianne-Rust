// The Memory page from TypeScript, on an empty folder in the run's own home. Nothing here searches, saves an engine or
// touches Hindsight: those load a model or ask the key store.
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { memory } from './index'

test("a project's memory switches and pages are saved", async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-memory-'))
  await memory.setSwitch(root, 'remember', true)
  await memory.setSwitch(root, 'refuseSecrets', true)
  const pages = await memory.savePages(root, [
    { name: 'Stack', question: 'Which tools does the project use?' },
    { name: ' ', question: '' },
  ])
  expect(pages.map(p => p.name)).toEqual(['Stack'])
  const facts = await memory.facts(root)
  expect(facts.remember && facts.refuseSecrets).toBe(true)
  expect(facts.pages).toEqual(pages)
  expect(memory.setSwitch(root, 'forget' as never, true)).rejects.toThrow('no memory switch')
  await memory.erase(root)
})

test('the search engine is read, and one that names no provider is refused', () => {
  expect(memory.engine().prefer).toBe('local')
  expect(memory.saveEngine('cloud', 'nobody', 'm')).rejects.toThrow('cloud provider')
})
