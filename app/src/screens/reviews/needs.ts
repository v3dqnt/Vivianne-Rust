// The pull requests by what each needs, so the list answers "what needs me". One rule decides each row, in this order,
// so a row is in one group only:
//   1. a draft is a draft, whoever opened it;
//   2. yours with changes requested, failing checks or conflicts is yours to fix;
//   3. yours with passing (or no) checks, no conflicts and nothing still required of reviewers is ready to merge;
//   4. the rest of yours waits on others;
//   5. someone else's that asks you to review it needs your review;
//   6. everything else is another person's.
// A list GitHub could not give the standing of (no GraphQL) is one flat group, not guessed at.
import type { PullRow } from '../../bridge'

export type Need = 'review' | 'fix' | 'ready' | 'waiting' | 'drafts' | 'others' | 'all'

export const NEED_TITLES: Record<Need, string> = {
  review: 'Needs your review',
  fix: 'Yours to fix',
  ready: 'Ready to merge',
  waiting: 'Waiting on others',
  drafts: 'Drafts',
  others: "Others' pull requests",
  all: 'Open',
}

const ORDER: Need[] = ['review', 'fix', 'ready', 'waiting', 'drafts', 'others', 'all']

export function needOf(row: PullRow): Need {
  const extra = row.extra
  if (!extra) return 'all'
  if (row.state === 'draft') return 'drafts'
  if (extra.mine) {
    if (extra.decision === 'changes' || extra.checks === 'failing' || extra.mergeable === 'no') return 'fix'
    if ((extra.checks === 'passing' || extra.checks === 'none') && extra.mergeable !== 'unknown' && extra.decision !== 'required') return 'ready'
    return 'waiting'
  }
  return extra.requested ? 'review' : 'others'
}

export interface Group {
  need: Need
  title: string
  rows: PullRow[]
}

/** The rows in their groups, empty groups left out. */
export function groupPulls(rows: readonly PullRow[]): Group[] {
  return ORDER.map(need => ({ need, title: NEED_TITLES[need], rows: rows.filter(row => needOf(row) === need) })).filter(group => group.rows.length > 0)
}

/** What a row says of itself under its title, in words (never colour alone). */
export function standingWords(row: PullRow): string[] {
  const extra = row.extra
  if (!extra) return []
  const out: string[] = []
  if (extra.checks === 'failing') out.push('checks failing')
  else if (extra.checks === 'running') out.push('checks running')
  else if (extra.checks === 'passing') out.push('checks passing')
  if (extra.decision === 'approved') out.push('approved')
  else if (extra.decision === 'changes') out.push('changes requested')
  else if (extra.decision === 'required') out.push('review required')
  if (extra.mergeable === 'no') out.push('conflicts')
  return out
}

export const sizeWords = (row: PullRow) => (row.extra ? `+${row.extra.added} −${row.extra.removed} · ${row.extra.files === 1 ? '1 file' : `${row.extra.files} files`}` : '')
