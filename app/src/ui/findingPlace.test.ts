import { expect, test } from 'bun:test'
import { fileFor, placeFindings, visibleLines } from './findingPlace'

const patch = 'diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -1,2 +1,3 @@\n keep\n-old\n+new\n+more\n'

test('the lines a diff shows are the new side of its hunks', () => {
  expect([...(visibleLines(patch).get('src/a.rs') ?? [])]).toEqual([1, 2, 3])
})

test('a finding goes under its line, else under its file, else in the general list, and none is lost', () => {
  const findings = [
    { path: 'src/a.rs', line: 3 },
    { path: 'src/a.rs', line: 99 },
    { path: 'src/b.rs', line: 1 },
    { path: 'a.rs', line: 2 },
    { path: null, line: null },
    { path: 'other.rs', line: 1 },
  ]
  const lines = visibleLines(patch)
  const placed = placeFindings(findings, ['src/a.rs', 'src/b.rs'], path => lines.get(path))
  expect([...placed.onLine.keys()]).toEqual(['src/a.rs:3', 'src/a.rs:2'])
  expect(placed.onFile.get('src/a.rs')?.map(p => p.index)).toEqual([1])
  expect(placed.onFile.get('src/b.rs')?.map(p => p.index)).toEqual([2])
  expect(placed.general.map(p => p.index)).toEqual([4, 5])
  const all = [...placed.onLine.values(), ...placed.onFile.values(), placed.general].flat()
  expect(all).toHaveLength(findings.length)
})

test('a short path names a file only when it is the only one that ends with it', () => {
  expect(fileFor('a.rs', ['x/a.rs', 'y/a.rs'])).toBeNull()
  expect(fileFor('a.rs', ['x/a.rs', 'y/b.rs'])).toBe('x/a.rs')
  expect(fileFor('x/a.rs', ['x/a.rs'])).toBe('x/a.rs')
})
