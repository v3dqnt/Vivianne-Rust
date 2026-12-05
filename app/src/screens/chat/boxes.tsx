// The questions a thread asks before it undoes, goes back, widens what the agent may do or drops teamwork.
import { PressButton } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { Text } from '../../ui/text'
import type { ThreadStore } from './store'

const QUESTIONS = {
  undo: { title: 'Undo the newest run?', detail: 'The files it changed are put back. A file changed again since is left as it is.', yes: 'Undo the run' },
  full_access: { title: 'Enable Full access?', detail: 'Commands and edits can then write anywhere you can, outside the project too. Only use it when you trust the current task.', yes: 'Enable Full access' },
  rewind: { title: 'Go back to before this message?', detail: 'The conversation is cut there and the files this thread changed since are put back. A copy of the whole conversation is saved first.', yes: 'Go back' },
  team_off: { title: 'Turn off agent teamwork?', detail: "The shared task tools and their instructions stop. Tasks on the board are kept. The model's cache may be lost, which costs more tokens.", yes: 'Turn off' },
} as const

export function Question({ asking, store }: { asking: keyof typeof QUESTIONS; store: ThreadStore }) {
  const question = QUESTIONS[asking]
  const id = { undo: 'undo', full_access: 'access', rewind: 'confirm', team_off: 'team' }[asking]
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
