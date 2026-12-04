// The Reviews page drawn offscreen over a stand-in repository: GitHub, and the saved token, are never touched.
import { expect, test } from 'bun:test'
import { createTestRoot } from '@gpuix/react/testing'
import { connectTest } from '@gpuix/react/automation'
import { Surface, ThemeProvider } from '../../ui/theme'
import { Reviews } from './Reviews'
import type { ReviewsRepository } from './store'

function standIn() {
  const asked: unknown[][] = []
  const row = { number: 7, title: 'Fix the login timeout', state: 'open' as const, author: 'sam', updated: '2 hours ago', branch: 'fix-login' }
  const repo: ReviewsRepository = {
    pulls: async closed => ({ rows: closed ? [] : [row], capped: false }),
    pull: async () => ({
      pull: { ...row, url: 'https://example.com/7', opened: 'yesterday', commits: 1, head: 'fix-login', sha: 'abc', base: 'main', added: 1, removed: 1, body: 'It waited too long.' },
      reviews: { rows: [{ id: 1, who: 'kim', when: 'today', text: 'Looks close.' }], problem: null },
      files: { rows: [{ name: 'login.rs', status: 'modified', added: 1, removed: 1, diff: 'diff --git a/login.rs b/login.rs\n--- a/login.rs\n+++ b/login.rs\n@@ -1 +1 @@\n-wait(60)\n+wait(5)\n' }], problem: null },
      checks: { rows: [{ id: 2, name: 'unit-tests', status: 'completed', conclusion: 'success', took: '2m', url: '' }], problem: null },
    }),
    checkOut: async (branch, pr) => (asked.push(['checkOut', branch, pr]), 'Checked out fix-login.'),
    setPullOpen: async (id, open) => void asked.push(['setPullOpen', id, open]),
    comment: async (id, text) => void asked.push(['comment', id, text]),
    prepareMerge: async () => ({ headline: 'Fix the login timeout (#7)', body: 'Shorter wait.', removed: 1, leftAlone: null }),
    merge: async (id, headline, body, auto) => (asked.push(['merge', id, headline, body, auto]), 'Merged.'),
    reviewPane: async () => ({ automatic: false, reviewerChosen: true, running: false, guides: false, found: { standing: 'Reviewed by demo.', failed: null, findings: [{ severity: 'High', location: 'login.rs:1', text: 'The wait is too short.' }] } }),
    startReview: async id => void asked.push(['startReview', id]),
    stopReview: async () => {},
    sendFindings: async (id, chosen) => (asked.push(['sendFindings', id, chosen]), { thread: 't1', text: 'Please fix', said: 'Sent 1 finding to the thread.' }),
    explain: async () => 'It shortens the wait.',
  }
  return { repo, asked }
}

test('a pull request is read, commented on, reviewed and merged only after its message is shown', async () => {
  const { repo, asked } = standIn()
  const delivered: string[][] = []
  const { render, renderer, unmount } = createTestRoot({ width: 1200, height: 800 })
  render(
    <ThemeProvider>
      <Surface>
        <Reviews repository={repo} deliver={async (thread, text) => void delivered.push([thread, text])} />
      </Surface>
    </ThemeProvider>,
  )
  const window = await connectTest(renderer)
  const said = () => [...renderer.getAllText(), ...renderer.getPaintedText()].join('\n')
  const until = async (done: () => boolean | Promise<boolean>) => {
    const end = Date.now() + 20_000
    while (!(await done())) {
      if (Date.now() > end) throw new Error(`timed out: ${said()} ${JSON.stringify(asked)}`)
      await Bun.sleep(30)
      renderer.flush()
    }
  }
  const there = async (testId: string) => (await window.getByTestId(testId).count()) > 0
  const press = async (testId: string) => {
    await until(() => there(testId))
    await window.getByTestId(testId).click()
    renderer.flush()
  }

  await press('pull-7')
  await until(() => said().includes('It waited too long.') && said().includes('Looks close.'))

  await press('comment-box')
  renderer.simulateKeystrokes('o k')
  renderer.flush()
  await press('comment-send')
  await until(() => asked.some(call => call[0] === 'comment'))
  expect(asked.at(-1)).toEqual(['comment', 7, 'ok'])

  await press('tab-files')
  await press('diff-login.rs')
  await until(() => said().includes('wait(5)'))

  await press('tab-checks')
  await until(() => said().includes('unit-tests'))

  await press('tab-review')
  await until(() => said().includes('The wait is too short.'))
  await press('finding-0')
  await press('send-findings')
  await until(() => said().includes('Sent 1 finding'))
  expect(delivered).toEqual([['t1', 'Please fix']])

  await press('merge')
  await until(() => said().includes('1 agent credit line was taken out'))
  expect(asked.some(call => call[0] === 'merge')).toBe(false)
  if (process.env.SHOT) await window.screenshot({ path: process.env.SHOT })
  await press('merge-go')
  await until(() => said().includes('Merged.'))
  expect(asked.find(call => call[0] === 'merge')).toEqual(['merge', 7, 'Fix the login timeout (#7)', 'Shorter wait.', false])

  await press('checkout')
  await until(() => said().includes('Checked out fix-login.'))
  expect(await there('problem')).toBe(false)
  unmount()
}, 60_000)
