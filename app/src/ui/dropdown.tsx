// One of a list, shown on a button that opens the list; and a number stepped up and down.
import { Button } from '@gpuix/react'
import { Icon } from './icon'
import { Menu } from './menu'
import { radius, useLook } from './theme'

export function Dropdown<T extends string>({ testId, label, options, value, onPick }: {
  testId: string
  /** What a screen reader calls it. */
  label: string
  options: readonly { id: T; label: string }[]
  value: T
  onPick: (value: T) => void
}) {
  const { colors, scale } = useLook()
  const shown = options.find(option => option.id === value)?.label ?? value
  return (
    <Menu
      align="end"
      entries={options.map(option => ({ id: `${testId}-${option.id}`, label: option.label, checked: option.id === value, onPress: () => onPick(option.id) }))}
      trigger={(press, open) => (
        <Button
          testId={testId}
          aria-label={`${label}: ${shown}`}
          aria-expanded={open}
          onClick={press}
          style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale, height: 28 * scale, paddingLeft: 10, paddingRight: 8, borderRadius: radius.control, borderWidth: 1, borderColor: colors.hairlineStrong, backgroundColor: open ? colors.surface2 : 'transparent', cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
        >
          <text style={{ color: colors.ink, fontSize: 13 * scale, whiteSpace: 'nowrap' }}>{shown}</text>
          <Icon name="chevronDown" color={colors.inkMuted} size={13 * scale} />
        </Button>
      )}
    />
  )
}

/** Two places are enough for any step used, and keep a sum like 1 + 0.05 from showing its tail. */
const tidy = (n: number) => Math.round(n * 100) / 100

export function Stepper({ testId, label, value, min, max, step, onChange }: {
  /** The buttons are `<testId>-less` and `<testId>-more`. */
  testId: string
  label: string
  value: number
  min: number
  max: number
  step: number
  onChange: (value: number) => void
}) {
  const { colors, scale } = useLook()
  const to = (next: number) => onChange(tidy(Math.min(Math.max(next, min), max)))
  const end = (id: 'less' | 'more', words: string, next: number) => (
    <Button
      testId={`${testId}-${id}`}
      aria-label={`${label}: ${id}`}
      onClick={() => to(next)}
      style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 28 * scale, height: 26 * scale, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
    >
      <text style={{ color: colors.ink, fontSize: 14 * scale }}>{words}</text>
    </Button>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, borderRadius: radius.control, borderWidth: 1, borderColor: colors.hairlineStrong }}>
      {end('less', '−', value - step)}
      <div style={{ display: 'flex', justifyContent: 'center', minWidth: 44 * scale }}>
        <text testId={testId} style={{ color: colors.ink, fontSize: 13 * scale }}>{String(tidy(value))}</text>
      </div>
      {end('more', '+', value + step)}
    </div>
  )
}
