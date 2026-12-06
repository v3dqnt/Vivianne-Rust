// A folder's repository from TypeScript, on one with no remote: GitHub is never asked.
import { mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { repository } from './index'

const git = (root: string, ...args: string[]) => {
  const run = Bun.spawnSync(['git', '-c', 'user.name=Test', '-c', 'user.email=test@example.com', ...args], { cwd: root })
  expect(run.exitCode).toBe(0)
}

test('a repository with no remote shows its branch and offers nothing of GitHub', async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-repo-'))
  const page = repository(root)
  expect(await page.overview()).toBeNull()
  git(root, 'init', '-q', '-b', 'main')
  writeFileSync(join(root, 'a.txt'), 'one\n')
  const seen = (await page.overview(true))!
  expect([seen.local.branch, seen.local.changed, seen.local.sync, seen.local.githubName]).toEqual(['main', 1, null, null])
  expect([seen.github.repo, seen.newPull, seen.fixChecks]).toEqual([null, null, null])
  expect(page.merge(1, 'h', 'b', false)).rejects.toThrow('Read the merge message first')
})

test('other repositories are watched by name', () => {
  const page = repository(mkdtempSync(join(tmpdir(), 'viv-watch-')))
  expect(page.watch('https://github.com/o/r.git')).toBe('o/r')
  expect(() => page.watch('nonsense')).toThrow('owner/repo')
  expect(page.watched()).toEqual(['o/r'])
  page.unwatch('o/r')
  expect(page.watched()).toEqual([])
})
