// The questions a thread asks before it widens what the agent may do or drops teamwork.
import { PressButton } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { Text } from '../../ui/text'
import type { ThreadStore } from './store'

const QUESTIONS = {
  full_access: { title: 'Enable Full access?', detail: 'Commands and edits can then write anywhere you can, outside the project too. Only use it when you trust the current task.', yes: 'Enable Full access' },
  team_off: { title: 'Turn off agent teamwork?', detail: "The shared task tools and their instructions stop. Tasks on the board are kept. The model's cache may be lost, which costs more tokens.", yes: 'Turn off' },
} as const

export function Question({ asking, store }: { asking: keyof typeof QUESTIONS; store: ThreadStore }) {
  const question = QUESTIONS[asking]
  const id = { full_access: 'access', team_off: 'team' }[asking]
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
