// The box `?` opens: the keys of a page's list.
import { PressButton } from './button'
import { Box, BoxButtons } from './dialog'
import { KEY_LIST } from './pageKeys'
import { Text } from './text'

export function KeysBox({ onClose }: { onClose: () => void }) {
  return (
    <Box testId="keys-box" title="Keys on this page" onClose={onClose}>
      {KEY_LIST.map(row => (
        <div key={row.keys} style={{ display: 'flex', flexDirection: 'row', gap: 12 }}>
          <div style={{ display: 'flex', width: 80, flexShrink: 0 }}><Text mono weight={600}>{row.keys}</Text></div>
          <Text tone="muted">{row.does}</Text>
        </div>
      ))}
      <Text size="xs" tone="subtle">Keys do nothing while you are typing in a box.</Text>
      <BoxButtons>
        <PressButton testId="keys-close" kind="primary" onPress={onClose}>Close</PressButton>
      </BoxButtons>
    </Box>
  )
}
