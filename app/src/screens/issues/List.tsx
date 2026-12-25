// The issue list: find (search, and filters as one row of quiet menus), group and order (one more menu), pick several,
// and a row to each issue. The head is two quiet things on one line: the tabs for open and closed on the left (the state
// of what is listed), the two icons for list and board on the right (how it is drawn). They are different kinds of
// control so they are not read as one.
import { useMemo, type ReactNode } from 'react'
import { IconButton, PressButton, Row } from '../../ui/button'
import { Checkbox, Choice } from '../../ui/controls'
import { Field } from '../../ui/field'
import { Menu, type MenuEntry } from '../../ui/menu'
import { MenuButton } from '../../ui/menuButton'
import { Text } from '../../ui/text'
import { Mark, TINT } from '../settings/List'
import { filterIssues, groupIssues, priorityOf, sortIssues, unique, type GroupBy, type SortBy } from './query'
import type { IssuesState, IssuesStore } from './store'

const ANY = '__any'

/** The issues as the page shows them: found, ordered. */
export function useShown(state: IssuesState) {
  const rows = state.list && 'value' in state.list ? state.list.value.rows : null
  const viewer = state.list && 'value' in state.list ? state.list.value.viewer ?? null : null
  return useMemo(() => (rows ? sortIssues(filterIssues(rows, state.filters, viewer), state.sort) : null), [rows, state.filters, state.sort, viewer])
}

/** Open and closed issues together, found and ordered the same way, for the board. */
export function useBoard(state: IssuesState) {
  const mine = state.list && 'value' in state.list ? state.list.value : null
  const other = state.other && 'value' in state.other ? state.other.value : null
  const viewer = mine?.viewer ?? other?.viewer ?? null
  return useMemo(() => {
    const rows = [...(mine?.rows ?? []), ...(other?.rows ?? [])]
    return sortIssues(filterIssues(rows, state.filters, viewer), state.sort)
  }, [mine, other, state.filters, state.sort, viewer])
}

/** One filter: a quiet button that says what is chosen, and the choices under it. */
function Pick({ testId, tip, options, value, onPick }: { testId: string; tip: string; options: readonly { id: string; label: string }[]; value: string; onPick: (id: string) => void }) {
  const shown = options.find(option => option.id === value)?.label ?? value
  return (
    <Menu
      entries={options.map(option => ({ id: `${testId}-${option.id}`, label: option.label, checked: option.id === value, onPress: () => onPick(option.id) }))}
      trigger={(press, open) => <MenuButton testId={testId} label={shown} tip={tip} open={open} press={press} />}
    />
  )
}

const GROUPS: { id: GroupBy; label: string }[] = [{ id: 'none', label: 'No grouping' }, { id: 'label', label: 'By label' }, { id: 'assignee', label: 'By assignee' }, { id: 'priority', label: 'By priority' }]
const ORDERS: { id: SortBy; label: string }[] = [{ id: 'updated', label: 'Recently updated' }, { id: 'created', label: 'Newest' }, { id: 'comments', label: 'Most comments' }]

export function Filters({ state, store, focusSearch }: { state: IssuesState; store: IssuesStore; focusSearch?: { current: (() => void) | null } }) {
  const rows = state.list && 'value' in state.list ? state.list.value.rows : []
  const viewer = state.list && 'value' in state.list ? state.list.value.viewer : null
  const labels = unique(rows.flatMap(row => row.labels.map(label => label.name)))
  const people = unique(rows.flatMap(row => row.assignees ?? []))
  const authors = unique(rows.map(row => row.author))
  const f = state.filters
  const narrowed = !!(f.search || f.label || f.assignee || f.author)
  const display: MenuEntry[] = [
    { heading: 'Group by' },
    ...GROUPS.map(option => ({ id: `group-by-${option.id}`, label: option.label, checked: option.id === state.group, onPress: () => store.setGroup(option.id) })),
    'separator',
    { heading: 'Order' },
    ...ORDERS.map(option => ({ id: `sort-by-${option.id}`, label: option.label, checked: option.id === state.sort, onPress: () => store.setSort(option.id) })),
  ]
  return (
    <div testId="issue-filters" style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6 }}>
      <Field testId="issue-search" label="Search issues" placeholder="Search issues  ( / )" value={f.search} onChange={search => store.filter({ search })} focus={focusSearch} />
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 2 }}>
        <Pick testId="filter-label" tip="Filter by label" value={f.label ?? ANY} onPick={id => store.filter({ label: id === ANY ? null : id })} options={[{ id: ANY, label: 'Any label' }, ...labels.map(name => ({ id: name, label: name }))]} />
        <Pick testId="filter-assignee" tip="Filter by assignee" value={f.assignee ?? ANY} onPick={id => store.filter({ assignee: id === ANY ? null : id })} options={[{ id: ANY, label: 'Anyone' }, ...(viewer ? [{ id: 'me', label: 'Mine' }] : []), { id: 'none', label: 'Unassigned' }, ...people.filter(name => name !== viewer).map(name => ({ id: name, label: name }))]} />
        <Pick testId="filter-author" tip="Filter by author" value={f.author ?? ANY} onPick={id => store.filter({ author: id === ANY ? null : id })} options={[{ id: ANY, label: 'Any author' }, ...authors.map(name => ({ id: name, label: name }))]} />
        <Menu entries={display} trigger={(press, open) => <MenuButton testId="display" label="Display" tip="Group and order the list" open={open} press={press} />} />
        {narrowed && <PressButton testId="clear-filters" kind="quiet" onPress={store.clearFilters}>Clear</PressButton>}
      </div>
      {!viewer && state.list && 'value' in state.list && <Text size="xs" tone="subtle">GitHub did not say who you are, so “Mine” is not offered.</Text>}
    </div>
  )
}

