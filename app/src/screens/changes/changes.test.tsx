// The Changes page drawn offscreen, over a repository of its own. No model is asked.
import { expect, test } from 'bun:test'
import { existsSync, mkdtempSync, writeFileSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { createTestRoot } from '@gpuix/react/testing'
import { connectTest } from '@gpuix/react/automation'
import { App } from '../shell/App'
import { createSession } from '../shell/session'

function repositoryWithAChange() {
  const root = mkdtempSync(join(tmpdir(), 'viv-changes-'))
  const git = (...args: string[]) => expect(Bun.spawnSync(['git', ...args], { cwd: root }).exitCode).toBe(0)
  git('init', '-q', '-b', 'main')
  git('config', 'user.name', 'Test')
  git('config', 'user.email', 'test@example.com')
  writeFileSync(join(root, 'a.txt'), 'first line\n')
  git('add', '-A')
  git('commit', '-q', '-m', 'Start')
  writeFileSync(join(root, 'a.txt'), 'second line\n')
  writeFileSync(join(root, 'new.txt'), 'fresh\n')
  return root
}

test('changes are read, discarded only after a yes, staged and committed', async () => {
  const root = repositoryWithAChange()
  const session = createSession(root)
  const { render, renderer, unmount } = createTestRoot({ width: 1200, height: 800 })
  render(<App session={session} />)
  const window = await connectTest(renderer)
  const said = () => [...renderer.getAllText(), ...renderer.getPaintedText()].join('\n')
  const until = async (done: () => boolean | Promise<boolean>) => {
    const end = Date.now() + 30_000
    while (!(await done())) {
      if (Date.now() > end) throw new Error(`timed out: ${said()}`)
      await Bun.sleep(40)
      renderer.flush()
    }
  }
  const there = async (testId: string) => (await window.getByTestId(testId).count()) > 0
  const gone = async (testId: string) => !(await there(testId))
  const press = async (testId: string) => {
    await until(() => there(testId))
    await window.getByTestId(testId).click()
    renderer.flush()
  }

  await until(() => said().includes('No threads in this project yet.'))
  await press('page-git')
  await press('git-changes')
  await until(() => there('work-a.txt'))
  expect(await there('work-new.txt')).toBe(true)

  await press('work-a.txt')
  await until(() => said().includes('second'))
  if (process.env.SHOT) await window.screenshot({ path: process.env.SHOT })

  // Discard asks, and Cancel leaves the file alone.
  await press('discard-new.txt')
  await until(() => said().includes('Discard the changes to new.txt?'))
  await press('confirm-no')
  expect(existsSync(join(root, 'new.txt'))).toBe(true)
  await press('discard-new.txt')
  await press('confirm-yes')
  await until(() => gone('work-new.txt'))
  expect(existsSync(join(root, 'new.txt'))).toBe(false)

  await press('stage-a.txt')
  await until(() => there('unstage-a.txt'))
  await press('commit-open')
  await press('commit-title')
  renderer.simulateKeystrokes('f i x')
  renderer.flush()
  await press('commit-save')
  await until(() => gone('work-a.txt'))
  const log = Bun.spawnSync(['git', 'log', '-1', '--format=%s'], { cwd: root }).stdout.toString().trim()
  expect(log).toBe('fix')

  // The commit is on the Feed as a card, and opens to its files.
  await until(() => said().includes('fix'))
  const hash = Bun.spawnSync(['git', 'log', '-1', '--format=%H'], { cwd: root }).stdout.toString().trim()
  await press(`commit-${hash}`)
  await press(`file-${hash}-a.txt`)
  await until(() => said().includes('second'))
  expect(await window.getByTestId('problem').count()).toBe(0)
  unmount()
}, 90_000)

test('coming back to the page shows what it read before at once', async () => {
  const { mount } = await import('../../ui/harness')
  const { Changes } = await import('./Changes')
  const root = repositoryWithAChange()
  const first = await mount(<Changes root={root} onOpenPull={() => {}} />)
  await first.shows('new.txt')
  first.unmount()
  // Git is not run before the first frame, so only what was kept can show here.
  const again = await mount(<Changes root={root} onOpenPull={() => {}} />)
  expect(again.said()).toContain('new.txt')
  again.unmount()
}, 120_000)
