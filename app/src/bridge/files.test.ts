// The Files page from TypeScript, on a folder of its own. Nothing is opened in another app.
import { mkdirSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { expect, test } from 'bun:test'
import { files, openAddress } from './index'

test('the tree is read with folders first, and a file is read with its facts', async () => {
  const root = mkdtempSync(join(tmpdir(), 'viv-files-'))
  mkdirSync(join(root, 'src'))
  writeFileSync(join(root, 'readme.md'), '# Hello\n')
  writeFileSync(join(root, 'src', 'a.ts'), 'export {}\n')
  const rows = await files.tree(root)
  expect(rows.map(r => r.name)).toEqual(['src', 'readme.md'])
  const open = await files.tree(root, [rows[0]!.path])
  expect(open.map(r => [r.name, r.depth])).toEqual([
    ['src', 0],
    ['a.ts', 1],
    ['readme.md', 0],
  ])
  const readme = await files.open(open[2]!.path)
  expect(readme.kind).toBe('markdown')
  expect(readme.facts).toContain('1 line')
  expect((await files.standing(open[2]!.path)).said).toBe('Not in git')
  expect(() => files.openIn('nowhere', 'reveal')).toThrow('on this machine')
})

test('only https addresses are handed to the browser', () => {
  // Refused before anything is started.
  expect(() => openAddress('file:///C:/Windows/win.ini')).toThrow('https')
  expect(() => openAddress('http://example.com')).toThrow('https')
})
