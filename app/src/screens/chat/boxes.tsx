// The boxes a thread opens: the model and thinking choice, and the questions before undoing and before full access.
import { useState } from 'react'
import type { Thinking } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { ThreadState, ThreadStore } from './store'

const LEVELS: Thinking[] = ['off', 'low', 'medium', 'high']
/** More than this are found by typing, not by scrolling. */
const SHOWN = 60

export function ModelBox({ state, store }: { state: ThreadState; store: ThreadStore }) {
  const { colors } = useLook()
  const [wanted, setWanted] = useState('')
  const choices = state.picker?.choices ?? []
  const matching = choices.filter(choice => `${choice.provider} ${choice.name} ${choice.id}`.toLowerCase().includes(wanted.trim().toLowerCase()))
  return (
    <Box testId="model-box" width={520} title="Model and thinking" onClose={store.closePicker}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 }}>
        <Text tone="muted">Thinking</Text>
        {LEVELS.map(level => (
          <PressButton key={level} testId={`thinking-${level}`} kind="quiet" selected={state.thinking === level} onPress={() => store.setThinking(level)}>{level}</PressButton>
        ))}
      </div>
      <Field testId="model-search" label="Search the models" value={wanted} placeholder="Search" onChange={setWanted} />
      <div style={{ display: 'flex', flexDirection: 'column', height: 320, overflowY: 'scroll', scrollbarColor: colors.hairlineStrong }}>
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 1 }}>
          {choices.length === 0 && <Text tone="subtle">Looking for models…</Text>}
          {matching.slice(0, SHOWN).map(choice => (
            <Row key={`${choice.provider}-${choice.id}`} testId={`model-${choice.provider}-${choice.id}`} label={`${choice.name}, ${choice.provider}`} onPress={() => store.selectModel(choice.provider, choice.id)}>
              <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
                <Text oneLine>{choice.name}</Text>
              </div>
              <Text size="xs" tone="subtle">{choice.provider}</Text>
            </Row>
          ))}
          {matching.length > SHOWN && <Text size="xs" tone="subtle">{`${matching.length - SHOWN} more: type to narrow the list.`}</Text>}
        </div>
      </div>
      <BoxButtons>
        <PressButton testId="picker-done" onPress={store.closePicker}>Done</PressButton>
      </BoxButtons>
    </Box>
  )
}

const QUESTIONS = {
  undo: { title: 'Undo the newest run?', detail: 'The files it changed are put back. A file changed again since is left as it is.', yes: 'Undo the run' },
  full_access: { title: 'Enable Full access?', detail: 'Commands and edits can then write anywhere you can, outside the project too. Only use it when you trust the current task.', yes: 'Enable Full access' },
  rewind: { title: 'Go back to before this message?', detail: 'The conversation is cut there and the files this thread changed since are put back. A copy of the whole conversation is saved first.', yes: 'Go back' },
} as const

export function Question({ asking, store }: { asking: keyof typeof QUESTIONS; store: ThreadStore }) {
  const question = QUESTIONS[asking]
  const id = { undo: 'undo', full_access: 'access', rewind: 'confirm' }[asking]
  return (
    <Box testId="question" title={question.title} onClose={() => store.answerQuestion(false)}>
      <Text tone="muted">{question.detail}</Text>
      <BoxButtons>
        <PressButton testId={`${id}-no`} onPress={() => store.answerQuestion(false)}>Cancel</PressButton>
        <PressButton testId={`${id}-yes`} kind="danger" onPress={() => store.answerQuestion(true)}>{question.yes}</PressButton>
      </BoxButtons>
    </Box>
  )
}
