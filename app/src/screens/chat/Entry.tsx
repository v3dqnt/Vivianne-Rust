// One entry of the transcript.
import type { Item } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Said } from './Said'
import { Thought } from './Thought'
import type { ThreadState, ThreadStore } from './store'
import { Tool } from './Tool'

export function Entry({ item, index, revealed, cards, plan, flipped, live, store }: {
  item: Item
  index: number
  revealed: boolean
  cards: ThreadState['cards']
  plan: boolean
  flipped: string[]
  /** The newest entry of a run that is working. */
  live: boolean
  store: ThreadStore
}) {
  const { colors } = useLook()
  switch (item.kind) {
    case 'user':
    case 'assistant':
      return <Said text={item.value} mine={item.kind === 'user'} index={index} revealed={revealed} cards={cards} plan={plan} store={store} />
    case 'thought':
      return <Thought text={item.value} index={index} live={live} open={flipped.includes(`thought-${index}`)} store={store} />
    case 'notice':
      return <Text size="xs" tone="subtle">{item.value}</Text>
    case 'alert': {
      const [kind, words] = item.value
      const lead = kind === 'error' ? 'Error: ' : kind === 'warning' ? 'Warning: ' : ''
      return <Text tone={kind === 'error' ? 'danger' : 'muted'}>{lead + words}</Text>
    }
    case 'tool':
      return <Tool tool={item.value} flipped={flipped.includes(`tool-${item.value.id}`)} store={store} />
    case 'approval': {
      const { id, title, answer } = item.value
      return (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 8, padding: 12, borderRadius: radius.surface, borderWidth: 1, borderColor: colors.hairlineStrong, backgroundColor: colors.surface1 }}>
          <Text weight={600}>{title}</Text>
          {answer === null ? (
            <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
              <PressButton testId={`allow-${id}`} kind="primary" onPress={() => store.answer(id, true)}>Allow</PressButton>
              <PressButton testId={`deny-${id}`} onPress={() => store.answer(id, false)}>Deny</PressButton>
            </div>
          ) : (
            <Text size="xs" tone="subtle">{answer ? 'Allowed' : 'Denied'}</Text>
          )}
        </div>
      )
    }
  }
}
