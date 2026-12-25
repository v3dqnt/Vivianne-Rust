// The walkthrough at the top of a pull request: the issues its description says it closes, what the change does in a
// model's words (on a press), and its files grouped by the part of the project they are in.
import type { PullDetail } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { Reply } from '../chat/Reply'
import { areas, linkedIssues } from './walk'
import type { ReviewsState, ReviewsStore } from './store'

export function Walkthrough({ detail, state, store, guides, onOpenIssue, onArea }: {
  detail: PullDetail
  state: ReviewsState
  store: ReviewsStore
  /** Review guides are on for the project. */
  guides: boolean
  onOpenIssue?: (number: number) => void
  /** Narrows the files to one area. */
  onArea: (name: string) => void
}) {
  const issues = linkedIssues(detail.pull.body)
  const parts = areas(detail.files.rows)
  return (
    <div testId="walkthrough" style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 10 }}>
      {issues.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
          <Text tone="muted">It says it closes:</Text>
          {issues.map(number => (onOpenIssue
            ? <PressButton key={number} testId={`linked-issue-${number}`} label={`Open issue ${number}`} onPress={() => onOpenIssue(number)}>{`Issue #${number}`}</PressButton>
            : <Text key={number} weight={600}>{`Issue #${number}`}</Text>))}
        </div>
      )}
      {guides && (
        <div style={{ display: 'flex', flexDirection: 'row' }}>
          <PressButton testId="explain" onPress={store.explain}>{state.busy === 'Explaining' ? 'Explaining…' : 'Explain this change'}</PressButton>
        </div>
      )}
      {state.explanation && ('value' in state.explanation ? <Reply source={state.explanation.value} /> : 'problem' in state.explanation && <Text tone="danger">{state.explanation.problem}</Text>)}
      {parts.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          <Text size="xs" weight={500} tone="muted">Where the change is</Text>
          {/* The quiet buttons keep their 10 of padding, so the column is drawn 10 left of the words and their words line up. */}
          <div style={{ display: 'flex', flexDirection: 'column', marginLeft: -10 }}>
            {parts.map(area => (
              <div key={area.name} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
                <PressButton testId={`area-${area.name}`} kind="quiet" label={`Show the ${area.files.length} files in ${area.name}`} onPress={() => onArea(area.name)}>{area.name}</PressButton>
                <Text size="xs" tone="subtle">{`${area.files.length === 1 ? '1 file' : `${area.files.length} files`} · +${area.added} −${area.removed}`}</Text>
              </div>
            ))}
          </div>
        </div>
      )}
    </div>
  )
}
