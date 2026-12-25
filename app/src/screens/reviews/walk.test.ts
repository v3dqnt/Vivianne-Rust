import { expect, test } from 'bun:test'
import { areaOf, areas, linkedIssues } from './walk'

test('files are grouped by the part of the project they are in, the biggest change first', () => {
  const files = [
    { name: 'crates/host/src/a.rs', added: 10, removed: 2 },
    { name: 'crates/host/src/b.rs', added: 1, removed: 0 },
    { name: 'app/src/x.tsx', added: 40, removed: 5 },
    { name: 'README.md', added: 1, removed: 1 },
    { name: 'docs/plan.md', added: 3, removed: 0 },
  ]
  expect(areas(files).map(a => [a.name, a.files.length, a.added])).toEqual([['app/src', 1, 40], ['crates/host', 2, 11], ['docs', 1, 3], ['top level', 1, 1]])
  expect(areaOf('a/b/c/d.rs')).toBe('a/b')
})

test('the description names the issues it closes, once each, and only in this repository', () => {
  expect(linkedIssues('Closes #12 and fixes: #3.\nAlso resolved #12')).toEqual([12, 3])
  expect(linkedIssues('Related to #9, see other/repo#4')).toEqual([])
  expect(linkedIssues('closes #0, fix #abc')).toEqual([])
  expect(linkedIssues(Array.from({ length: 9 }, (_, n) => `closes #${n + 1}`).join('\n'))).toHaveLength(5)
})
