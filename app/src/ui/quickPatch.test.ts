import { expect, test } from 'bun:test'
import { diffLines } from './diffLines'
import { COLOURED, quickPatch } from './quickPatch'

const patchOf = (body: string[], head = '@@ -1,2 +1,2 @@ fn a()') => `diff --git a/src/a b.ts b/src/a b.ts\nnew file mode 100644\nindex 1..2\n--- a/src/a b.ts\n+++ b/src/a b.ts\n${head}\n${body.join('\n')}\n`
const quick = (patch: string) => quickPatch(diffLines(patch), 'src/a b.ts')

test('a diff is written out again with its lines and none of what is said elsewhere', () => {
  const made = quick(patchOf([' kept\r', '-was', '+--- now', '\\ No newline at end of file']))
  expect(made.patch).toBe('diff --git a/a_b.ts b/a_b.ts\n--- a/a_b.ts\n+++ b/a_b.ts\n@@ -1,2 +1,2 @@ fn a()\n kept\n-was\n+--- now\n\\ No newline at end of file\n')
  expect([made.added, made.removed, made.columns, made.coloured]).toEqual([1, 1, 7, true])
})

test('a very long line is cut, never inside a character', () => {
  const made = quick(patchOf([`+${'x'.repeat(1999)}😀${'y'.repeat(400_000)}`]))
  expect(made.patch).toContain(`${'x'.repeat(1999)} … 400,002 more characters`)
  expect(made.columns).toBeLessThan(2100)
})

test('a long diff is not coloured', () => {
  expect(quick(patchOf(Array.from({ length: COLOURED + 1 }, () => '+a')))).toMatchObject({ coloured: false })
})

test('marks that turn the direction of writing are shown in the code', () => {
  expect(quick(patchOf(['+if (admin\u202e) {'])).patch).toContain('+if (admin\ufffd) {')
})
