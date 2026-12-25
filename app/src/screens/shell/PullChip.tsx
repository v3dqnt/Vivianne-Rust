// The pull request for the branch this project is on, and where its checks stand: an icon on the open thread and a line
// in its card. It says nothing when there is none: no repository, no sign-in to GitHub, no network and no pull request
// all look the same.
import { repository, type RepositoryOverview } from '../../bridge'
import { Icon } from '../../ui/icon'
import { useResource } from '../../ui/resource'
import { useLook } from '../../ui/theme'

/** How often GitHub is asked again. */
const EVERY = 60_000

export type Pull = NonNullable<RepositoryOverview['github']['pr']>

/** The words for a pull request: its number and its one state, the checks only while it is open. */
export function pullWords(pr: Pull): string {
  if (pr.state === 'merged') return `#${pr.number} merged`
  if (pr.state === 'closed') return `#${pr.number} closed`
  if (pr.draft) return `#${pr.number} draft`
  if (pr.checks === 'running') return `#${pr.number} · checks running`
  if (pr.checks === 'passing') return `#${pr.number} · checks passing`
  if (pr.checks === 'failing') return `#${pr.number} · ${pr.failing.length > 0 ? `${pr.failing.length} failing` : 'checks failing'}`
  return `#${pr.number} open`
}

/** The project's pull request, asked again every minute; `null` while there is none. */
export function usePull(folder: string, read: (folder: string) => Promise<RepositoryOverview | null> = at => repository(at).overview(true)): Pull | null {
  return useResource(() => read(folder), folder, EVERY, 'sidebar pull').data?.github.pr ?? null
}

/** Green while the checks pass, red when they fail, amber while they run, quiet otherwise or once it is over. */
export function usePullTone(pr: Pull): string {
  const { colors } = useLook()
  if (pr.state !== 'open' || pr.draft) return colors.inkSubtle
  return pr.checks === 'failing' ? colors.danger : pr.checks === 'passing' ? colors.success : pr.checks === 'running' ? colors.warning : colors.inkSubtle
}

/** The mark on a thread's row. */
export function PullMark({ pr }: { pr: Pull }) {
  const tone = usePullTone(pr)
  return (
    <div testId="thread-pull" role="img" aria-label={`Pull request ${pullWords(pr)}`} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 28, height: 28, flexShrink: 0 }}>
      <Icon name="reviews" color={tone} size={16} />
    </div>
  )
}
