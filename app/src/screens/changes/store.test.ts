// The Changes page's state, over a repository of its own.
import { expect, test } from 'bun:test'
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createChangesStore } from './store'

test('a move asked for while another runs is done after it, not dropped', async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-queue-'))
  expect(Bun.spawnSync(['git', 'init', '-q'], { cwd: root }).exitCode).toBe(0)
  writeFileSync(join(root, 'a.txt'), 'one\n')
  writeFileSync(join(root, 'b.txt'), 'two\n')
  const store = createChangesStore(root)
  await store.refresh()
  await Promise.all([store.stage(['a.txt']), store.stage(['b.txt'])])
  expect(store.get().view!.work.map(file => [file.path, file.staged])).toEqual([['a.txt', true], ['b.txt', true]])
  expect(store.get().busy).toBeNull()
}, 60_000)
