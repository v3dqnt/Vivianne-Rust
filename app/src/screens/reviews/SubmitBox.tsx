// A pending review, shown whole before it is posted: what is said on top, each comment on its line, and how it will be
// posted (comment, approve or request changes). Nothing is posted before the press in this box.
import type { Submission } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Choice } from '../../ui/controls'
import { Box, BoxButtons } from '../../ui/dialog'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { ReviewsState, ReviewsStore } from './store'

const EVENTS: { id: Submission['event']; label: string }[] = [
  { id: 'comment', label: 'Comment' },
  { id: 'approve', label: 'Approve' },
  { id: 'requestChanges', label: 'Request changes' },
]

const HOW: Record<Submission['event'], string> = {
  comment: 'It is posted as a comment: it does not approve or block.',
  approve: 'It is posted as an approval.',
  requestChanges: 'It is posted as a request for changes: it blocks the merge until you or someone else approves.',
}

export function SubmitBox({ number, state, store }: { number: number; state: ReviewsState; store: ReviewsStore }) {
  const { colors } = useLook()
  const box = state.submit
  if (!box) return null
  const { comments } = state.pending
  const sha = state.detail && 'value' in state.detail ? state.detail.value.pull.sha : ''
  const older = comments.length > 0 && !!state.pending.head && !!sha && state.pending.head !== sha
  return (
    <Box testId="submit-box" width={600} title={`Submit your review of #${number}`} onClose={store.closeSubmit}>
      <Choice testId="submit-event" value={box.event} onPick={store.chooseEvent} options={EVENTS} />
      <Text size="xs" tone="subtle">{HOW[box.event]}</Text>
      <Field testId="submit-body" label="Summary" placeholder="A summary of your review (optional for a comment or an approval)" value={box.body} rows={3} onChange={store.typeSummary} />
      <Text size="xs" weight={600} tone="muted">{comments.length === 0 ? 'No comments on lines.' : `${comments.length === 1 ? '1 comment' : `${comments.length} comments`} on lines, to be posted as they are:`}</Text>
      <div testId="submit-comments" style={{ display: 'flex', flexDirection: 'column', gap: 6, maxHeight: 220, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
        {comments.map((comment, at) => (
          <div key={at} style={{ display: 'flex', flexDirection: 'column', gap: 2, padding: 8, borderRadius: radius.control, backgroundColor: colors.recess }}>
            <Text size="xs" tone="subtle" mono>{`${comment.path}:${comment.line}`}</Text>
            <Text>{comment.body}</Text>
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId={`submit-remove-${at}`} kind="quiet" label={`Take out the comment on ${comment.path} line ${comment.line}`} onPress={() => store.removePending(at)}>Take out</PressButton>
            </div>
          </div>
        ))}
      </div>
      {older && <Text size="xs" tone="muted">These comments were written against an older commit of the pull request. GitHub places them by that commit.</Text>}
      {box.problem && <Text testId="submit-problem" tone="danger">{box.problem}</Text>}
      <BoxButtons>
        <PressButton testId="submit-cancel" onPress={store.closeSubmit}>Cancel</PressButton>
        <PressButton testId="submit-go" kind="primary" onPress={() => void store.submitReview()}>{box.busy ? 'Posting…' : box.event === 'approve' ? 'Approve' : box.event === 'requestChanges' ? 'Request changes' : 'Post the comments'}</PressButton>
      </BoxButtons>
    </Box>
  )
}
