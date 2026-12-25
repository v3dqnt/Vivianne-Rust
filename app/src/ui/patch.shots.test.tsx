// A picture of the diff viewer for design review. Skipped unless VIV_SHOTS names a folder to write it to.
import { test } from 'bun:test'
import { join } from 'node:path'
import { mount } from './harness'
import { Patch } from './patch'
import { useLook } from './theme'

const out = process.env.VIV_SHOTS
const patch = [
  'diff --git a/app/src/ui/panes.tsx b/app/src/ui/panes.tsx',
  'index 1..2 100644',
  '--- a/app/src/ui/panes.tsx',
  '+++ b/app/src/ui/panes.tsx',
  '@@ -8,7 +8,8 @@ export function Panes({ children }: { children: ReactNode }) {',
  '   const { colors } = useLook()',
  '-  // One surface for the list and what is picked from it, with a line between: not two cards.',
  '-  return <div style={{ paddingLeft: 14, paddingRight: 14, borderRadius: radius.surface + 4, backgroundColor: colors.surface1 }}>{children}</div>',
  '+  // One panel for the list and what is picked from it, set into the window as the sidebar is.',
  '+  const inset = 10',
  '+  return <div style={{ paddingLeft: 10, paddingRight: 10, borderRadius: radius.control, backgroundColor: colors.surface1 }}>{children}</div>',
  ' }',
  '@@ -40,3 +41,3 @@ function Pane() {',
  '   const grid = useGrid()',
  '-  const width = list ? (grid.columns === 12 ? 380 : 300) : undefined',
  '+  const width = list ? (grid.columns === 12 ? 400 : 300) : undefined // 400 wide',
  '   return null',
  'diff --git a/.viv/memory/entries.jsonl b/.viv/memory/entries.jsonl',
  '--- a/.viv/memory/entries.jsonl',
  '+++ b/.viv/memory/entries.jsonl',
  '@@ -1 +1,2 @@',
  '-{"id":"2ac6c9e8","key":"auto_asked_wassup","text":"Asked: wassup. Result: Not much, ready to dig into something. What are you working on?","kind":"auto","createdAt":1796543884778}',
  '+{"id":"f847265f","key":"auto_asked_hi","text":"Asked: hi","kind":"auto","sessionId":"9ea19ee9-5be6-4ca9-95a6-6127b1c9d14a","createdAt":1796632333668,"confidence":1.0}',
  '+{"id":"7fc9fdb4","key":"auto_asked_wassup_result","text":"Asked: wassup. Result: Hey! I am ready to help with whatever you need in Vivianne","kind":"auto"}',
].join('\n')

function Frame() {
  const { colors } = useLook()
  return <div style={{ display: 'flex', flexDirection: 'column', width: '100%', height: '100%', backgroundColor: colors.surface1 }}><Patch patch={patch} scroll testId="diff" /></div>
}

test.skipIf(!out)('the diff viewer', async () => {
  const screen = await mount(<Frame />, 640, 640)
  await Bun.sleep(600)
  screen.renderer.flush()
  await screen.window.screenshot({ path: join(out!, 'patch.png') })
  await screen.window.getByTestId('diff-split').click()
  await Bun.sleep(600)
  screen.renderer.flush()
  await screen.window.screenshot({ path: join(out!, 'patch-split.png') })
  screen.unmount()
}, 60_000)
