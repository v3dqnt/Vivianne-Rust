// The Git page: where the branch stands, opening a pull request, GitHub's workflow runs, releases, and other
// repositories that are watched.
import { useState } from 'react'
import type { repository } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Scroll } from '../../ui/page'
import { Actions } from './Actions'
import { Overview } from './Overview'
import { Releases } from './Releases'

export type GitRepository = Pick<
  ReturnType<typeof repository>,
  'overview' | 'sync' | 'openPull' | 'runs' | 'run' | 'jobLog' | 'changeRun' | 'releases' | 'watched' | 'watch' | 'unwatch'
>

const TABS = [['overview', 'Overview'], ['actions', 'Actions'], ['releases', 'Releases']] as const

export function Git({ repository: repo, suggest }: {
  repository: GitRepository
  /** A pull request's title and body, written from the branch's commits. */
  suggest: (base: string, branch: string) => Promise<{ title: string; body: string }>
}) {
  const [tab, setTab] = useState<(typeof TABS)[number][0]>('overview')
  return (
    <Scroll id={tab} width={860}>
      <div style={{ display: 'flex', flexDirection: 'row', gap: 4 }}>
        {TABS.map(([id, label]) => (
          <PressButton key={id} testId={`git-${id}`} kind="quiet" selected={tab === id} onPress={() => setTab(id)}>{label}</PressButton>
        ))}
      </div>
      {tab === 'overview' && <Overview repo={repo} suggest={suggest} />}
      {tab === 'actions' && <Actions repo={repo} />}
      {tab === 'releases' && <Releases repo={repo} />}
    </Scroll>
  )
}
