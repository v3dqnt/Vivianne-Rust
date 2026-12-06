// The one selector for what the agent may do: whether it asks first and, in the same menu, where it may write. While
// planning, a chip beside it leaves plan mode.
import { Button } from '@gpuix/react'
import type { Mode } from '../../bridge'
import { Icon } from '../../ui/icon'
import { Menu, type MenuEntry } from '../../ui/menu'
import { MenuButton } from '../../ui/menuButton'
import { Text } from '../../ui/text'
import { soft } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'
import type { ThreadState, ThreadStore } from './store'

const FULL = 'danger-full-access'

export function AccessMenu({ state, store }: { state: ThreadState; store: ThreadStore }) {
  const { mode, sandbox } = state.controls
  const choices = state.choices
  const current = choices?.modes.find(choice => choice.value === mode)
  // A coding agent runs its own tools, so it has no file access choice.
  const access = choices?.access.find(choice => choice.value === sandbox)
  // File access is named only when something is held back, so a limit is never out of sight.
  const label = [current?.label ?? mode, access && sandbox !== FULL ? access.label : null].filter(Boolean).join(' · ')
  const entries: MenuEntry[] = (choices?.modes ?? []).map(choice => ({
    id: `mode-${choice.value}`,
    label: `${choice.label}: ${choice.hint}`,
    checked: choice.value === mode,
    onPress: () => store.setMode(choice.value as Mode),
  }))
  if (sandbox !== null) {
    entries.push('separator', { heading: 'File access' })
    for (const choice of choices?.access ?? []) {
      entries.push({
        id: `access-${choice.value}`,
        label: choice.refused ? `${choice.label} (this machine can't: commands are refused)` : choice.label,
        checked: choice.value === sandbox,
        onPress: () => store.pickAccess(choice.value),
      })
    }
  }
  const tip = [current?.hint, access?.hint].filter(Boolean).join(' ')
  return <Menu side="top" wide entries={entries} trigger={(press, open) => <MenuButton testId="access" label={label} tip={tip} open={open} press={press} />} />
}

export function PlanChip({ onLeave }: { onLeave: () => void }) {
  const { colors, scale, dark } = useLook()
  return (
    <Button
      testId="plan-chip"
      aria-label="Leave plan mode"
      onClick={onLeave}
      style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 4 * scale, height: 28 * scale, paddingLeft: 8 * scale, paddingRight: 8 * scale, borderRadius: radius.control, backgroundColor: colors.surface2, boxShadow: soft(dark), cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      <Icon name="close" color={colors.inkMuted} size={12 * scale} />
      <Text tone="muted" weight={500} second>Plan</Text>
    </Button>
  )
}
