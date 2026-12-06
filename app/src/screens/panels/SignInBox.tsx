// A coding agent's own sign-in, run in a terminal over the page.
import { terminal } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Box, BoxButtons } from '../../ui/dialog'
import { Text } from '../../ui/text'
import { TerminalPanel } from './TerminalPanel'

export function SignInBox({ name, command, folder, onDone, onClose, open = terminal }: {
  name: string
  command: string
  folder: string
  /** The person says it worked. */
  onDone: () => void
  onClose: () => void
  open?: typeof terminal
}) {
  return (
    <Box testId="sign-in" width={520} title={`Sign in to ${name}`} onClose={onClose}>
      <Text size="xs" tone="muted">{`Running: ${command}`}</Text>
      <div style={{ display: 'flex', flexDirection: 'column', height: 400 }}>
        <TerminalPanel folder={folder} command={command} open={open} />
      </div>
      <BoxButtons>
        <PressButton testId="sign-in-close" onPress={onClose}>Close</PressButton>
        <PressButton testId="sign-in-done" kind="primary" onPress={onDone}>I have signed in</PressButton>
      </BoxButtons>
    </Box>
  )
}
