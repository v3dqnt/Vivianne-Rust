// What was said during a turn: each message waits here, unread by the agent, until the turn ends. Read now says it to
// the agent at once; the cross takes it back.
import { IconButton, PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { QueuedMessage } from '../../bridge'

export function Queued({ messages, onReadNow, onRemove }: {
  messages: QueuedMessage[]
  onReadNow: (id: number) => void
  onRemove: (id: number) => void
}) {
  const { colors } = useLook()
  return (
    <div testId="queued" style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
      {messages.map(message => (
        <div key={message.id} testId={`queued-${message.id}`} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, paddingLeft: 8, paddingRight: 2, borderRadius: 8, backgroundColor: colors.surface2 }}>
          <div style={{ display: 'flex', flexGrow: 1, minWidth: 0, overflow: 'hidden' }}>
            <Text tone="muted" oneLine>{message.text}</Text>
          </div>
          <PressButton testId={`read-now-${message.id}`} kind="quiet" label="Read now" onPress={() => onReadNow(message.id)}>Read now</PressButton>
          <IconButton testId={`unqueue-${message.id}`} icon="close" label="Take this message back" box={22} glyph={12} onPress={() => onRemove(message.id)} />
        </div>
      ))}
    </div>
  )
}
