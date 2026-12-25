import { expect, test } from 'bun:test'
import type { Found, PullDetail } from '../../bridge'
import { findingId } from '../../ui/findings'
import { canMerge, openFindings } from './merge'

const detail = (over: { state?: string; mergeState?: string; conclusions?: string[]; verdict?: PullDetail['verdict'] } = {}): PullDetail =>
  ({
    pull: { number: 7, state: over.state ?? 'open', mergeState: over.mergeState ?? 'clean', title: 't', sha: 'abc' },
    verdict: over.verdict ?? { approved: [], changes: [] },
    reviews: { rows: [], problem: null },
    files: { rows: [], problem: null },
    checks: { rows: (over.conclusions ?? ['success']).map((conclusion, id) => ({ id, name: `c${id}`, status: conclusion === 'running' ? 'in_progress' : 'completed', conclusion, took: '', url: '' })), problem: null },
  }) as unknown as PullDetail

const found = (stale = false): Found => ({ standing: 's', stale, findings: [{ severity: 'High', location: 'a.rs:1', text: 'x' }], failed: null })
const base = { found: null, dismissed: [], reviewerChosen: true, reviewing: false }

test('a pull request with passing checks, no conflicts and no objection is ready, and the next step is to merge', () => {
  const said = canMerge({ ...base, detail: detail({ verdict: { approved: ['kim'], changes: [] } }) })
  expect(said.ready).toBe(true)
  expect(said.next.id).toBe('review')
  const reviewed = canMerge({ ...base, detail: detail(), found: { standing: 's', findings: [], failed: null } })
  expect(reviewed).toMatchObject({ ready: true, headline: 'Ready to merge', checks: 'All checks passed', findings: 'No open findings' })
  expect(reviewed.next.id).toBe('merge')
})

test('what is in the way is named, and the next step follows the worst of it in order', () => {
  expect(canMerge({ ...base, detail: detail({ mergeState: 'dirty', conclusions: ['failure'] }) }).next.id).toBe('conflicts')
  const failing = canMerge({ ...base, detail: detail({ conclusions: ['success', 'failure'] }) })
  expect(failing).toMatchObject({ ready: false, checks: '1 of 2 checks failed' })
  expect(failing.next.id).toBe('checks')
  const changes = canMerge({ ...base, detail: detail({ verdict: { approved: [], changes: ['kim'] } }) })
  expect(changes.reviews).toBe('Changes requested by kim')
  expect(changes.next.id).toBe('changes')
  const open = canMerge({ ...base, detail: detail(), found: found() })
  expect(open).toMatchObject({ findings: '1 open finding', ready: false })
  expect(open.next.id).toBe('findings')
  expect(canMerge({ ...base, detail: detail({ conclusions: ['running'] }) }).ready).toBe(false)
})

test('a dismissed finding, or a review of an older commit, is not open', () => {
  const review = found()
  expect(openFindings(review, [findingId(review.findings[0]!)])).toEqual([])
  expect(openFindings(found(true), [])).toEqual([])
  expect(canMerge({ ...base, detail: detail(), found: found(true) }).findings).toBe('Review is of an older commit')
})

test('a draft, a merged and a closed pull request offer no merge', () => {
  expect(canMerge({ ...base, detail: detail({ state: 'draft' }) }).headline).toBe('A draft: it cannot merge yet')
  expect(canMerge({ ...base, detail: detail({ state: 'merged' }) }).next.id).toBe('none')
  expect(canMerge({ ...base, detail: detail({ state: 'closed' }) }).next.id).toBe('none')
})
