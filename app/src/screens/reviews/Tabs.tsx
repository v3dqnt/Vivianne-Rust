// What a pull request holds: the conversation, the changed files and the checks.
import type { PullDetail } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Field } from '../../ui/field'
import { Patch } from '../../ui/patch'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Comment } from './parts'
import type { ReviewsState, ReviewsStore } from './store'

type Shared = { detail: PullDetail; state: ReviewsState; store: ReviewsStore }

export function Conversation({ detail, state, store }: Shared) {
  const { pull, reviews } = detail
  return (
    <>
      <Comment who={pull.author} when={pull.opened} text={pull.body} />
      {reviews.problem && <Text tone="danger">{reviews.problem}</Text>}
      {reviews.rows.map(said => <Comment key={said.id} who={said.who} when={said.when} text={said.text} />)}
      <Field testId="comment-box" label="Comment" value={state.draft} placeholder="Leave a comment" rows={2} onChange={store.type} />
      <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end', flexShrink: 0 }}>
        <PressButton testId="comment-send" onPress={store.comment}>Comment</PressButton>
      </div>
    </>
  )
}

export function Files({ detail, state, store }: Shared) {
  const { colors } = useLook()
  const { files } = detail
  return (
    <>
      {files.problem && <div style={{ display: 'flex', width: '100%', padding: 16 }}><Text tone="danger">{files.problem}</Text></div>}
      {files.rows.map(file => {
        const open = state.open[file.name] ?? false
        return (
          <div key={file.name} style={{ display: 'flex', flexDirection: 'column', width: '100%', gap: 4, paddingLeft: 16, paddingRight: 16, paddingTop: 4, paddingBottom: 4 }}>
            <Row testId={`diff-${file.name}`} label={`${file.name}, ${file.status}`} selected={open} onPress={() => store.toggleFile(file.name)}>
              <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                <Text oneLine>{file.name}</Text>
              </div>
              <Text size="xs" tone="subtle">{file.status}</Text>
              <text style={{ color: colors.success, fontSize: 11 }}>{`+${file.added}`}</text>
              <text style={{ color: colors.danger, fontSize: 11 }}>{`-${file.removed}`}</text>
            </Row>
            {open && (file.diff ? <Patch patch={file.diff} /> : <Text size="xs" tone="subtle">A binary file, or too large for GitHub to show.</Text>)}
          </div>
        )
      })}
    </>
  )
}

export function Checks({ detail }: { detail: PullDetail }) {
  const { colors } = useLook()
  const { checks } = detail
  return (
    <>
      {checks.problem && <Text tone="danger">{checks.problem}</Text>}
      {checks.rows.length === 0 && !checks.problem && <Text tone="subtle">No checks ran on the newest commit.</Text>}
      {checks.rows.map(check => {
        const failed = ['failure', 'timed_out', 'cancelled'].includes(check.conclusion)
        return (
          <div key={check.id} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 10, paddingTop: 6, paddingBottom: 6, borderBottomWidth: 1, borderColor: colors.hairline }}>
            <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
              <Text oneLine>{check.name}</Text>
            </div>
            <Text size="xs" tone={failed ? 'danger' : 'muted'}>{check.conclusion || check.status}</Text>
            <Text size="xs" tone="subtle">{check.took}</Text>
          </div>
        )
      })}
    </>
  )
}
