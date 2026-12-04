// One entry of the transcript.
import type { Item } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { Reply } from './Reply'
import type { ThreadStore } from './store'
import { Tool } from './Tool'

export function Entry({ item, store }: { item: Item; store: ThreadStore }) {
  const { colors } = useLook()
  switch (item.kind) {
    case 'user':
      return (
        <div style={{ display: 'flex', flexDirection: 'row', justifyContent: 'end' }}>
          <div style={{ display: 'flex', maxWidth: '85%', paddingLeft: 12, paddingRight: 12, paddingTop: 8, paddingBottom: 8, borderRadius: radius.surface, backgroundColor: colors.surface2 }}>
            <Text size="base">{item.value}</Text>
          </div>
        </div>
      )
    case 'assistant':
      return <Reply source={item.value} />
    case 'thought':
      return <Text tone="subtle">{item.value}</Text>
    case 'notice':
      return <Text size="xs" tone="subtle">{item.value}</Text>
    case 'alert': {
      const [kind, words] = item.value
      const lead = kind === 'error' ? 'Error: ' : kind === 'warning' ? 'Warning: ' : ''
      return <Text tone={kind === 'error' ? 'danger' : 'muted'}>{lead + words}</Text>
    }
    case 'tool':
      return <Tool tool={item.value} />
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
