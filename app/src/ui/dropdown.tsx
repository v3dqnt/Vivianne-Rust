// One of a list, shown on a button that opens the list; and a number stepped up and down.
import { useRef, useState } from 'react'
import { Button } from '@gpuix/react'
import { Icon } from './icon'
import { Menu } from './menu'
import { soft } from './raised'
import { radius, useLook } from './theme'

export function Dropdown<T extends string>({ testId, label, options, value, onPick }: {
  testId: string
  /** What a screen reader calls it. */
  label: string
  options: readonly { id: T; label: string }[]
  value: T
  onPick: (value: T) => void
}) {
  const { colors, scale, dark } = useLook()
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
          style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 * scale, height: 28 * scale, paddingLeft: 10, paddingRight: 8, borderRadius: radius.control, backgroundColor: open ? colors.surface3 : colors.surface2, boxShadow: soft(dark), cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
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
  const { colors, scale, font, dark } = useLook()
  /** What is being typed, until Enter or leaving the box keeps it. */
  const [typed, setTyped] = useState<string | null>(null)
  // Also held outside the drawing, so an Enter that arrives before the next frame still sees the last letter.
  const held = useRef<string | null>(null)
  const hold = (text: string | null) => {
    held.current = text
    setTyped(text)
  }
  const to = (next: number) => onChange(tidy(Math.min(Math.max(next, min), max)))
  const enter = () => {
    const text = held.current?.trim()
    if (text === undefined) return
    hold(null)
    if (text !== '' && Number.isFinite(Number(text))) to(Number(text))
  }
  const end = (id: 'less' | 'more', next: number) => (
    <Button
      testId={`${testId}-${id}`}
      aria-label={`${label}: ${id}`}
      onClick={() => to(next)}
      style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 28 * scale, height: 26 * scale, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      <Icon name={id === 'less' ? 'minus' : 'plus'} color={colors.ink} size={14} />
    </Button>
  )
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 2, borderRadius: radius.control, backgroundColor: colors.surface2, boxShadow: soft(dark) }}>
      {end('less', value - step)}
      <div style={{ display: 'flex', flexDirection: 'column', width: 48 * scale }}>
        <input
          testId={testId}
          aria-label={label}
          value={typed ?? String(tidy(value))}
          onChange={event => hold(event.value ?? '')}
          onSubmit={enter}
          onBlur={enter}
          theme={{ caret: colors.accentText }}
          style={{ color: colors.ink, fontFamily: font, fontSize: 13 * scale, lineHeight: 20 * scale, textAlign: 'center' }}
        />
      </div>
      {end('more', value + step)}
    </div>
  )
}
