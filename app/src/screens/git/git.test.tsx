// The Git page drawn offscreen over a stand-in repository: nothing is pushed and GitHub is never asked.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Git, type GitRepository } from './Git'
import { gitPage, gitTab, GIT_TABS, listedAs } from '../shell/page'

test('the branch is shown and pushed when asked', async () => {
  const moves: string[] = []
  const repo = {
    overview: async () => ({
      local: { folder: '/work/sample', branch: 'fix-timer', localBranches: 2, ahead: 1, behind: 0, changed: 0, remote: 'origin', githubName: null, githubUrl: null, sync: 'push' as const },
      github: { repo: null, pr: null, openPrs: null, openIssues: null, failingRuns: null },
      attention: null, newPull: null, fixChecks: null,
    }),
    sync: async (wanted: string) => (moves.push(wanted), 'Pushed.'),
    watched: () => [],
    runs: async () => ({ rows: [], capped: false }),
    releases: async () => ({ rows: [], capped: false }),
  } as unknown as GitRepository
  const page = (tab: 'overview' | 'releases') => <Git tab={tab} repository={repo} suggest={async () => ({ title: '', body: '' })} />
  const screen = await mount(page('overview'))
  await screen.shows('fix-timer')
  await screen.press('sync')
  await screen.shows('Pushed.')
  expect(moves).toEqual(['push'])
  screen.unmount()
  const releases = await mount(page('releases'))
  expect(await releases.window.getByTestId('problem').count()).toBe(0)
  releases.unmount()
}, 120_000)

test('every tab is a page, and every page of the client is listed as Git', () => {
  for (const { id } of GIT_TABS) {
    expect(gitTab(gitPage(id))).toBe(id)
    expect(listedAs(gitPage(id))).toBe('git')
  }
  expect(gitTab({ name: 'git' })).toBe('history')
  expect(gitTab({ name: 'inbox' })).toBeUndefined()
})
