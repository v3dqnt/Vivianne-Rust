// Finding issues: a search, filters (label, assignee, author), a grouping and an order, and the board's three columns.
// All of it is worked out from what GitHub gave; nothing here is a second status of our own.
import type { IssueRow } from '../../bridge'

export interface Filters {
  search: string
  label: string | null
  /** `me`, `none` (unassigned) or a login. */
  assignee: string | null
  author: string | null
}

export const NO_FILTERS: Filters = { search: '', label: null, assignee: null, author: null }

export type GroupBy = 'none' | 'label' | 'assignee' | 'priority'
export type SortBy = 'updated' | 'created' | 'comments'

export const PRIORITIES = ['urgent', 'high', 'medium', 'low'] as const

/** `priority: high` is a label; its word is the priority. `none` when the issue has no such label. */
export function priorityOf(row: Pick<IssueRow, 'labels'>): string {
  for (const label of row.labels) {
    const match = /^priority\s*[:/-]\s*(.+)$/i.exec(label.name.trim())
    if (match) return match[1]!.trim().toLowerCase()
  }
  return 'none'
}

/** The label that stands for a priority: `priority: high`. */
export const priorityLabel = (word: string) => `priority: ${word}`

export function filterIssues(rows: readonly IssueRow[], f: Filters, viewer: string | null): IssueRow[] {
  const words = f.search.toLowerCase().split(/\s+/).filter(Boolean)
  return rows.filter(row => {
    const assignees = row.assignees ?? []
    if (f.label && !row.labels.some(label => label.name === f.label)) return false
    if (f.author && row.author !== f.author) return false
    if (f.assignee === 'none' && assignees.length > 0) return false
    if (f.assignee === 'me' && !(viewer && assignees.includes(viewer))) return false
    if (f.assignee && f.assignee !== 'none' && f.assignee !== 'me' && !assignees.includes(f.assignee)) return false
    const text = `${row.title} #${row.number} ${row.author} ${row.labels.map(label => label.name).join(' ')}`.toLowerCase()
    return words.every(word => text.includes(word))
  })
}

const stamp = (text: string | undefined) => (text ? Date.parse(text) || 0 : 0)

export function sortIssues(rows: readonly IssueRow[], by: SortBy): IssueRow[] {
  const key = (row: IssueRow) => (by === 'comments' ? row.comments : by === 'created' ? stamp(row.createdAt) : stamp(row.updatedAt))
  return [...rows].sort((a, b) => key(b) - key(a) || b.number - a.number)
}

export interface Bucket {
  key: string
  title: string
  rows: IssueRow[]
}

/** The rows in groups; an issue with several labels or assignees is in each of their groups, so none is hidden. */
export function groupIssues(rows: readonly IssueRow[], by: GroupBy): Bucket[] {
  if (by === 'none') return [{ key: 'all', title: '', rows: [...rows] }]
  const keys = (row: IssueRow): string[] => {
    if (by === 'priority') return [priorityOf(row)]
    const list = by === 'label' ? row.labels.map(label => label.name) : row.assignees ?? []
    return list.length > 0 ? list : ['']
  }
  const map = new Map<string, IssueRow[]>()
  for (const row of rows) for (const key of keys(row)) map.set(key, [...(map.get(key) ?? []), row])
  const order = (key: string) => (by === 'priority' ? (PRIORITIES as readonly string[]).indexOf(key) + 1 || 99 : 0)
  const title = (key: string) => (key ? (by === 'priority' ? `Priority: ${key}` : key) : by === 'label' ? 'No label' : by === 'assignee' ? 'Unassigned' : 'No priority')
  return [...map.entries()]
    .sort(([a], [b]) => (by === 'priority' ? order(a) - order(b) : a === '' ? 1 : b === '' ? -1 : a.localeCompare(b)))
    .map(([key, group]) => ({ key: key || '(none)', title: title(key === 'none' ? 'none' : key).replace('Priority: none', 'No priority'), rows: group }))
}

export interface Columns {
  todo: IssueRow[]
  doing: IssueRow[]
  done: IssueRow[]
  /** GitHub could not say what the open issues are linked to, so none can be told to be in progress. */
  unknown: boolean
}

/** To do, In progress (a linked branch or an open pull request) and Done (closed), worked out from GitHub. */
export function columns(rows: readonly IssueRow[]): Columns {
  const out: Columns = { todo: [], doing: [], done: [], unknown: false }
  for (const row of rows) {
    if (!row.open) out.done.push(row)
    else if (row.linked === undefined || row.linked === null) {
      out.todo.push(row)
      out.unknown = true
    } else if (row.linked.branches.length > 0 || row.linked.pulls.some(pull => pull.state === 'open' || pull.state === 'draft')) out.doing.push(row)
    else out.todo.push(row)
  }
  return out
}

export const unique = (words: readonly string[]) => [...new Set(words)].filter(Boolean).sort((a, b) => a.localeCompare(b))