/** Open or closed on the left, list or board on the right. */
export function Head({ state, store }: { state: IssuesState; store: IssuesStore }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, marginLeft: -2 }}>
      <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
        <Choice testId="issues" value={state.closed ? 'closed' : 'open'} onPick={id => store.showClosed(id === 'closed')} options={[{ id: 'open', label: 'Open' }, { id: 'closed', label: 'Closed' }]} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 2 }}>
        <IconButton testId="issues-view-list" icon="list" label="Show as a list" selected={state.view === 'list'} onPress={() => store.setView('list')} />
        <IconButton testId="issues-view-board" icon="columns" label="Show as a board" selected={state.view === 'board'} onPress={() => store.setView('board')} />
      </div>
    </div>
  )
}

export function Bar({ state, store, shown }: { state: IssuesState; store: IssuesStore; shown: readonly number[] }) {
  if (!state.selecting) return null
  const n = state.chosen.length
  return (
    <div testId="bulk-bar" style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
      <Text size="xs" tone="muted">{n === 0 ? 'Tick the issues to change.' : `${n} ${n === 1 ? 'issue' : 'issues'} picked`}</Text>
      <PressButton testId="bulk-all" kind="quiet" onPress={() => store.tickAll(n === shown.length ? [] : [...shown])}>{n === shown.length && n > 0 ? 'None' : 'All shown'}</PressButton>
      {n > 0 && <PressButton testId="bulk-close" onPress={() => store.askBulk('close')}>Close…</PressButton>}
      {n > 0 && <PressButton testId="bulk-label" onPress={() => store.askBulk('label')}>Add a label…</PressButton>}
      {n > 0 && <PressButton testId="bulk-assign" onPress={() => store.askBulk('assign')}>Assign…</PressButton>}
    </div>
  )
}

/** The words under an issue's title: what to look at first (priority, who has it), then the rest. */
export function metaOf(issue: { number: number; author: string; updated: string; comments: number; assignees?: string[] }, priority: string) {
  const to = issue.assignees ?? []
  return [`#${issue.number}`, priority !== 'none' ? `priority ${priority}` : '', to.length ? `to ${to.join(', ')}` : '', issue.comments === 1 ? '1 comment' : `${issue.comments} comments`, issue.author, issue.updated].filter(Boolean).join(' · ')
}

/** The rows of the list, one entry each (a group's name, or an issue), so the page's virtual list draws only those in
 * sight: a repository can have hundreds. Each carries its own width and edges. */
export function issueItems(state: IssuesState, store: IssuesStore, rows: ReturnType<typeof useShown>): ReactNode[] {
  if (!rows) return []
  const buckets = groupIssues(rows, state.group)
  const items: ReactNode[] = []
  const slot = (key: string, child: ReactNode, testId?: string) => items.push(<div key={key} testId={testId} style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingLeft: 8, paddingRight: 8, paddingBottom: 1 }}>{child}</div>)
  if (rows.length === 0) slot('none', <div style={{ display: 'flex', paddingLeft: 8, paddingTop: 4 }}><Text tone="subtle">{`No ${state.closed ? 'closed' : 'open'} issues${state.filters.search || state.filters.label || state.filters.assignee || state.filters.author ? ' match' : ''}.`}</Text></div>)
  for (const bucket of buckets) {
    if (bucket.title) slot(`head-${bucket.key}`, <div style={{ display: 'flex', paddingTop: 12, paddingBottom: 4, paddingLeft: 8 }}><Text size="xs" weight={600} tone="muted">{`${bucket.title} (${bucket.rows.length})`}</Text></div>, `bucket-${bucket.key}`)
    for (const issue of bucket.rows) {
      const ticked = state.chosen.includes(issue.number)
      const priority = priorityOf(issue)
      slot(
        `issue-${bucket.key}-${issue.number}`,
        <Row
          testId={`issue-${issue.number}`}
          label={`#${issue.number} ${issue.title}${priority !== 'none' ? `, priority ${priority}` : ''}`}
          selected={state.picked === issue.number}
          onPress={() => store.pick(issue.number)}
          start={state.selecting ? <Checkbox testId={`tick-issue-${issue.number}`} on={ticked} label={`${ticked ? 'Leave out' : 'Pick'} issue ${issue.number}`} onChange={() => store.tick(issue.number)} /> : undefined}
        >
          <Mark icon="issues" color={issue.open ? TINT.green : TINT.grey} />
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 5, paddingBottom: 5 }}>
            <Text weight={500} oneLine>{issue.title}</Text>
            <Text size="xs" tone="subtle" oneLine>{metaOf(issue, priority)}</Text>
          </div>
        </Row>,
      )
    }
  }
  return items
}
