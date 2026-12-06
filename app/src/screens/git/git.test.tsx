// The Git page drawn offscreen over a stand-in repository: nothing is pushed and GitHub is never asked.
import { expect, test } from 'bun:test'
import { mount } from '../../ui/harness'
import { Git, type GitRepository } from './Git'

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
  const screen = await mount(<Git repository={repo} suggest={async () => ({ title: '', body: '' })} />)
  await screen.shows('fix-timer')
  await screen.press('sync')
  await screen.shows('Pushed.')
  expect(moves).toEqual(['push'])
  await screen.press('git-releases')
  expect(await screen.window.getByTestId('problem').count()).toBe(0)
  screen.unmount()
}, 120_000)
