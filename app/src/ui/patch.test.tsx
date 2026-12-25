import { expect, test } from 'bun:test'
import { mount } from './harness'
import { Patch } from './patch'

const patch = 'diff --git a/src/a.rs b/src/a.rs\n--- a/src/a.rs\n+++ b/src/a.rs\n@@ -4,2 +4,3 @@ fn main() {\n let n = 1\n-let w = 60\n+let w = 5\n+let z = 0\n'

test('a diff shows its file with the counts, each hunk by the lines it covers, and the copy button', async () => {
  const screen = await mount(<Patch patch={patch} testId="diff" />, 900, 300)
  await screen.until(() => screen.there('diff'))
  await screen.until(() => screen.said().includes('Lines 4–6') && screen.said().includes('+2') && screen.said().includes('−1'))
  expect(screen.said()).toContain('fn main() {')
  expect(await screen.there('diff-copy')).toBe(true)
  screen.unmount()
})

test('a file can be hidden under its header and shown again, and the patch can be read side by side', async () => {
  const screen = await mount(<Patch patch={patch} testId="diff" />, 900, 300)
  await screen.until(() => screen.said().includes('Lines 4–6'))
  await screen.press('diff-file')
  await screen.until(() => !screen.said().includes('Lines 4–6'))
  await screen.press('diff-file')
  await screen.until(() => screen.said().includes('Lines 4–6'))
  await screen.press('diff-split')
  await Bun.sleep(300)
  expect(screen.said()).toContain('Lines 4–6')
  screen.unmount()
}, 20_000)
