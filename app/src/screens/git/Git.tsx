// The Git tab's pages about the repository as a whole: where the branch stands, opening a pull request, GitHub's workflow runs, releases, and other
// repositories that are watched.
import type { repository } from '../../bridge'
import { Scroll } from '../../ui/page'
import { Actions } from './Actions'
import { Overview } from './Overview'
import { Releases } from './Releases'

export type GitRepository = Pick<
  ReturnType<typeof repository>,
  'overview' | 'sync' | 'openPull' | 'runs' | 'run' | 'jobLog' | 'changeRun' | 'releases' | 'watched' | 'watch' | 'unwatch'
>

export function Git({ tab, repository: repo, suggest }: {
  tab: 'overview' | 'actions' | 'releases'
  repository: GitRepository
  /** A pull request's title and body, written from the branch's commits. */
  suggest: (base: string, branch: string) => Promise<{ title: string; body: string }>
}) {
  return (
    <Scroll id={tab} span={8}>
      {tab === 'overview' && <Overview repo={repo} suggest={suggest} />}
      {tab === 'actions' && <Actions repo={repo} />}
      {tab === 'releases' && <Releases repo={repo} />}
    </Scroll>
  )
}
