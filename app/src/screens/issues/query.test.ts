import { expect, test } from 'bun:test'
import type { IssueRow } from '../../bridge'
import { columns, filterIssues, groupIssues, NO_FILTERS, priorityOf, sortIssues } from './query'

const issue = (number: number, over: Partial<IssueRow> = {}): IssueRow => ({ number, title: `issue ${number}`, open: true, author: 'sam', comments: 0, updated: 'today', labels: [], assignees: [], ...over })
const label = (name: string) => ({ name, color: '' })

test('search and filters narrow the list, and mine is the issues assigned to the viewer', () => {
  const rows = [issue(1, { labels: [label('bug')], assignees: ['me'] }), issue(2, { labels: [label('docs')], author: 'kim' }), issue(3, { title: 'Timer drifts', assignees: ['kim'] })]
  expect(filterIssues(rows, { ...NO_FILTERS, label: 'bug' }, 'me').map(r => r.number)).toEqual([1])
  expect(filterIssues(rows, { ...NO_FILTERS, assignee: 'me' }, 'me').map(r => r.number)).toEqual([1])
  expect(filterIssues(rows, { ...NO_FILTERS, assignee: 'me' }, null)).toEqual([])
  expect(filterIssues(rows, { ...NO_FILTERS, assignee: 'none' }, 'me').map(r => r.number)).toEqual([2])
  expect(filterIssues(rows, { ...NO_FILTERS, author: 'kim' }, 'me').map(r => r.number)).toEqual([2])
  expect(filterIssues(rows, { ...NO_FILTERS, search: 'DRIFTS' }, 'me').map(r => r.number)).toEqual([3])
  expect(filterIssues(rows, { ...NO_FILTERS, search: '#2' }, 'me').map(r => r.number)).toEqual([2])
})

test('issues sort by what was asked, newest and busiest first', () => {
  const rows = [issue(1, { updatedAt: '2026-01-01T00:00:00Z', createdAt: '2026-03-01T00:00:00Z', comments: 1 }), issue(2, { updatedAt: '2026-02-01T00:00:00Z', createdAt: '2026-01-01T00:00:00Z', comments: 9 })]
  expect(sortIssues(rows, 'updated').map(r => r.number)).toEqual([2, 1])
  expect(sortIssues(rows, 'created').map(r => r.number)).toEqual([1, 2])
  expect(sortIssues(rows, 'comments').map(r => r.number)).toEqual([2, 1])
})

test('priority is a label, and groups keep every issue in the group of each of its labels', () => {
  expect(priorityOf(issue(1, { labels: [label('bug'), label('Priority: High')] }))).toBe('high')
  expect(priorityOf(issue(1))).toBe('none')
  const rows = [issue(1, { labels: [label('priority: low')] }), issue(2, { labels: [label('priority: urgent'), label('bug')] }), issue(3)]
  expect(groupIssues(rows, 'priority').map(g => [g.title, g.rows.map(r => r.number)])).toEqual([['Priority: urgent', [2]], ['Priority: low', [1]], ['No priority', [3]]])
  const byLabel = groupIssues([issue(1, { labels: [label('a'), label('b')] }), issue(2)], 'label')
  expect(byLabel.map(g => [g.title, g.rows.length])).toEqual([['a', 1], ['b', 1], ['No label', 1]])
  expect(groupIssues([issue(1, { assignees: ['me'] }), issue(2)], 'assignee').map(g => g.title)).toEqual(['me', 'Unassigned'])
  expect(groupIssues(rows, 'none')).toHaveLength(1)
})

test('the board is worked out from GitHub: a linked branch or an open pull request is in progress, closed is done', () => {
  const rows = [
    issue(1),
    issue(2, { linked: { pulls: [], branches: ['issue-2-x'] } }),
    issue(3, { linked: { pulls: [{ number: 9, title: 'p', state: 'draft' }], branches: [] } }),
    issue(4, { linked: { pulls: [{ number: 8, title: 'p', state: 'merged' }], branches: [] } }),
    issue(5, { open: false }),
  ]
  const known = columns(rows.map(row => (row.number === 1 ? { ...row, linked: { pulls: [], branches: [] } } : row)))
  expect(known.todo.map(r => r.number)).toEqual([1, 4])
  expect(known.doing.map(r => r.number)).toEqual([2, 3])
  expect(known.done.map(r => r.number)).toEqual([5])
  expect(known.unknown).toBe(false)
  // When GitHub could not say what is linked, nothing is claimed to be in progress.
  const unknown = columns([issue(1), issue(2, { open: false })])
  expect(unknown).toMatchObject({ unknown: true })
  expect(unknown.doing).toEqual([])
})
