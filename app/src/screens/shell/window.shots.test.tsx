// Pictures of the whole window for design review: every page beside the open sidebar, and one beside the rail. Skipped
// unless VIV_SHOTS names a folder to write them to.
import { test } from 'bun:test'
import { mkdtempSync } from 'node:fs'
import { tmpdir } from 'node:os'
import { join } from 'node:path'
import { mount } from '../../ui/harness'
import { App } from './App'
import { createSession } from './session'
import { reviewsFor } from '../reviews/Reviews'
import type { ReviewsRepository } from '../reviews/store'

const rows = [
  { number: 23, title: 'feat: voice (dictation and live), computer-use command bar, and in-progress app work', state: 'open' as const, author: 'sam', updated: '4h ago', branch: 'feat/voice-computer-bar' },
  { number: 22, title: 'Split every Rust file under the 600-line gate; build in CI', state: 'open' as const, author: 'kim', updated: '2d ago', branch: 'chore/split-oversize' },
]
/** A stand-in for GitHub: only what is read to draw the page. */
const github = {
  pulls: async () => ({ rows, capped: false }),
  pull: async () => ({
    pull: { ...rows[0]!, url: '', opened: '5h ago', commits: 7, head: rows[0]!.branch, sha: 'abc', base: 'main', added: 34802, removed: 688, body: '## Why\n\nAdds voice to the composer and a system-wide command bar.\n\n## What\n\n- **Voice:** dictation into the draft.\n- **Computer use:** a command bar.' },
    reviews: { rows: [], problem: null },
    files: { rows: [], problem: null },
    checks: { rows: [{ id: 1, name: 'build', status: 'completed', conclusion: 'success', took: '2m', url: '' }, { id: 2, name: 'lint', status: 'completed', conclusion: 'failure', took: '1m', url: '' }], problem: null },
  }),
  reviewPane: async () => ({ automatic: false, reviewerChosen: true, running: false, guides: false, found: null }),
} as unknown as ReviewsRepository

const out = process.env.VIV_SHOTS

test.skipIf(!out)('the window on each page', async () => {
  const session = createSession(mkdtempSync(join(tmpdir(), 'viv-window-')))
  reviewsFor((await session.app.sidebar()).workspace, github, async () => {})
  const screen = await mount(<App session={session} />, 1280, 800)
  const shot = async (name: string) => {
    await Bun.sleep(500)
    screen.renderer.flush()
    await screen.window.screenshot({ path: join(out!, `window-${name}.png`) })
  }
  await screen.until(() => screen.there('workspace'))
  for (const page of ['home', 'inbox', 'git', 'apps', 'pair', 'usage']) {
    await screen.press(`page-${page}`)
    await shot(page)
  }
  await screen.press('page-git')
  for (const tab of ['issues', 'changes', 'overview', 'reviews']) {
    await screen.press(`git-${tab}`)
    await shot(tab)
  }
  await screen.press('pull-23')
  await shot('pull')
  await screen.press('toggle-sidebar')
  await shot('rail')
  await screen.press('toggle-sidebar')
  await screen.press('new-thread')
  await screen.until(() => screen.there('composer'))
  await screen.press('toggle-terminal')
  await shot('thread')
  screen.unmount()
}, 120_000)
