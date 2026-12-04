// The question before changes are thrown away, and the commit box.
import { PressButton } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import type { ChangesState, ChangesStore } from './store'

export function Discard({ question, store }: { question: NonNullable<ChangesState['discard']>; store: ChangesStore }) {
  return (
    <Box testId="confirm" title={question.title} onClose={() => store.answerDiscard(false)}>
      <Text tone="muted">{question.detail}</Text>
      <BoxButtons>
        <PressButton testId="confirm-no" onPress={() => store.answerDiscard(false)}>Cancel</PressButton>
        <PressButton testId="confirm-yes" kind="danger" onPress={() => store.answerDiscard(true)}>Discard</PressButton>
      </BoxButtons>
    </Box>
  )
}

export function CommitBox({ box, staged, store }: { box: NonNullable<ChangesState['commit']>; staged: boolean; store: ChangesStore }) {
  return (
    <Box testId="commit-box" width={540} title={staged ? 'Commit the staged files' : 'Commit all changes'} onClose={store.closeCommit}>
      <Field testId="commit-title" label="Message" value={box.title} placeholder="Fix the login timeout" onChange={store.typeTitle} onSubmit={() => void store.saveCommit()} />
      <Field testId="commit-body" label="Details" value={box.body} placeholder="Details (optional)" rows={3} onChange={store.typeBody} />
      {box.error && <Text testId="commit-error" tone="danger">{box.error}</Text>}
      <BoxButtons>
        <div style={{ display: 'flex', flexGrow: 1 }}>
          <PressButton testId="commit-write" kind="quiet" onPress={() => void store.writeMessage()}>{box.writing ? 'Writing…' : 'Write it from the changes'}</PressButton>
        </div>
        <PressButton testId="commit-cancel" onPress={store.closeCommit}>Cancel</PressButton>
        <PressButton testId="commit-save" kind="primary" onPress={() => void store.saveCommit()}>{box.saving ? 'Committing…' : 'Commit'}</PressButton>
      </BoxButtons>
    </Box>
  )
}
