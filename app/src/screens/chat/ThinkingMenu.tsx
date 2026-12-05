// How much the model thinks before answering and, in the same menu where the thread has it, agent teamwork.
import type { Thinking } from '../../bridge'
import { Menu, type MenuEntry } from '../../ui/menu'
import { MenuButton } from '../../ui/menuButton'
import type { ThreadState, ThreadStore } from './store'

const LEVELS: { level: Thinking; label: string }[] = [
  { level: 'off', label: 'Off' },
  { level: 'low', label: 'Low' },
  { level: 'medium', label: 'Medium' },
  { level: 'high', label: 'High' },
]

export function ThinkingMenu({ state, store }: { state: ThreadState; store: ThreadStore }) {
  const entries: MenuEntry[] = LEVELS.map(({ level, label }) => ({
    id: `thinking-${level}`,
    label,
    checked: level === state.thinking,
    onPress: () => store.setThinking(level),
  }))
  const team = state.controls.team
  if (team !== null) {
    entries.push('separator', { id: 'team', label: 'Enable agent teamwork', checked: team, onPress: store.toggleTeam }, { heading: 'A shared task board; uses more tokens' })
  }
  const label = LEVELS.find(entry => entry.level === state.thinking)!.label
  return <Menu side="top" align="end" entries={entries} trigger={(press, open) => <MenuButton testId="thinking" label={label} tip="Thinking: how much the model thinks before answering" caret={false} open={open} press={press} />} />
}
