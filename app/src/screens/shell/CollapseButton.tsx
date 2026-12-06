// Hides or shows the sidebar. The strip over the page has it while the sidebar is hidden.
import { IconButton } from '../../ui/button'

export function CollapseButton({ onPress, color }: { onPress: () => void; color?: string }) {
  return <IconButton testId="toggle-sidebar" icon="panelLeft" label="Show or hide the sidebar" color={color} onPress={onPress} />
}
