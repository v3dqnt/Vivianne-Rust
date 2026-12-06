// The Inbox. The app has nothing to put in it yet: the same words as the screen it replaces.
import { Text } from '../../ui/text'

export function Inbox() {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, alignItems: 'center', justifyContent: 'center', gap: 6 }}>
      <Text testId="page-title" size="lg">Nothing here yet</Text>
      <Text tone="subtle">Chat with a shared project's members isn't built yet.</Text>
    </div>
  )
}
