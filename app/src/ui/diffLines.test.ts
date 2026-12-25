import { expect, test } from 'bun:test'
import { diffLines } from './diffLines'

test('a patch is read into numbered lines under the file it names', () => {
  const patch = 'diff --git a/a.txt b/a.txt\nindex 1..2 100644\n--- a/a.txt\n+++ b/a.txt\n@@ -4,2 +4,2 @@\n kept\n--- old\n+++ new\n\\ No newline at end of file\n'
  expect(diffLines(patch)).toEqual([
    { kind: 'file', text: 'a.txt' },
    { kind: 'hunk', text: '@@ -4,2 +4,2 @@' },
    { kind: 'kept', text: 'kept', number: 4, old: 4, now: 4 },
    { kind: 'removed', text: '-- old', number: 5, old: 5 },
    { kind: 'added', text: '++ new', number: 5, now: 5 },
    { kind: 'note', text: 'No newline at end of file' },
  ])
})
