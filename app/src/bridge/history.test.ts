// The Changes page from TypeScript, on a repository of its own. No model is asked.
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { history } from './index'

const git = (root: string, ...args: string[]) => {
  const run = Bun.spawnSync(['git', '-c', 'user.name=Test', '-c', 'user.email=test@example.com', ...args], { cwd: root })
  expect(run.exitCode).toBe(0)
}

test('a change is listed, staged, committed and then found among the commits', async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-history-'))
  git(root, 'init', '-q')
  git(root, 'config', 'user.name', 'Test')
  git(root, 'config', 'user.email', 'test@example.com')
  writeFileSync(join(root, 'a.txt'), 'one\n')
  const page = history(root)
  expect(await page.refresh()).toBe(true)
  expect(page.view().work.map(w => [w.path, w.mark, w.staged])).toEqual([['a.txt', 'A', false]])
  await page.move('stage', ['a.txt'])
  await page.refresh()
  expect(page.view().work[0]!.staged).toBe(true)
  expect(page.discardQuestion(['a.txt']).title).toBe('Discard the changes to a.txt?')
  expect(page.commit('  ')).rejects.toThrow('Write a message')
  await page.commit('Add a')
  await page.refresh()
  const view = page.view()
  expect(view.work).toEqual([])
  const commit = view.rows.find(r => r.kind === 'commit')!
  expect(commit.kind === 'commit' && commit.subject).toBe('Add a')
  if (commit.kind !== 'commit') return
  expect((await page.commitFiles(commit.hash)).map(f => f.path)).toEqual(['a.txt'])
  expect(await page.diff({ of: 'commit', hash: commit.hash, path: 'a.txt' })).toContain('+one')
  expect(page.diff({ of: 'moment', moment: 999, path: 'a.txt' })).rejects.toThrow('no longer listed')
})
