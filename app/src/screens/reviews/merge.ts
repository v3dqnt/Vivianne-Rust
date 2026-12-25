// "Can this merge?" in one line: checks, reviews, conflicts and open findings, and the next step to take. A pure
// reading of what was read; it decides nothing for the person and sends nothing.
import type { Found, PullDetail } from '../../bridge'
import { findingId } from '../../ui/findings'

export type Next =
  | { id: 'conflicts'; label: string }
  | { id: 'checks'; label: string }
  | { id: 'changes'; label: string }
  | { id: 'findings'; label: string }
  | { id: 'review'; label: string }
  | { id: 'merge'; label: string }
  | { id: 'none'; label: string }

export interface CanMerge {
  /** The words of the whole: ready, or what is in the way. */
  headline: string
  ready: boolean
  checks: string
  reviews: string
  conflicts: string
  findings: string
  next: Next
}

const FAILED = ['failure', 'timed_out', 'cancelled']

export const failedChecks = (detail: PullDetail) => detail.checks.rows.filter(check => FAILED.includes(check.conclusion))

/** The findings of the review that still count: not dismissed, and made against the newest commit. */
export function openFindings(found: Found | null | undefined, dismissed: readonly string[]) {
  if (!found || found.failed || found.stale) return []
  return found.findings.filter(finding => !dismissed.includes(findingId(finding)))
}

export function canMerge(input: { detail: PullDetail; found: Found | null | undefined; dismissed: readonly string[]; reviewerChosen: boolean; reviewing: boolean }): CanMerge {
  const { detail, found, dismissed, reviewerChosen, reviewing } = input
  const { pull, checks, verdict } = detail
  const failed = failedChecks(detail)
  const running = checks.rows.filter(check => check.status !== 'completed').length
  const conflicting = pull.mergeState === 'dirty'
  const open = openFindings(found, dismissed)
  const changes = verdict?.changes ?? []
  const approved = verdict?.approved ?? []
  const checksWords = checks.problem ? 'Checks could not be read' : checks.rows.length === 0 ? 'No checks ran' : failed.length > 0 ? `${failed.length} of ${checks.rows.length} checks failed` : running > 0 ? `${running} checks still running` : 'All checks passed'
  const reviewsWords = changes.length > 0 ? `Changes requested by ${changes.join(', ')}` : approved.length > 0 ? `Approved by ${approved.join(', ')}` : 'No review decision yet'
  const conflictWords = conflicting ? 'Conflicts with the base branch' : pull.mergeState === 'behind' ? 'Behind the base branch' : pull.mergeState === 'clean' ? 'No conflicts' : 'Conflicts not known yet'
  const findingWords = !found ? 'Not reviewed by a model' : found.failed ? 'The model review failed' : found.stale ? 'Review is of an older commit' : open.length === 0 ? 'No open findings' : `${open.length} open ${open.length === 1 ? 'finding' : 'findings'}`
  const blocked = conflicting || failed.length > 0 || changes.length > 0 || open.length > 0 || checks.rows.length > 0 && running > 0
  const ready = (pull.state === 'open') && !blocked && pull.mergeState !== 'blocked'
  const next: Next =
    pull.state !== 'open' && pull.state !== 'draft' ? { id: 'none', label: '' }
    : conflicting ? { id: 'conflicts', label: 'Check out the branch to fix conflicts' }
    : failed.length > 0 ? { id: 'checks', label: failed.length === 1 ? 'Fix the failed check with Vivianne' : 'Fix the first failed check with Vivianne' }
    : changes.length > 0 ? { id: 'changes', label: 'Send the requested changes to Vivianne' }
    : open.length > 0 ? { id: 'findings', label: `Fix ${open.length} ${open.length === 1 ? 'finding' : 'findings'} with Vivianne` }
    : !found && reviewerChosen && !reviewing && pull.state === 'open' ? { id: 'review', label: 'Review with LLM' }
    : pull.state === 'open' ? { id: 'merge', label: 'Squash and merge…' }
    : { id: 'none', label: '' }
  return {
    headline: pull.state === 'draft' ? 'A draft: it cannot merge yet' : pull.state === 'merged' ? 'Merged' : pull.state === 'closed' ? 'Closed' : ready ? 'Ready to merge' : 'Not ready to merge',
    ready,
    checks: checksWords,
    reviews: reviewsWords,
    conflicts: conflictWords,
    findings: findingWords,
    next,
  }
}
