// The terminal under the page.
import { useWindowSize } from '@gpuix/react'
import type { terminal } from '../../bridge'
import { IconButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { TerminalPanel } from '../panels/TerminalPanel'

const HEIGHT = 260
/** The width of one letter of the terminal's typeface at its size, and what its borders and padding take. */
const LETTER = 6.6
const EDGES = 36
const LINES = 12

export function UnderTerminal({ folder, open, beside, onClose }: {
  folder: string
  open: typeof terminal
  /** The width the sidebar takes next to the page. */
  beside: number
  onClose: () => void
}) {
  const { colors } = useLook()
  const { width } = useWindowSize()
  const columns = Math.max(20, Math.floor((width - beside - EDGES) / LETTER))
  return (
    <div testId="terminal-strip" style={{ display: 'flex', flexDirection: 'column', height: HEIGHT, flexShrink: 0, borderTopWidth: 1, borderColor: colors.hairline, backgroundColor: colors.recess }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'space-between', paddingLeft: 12, paddingRight: 12, flexShrink: 0 }}>
        <Text size="label" tone="subtle" weight={600}>TERMINAL</Text>
        <IconButton testId="terminal-close" icon="close" label="Hide the terminal" onPress={onClose} />
      </div>
      <TerminalPanel key={folder} folder={folder} open={open} columns={columns} lines={LINES} />
    </div>
  )
}
