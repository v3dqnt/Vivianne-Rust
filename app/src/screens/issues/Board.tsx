// The board: To do, In progress and Done. The columns are worked out from GitHub (a linked branch or an open pull
// request means in progress), so there is nothing to drag: an issue moves when its branch or pull request appears.
// A column is its name, its count and what puts an issue in it, over the issues as rows: no boxes, only the space
// between columns, and "Nothing here" where one is empty.
import { Row } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { columns, priorityOf } from './query'
import type { IssuesState, IssuesStore } from './store'
import type { IssueRow } from '../../bridge'

export function Board({ state, store, rows }: { state: IssuesState; store: IssuesStore; /** Open and closed issues, found and ordered. */ rows: IssueRow[] }) {
  const { colors } = useLook()
  const board = columns(rows)
  const parts: { id: string; title: string; hint: string; empty: string; rows: typeof board.todo }[] = [
    { id: 'todo', title: 'To do', hint: 'Open, with no branch or pull request yet', empty: 'Nothing here.', rows: board.todo },
    { id: 'doing', title: 'In progress', hint: 'A linked branch or an open pull request', empty: 'Nothing here.', rows: board.doing },
    { id: 'done', title: 'Done', hint: state.other && 'problem' in state.other ? 'The closed issues could not be read' : 'Closed, the latest ones', empty: !state.other ? 'Reading the closed issues…' : 'problem' in state.other ? 'Nothing to show.' : 'Nothing here.', rows: board.done },
  ]
  return (
    <div testId="board" style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minHeight: 0, gap: 12, paddingLeft: 16, paddingRight: 16, paddingTop: 4, paddingBottom: 16 }}>
      <Text size="xs" tone="subtle">{`The columns come from GitHub: nothing here keeps a status of its own.${board.unknown ? ' GitHub could not say what is linked, so no issue is shown in progress.' : ''}`}</Text>
      <div style={{ display: 'flex', flexDirection: 'row', flexGrow: 1, minHeight: 0, gap: 24 }}>
        {parts.map(part => (
          <div key={part.id} testId={`column-${part.id}`} style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0, minHeight: 0, gap: 2 }}>
            <div style={{ display: 'flex', flexDirection: 'column', gap: 1, paddingLeft: 8, paddingBottom: 8 }}>
              <Text weight={600}>{`${part.title} (${part.rows.length})`}</Text>
              <Text size="xs" tone="subtle">{part.hint}</Text>
            </div>
            {part.rows.length === 0 && <div style={{ display: 'flex', paddingLeft: 8 }}><Text tone="subtle">{part.empty}</Text></div>}
            {part.rows.length > 0 && (
              <virtual-list estimatedItemHeight={52} style={{ flexGrow: 1, minHeight: 0, width: '100%', scrollbarColor: colors.hairlineStrong }}>
                {part.rows.map(issue => {
                  const priority = priorityOf(issue)
                  const ahead = issue.linked ? [...issue.linked.pulls.filter(pull => pull.state === 'open' || pull.state === 'draft').map(pull => `PR #${pull.number}`), ...issue.linked.branches] : []
                  return (
                    <div key={issue.number} style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingBottom: 2 }}>
                      <Row testId={`card-${issue.number}`} label={`#${issue.number} ${issue.title}, ${part.title}`} selected={state.picked === issue.number} onPress={() => store.pick(issue.number)}>
                        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 5, paddingBottom: 5 }}>
                          <Text weight={500}>{issue.title}</Text>
                          <Text size="xs" tone="subtle" oneLine>{[`#${issue.number}`, priority !== 'none' ? `priority ${priority}` : '', (issue.assignees ?? []).join(', '), ...ahead].filter(Boolean).join(' · ')}</Text>
                        </div>
                      </Row>
                    </div>
                  )
                })}
              </virtual-list>
            )}
          </div>
        ))}
      </div>
    </div>
  )
}
