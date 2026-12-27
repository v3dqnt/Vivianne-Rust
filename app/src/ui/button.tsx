// Controls that are pressed. Built on the library's button, so Tab reaches them and Enter and Space press them.
import type { ReactNode } from 'react'
import { Button, useGpuixRequired } from '@gpuix/react'
import { Icon, type IconName } from './icon'
import { Tip, useTip } from './text'
import { radius, useLook } from './theme'

export function IconButton({ icon, label, onPress, selected, testId, color, primary, disabled, round, box = 28, glyph }: {
  /** The button's side and its icon's, where a row is smaller than usual. */
  box?: number
  /** A circle, for the one button a place ends on, like Send. */
  round?: boolean
  glyph?: number
  /** Filled with the theme's main colour: the one thing the place is for. */
  primary?: boolean
  disabled?: boolean
  /** Instead of the theme's muted ink. */
  color?: string
  icon: IconName | ReactNode
  /** What a screen reader says. */
  label: string
  onPress: () => void
  selected?: boolean
  testId?: string
}) {
  const { colors } = useLook()
  const tip = useTip()
  return (
    <div {...tip.on} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
    {tip.side && <Tip side={tip.side}>{label}</Tip>}
    <Button
      testId={testId}
      aria-label={label}
      disabled={disabled}
      focusableWhenDisabled={false}
      onClick={onPress}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        width: box,
        height: box,
        flexShrink: 0,
        borderRadius: round ? box / 2 : radius.control,
        cursor: disabled ? 'default' : 'pointer',
        opacity: disabled && !primary ? 0.5 : 1,
        // A filled button that cannot be pressed keeps only a trace of its fill.
        backgroundColor: primary ? (disabled ? `${colors.primary}26` : colors.primary) : selected ? colors.surface2 : 'transparent',
        hover: disabled ? {} : { backgroundColor: primary ? colors.primaryHover : colors.surface2 },
        active: disabled ? {} : { backgroundColor: primary ? colors.primaryPressed : colors.surface3 },
        focusVisible: { outlineWidth: 2, outlineColor: colors.accentText },
      }}
    >
      {typeof icon !== 'string' ? icon : <Icon name={icon as IconName} size={glyph} color={color ?? (primary ? (disabled ? colors.inkSubtle : colors.onPrimary) : colors.inkMuted)} />}
    </Button>
    </div>
  )
}

/** A button with words. */
export function PressButton({ children, onPress, kind = 'secondary', selected, testId, label }: {
  children: string
  onPress: () => void
  kind?: 'primary' | 'secondary' | 'quiet' | 'danger'
  /** What a screen reader says, when the words alone do not say which thing is meant. */
  label?: string
  selected?: boolean
  testId?: string
}) {
  const { colors, scale } = useLook()
  const fill = kind === 'primary' ? colors.primary : kind === 'quiet' && !selected ? 'transparent' : colors.surface2
  const over = kind === 'primary' ? colors.primaryHover : colors.surface3
  const pressed = kind === 'primary' ? colors.primaryPressed : colors.surface3
  const ink = kind === 'primary' ? colors.onPrimary : kind === 'danger' ? colors.danger : colors.ink
  return (
    <Button
      testId={testId}
      aria-label={label ?? children}
      aria-selected={selected}
      onClick={onPress}
      style={{ display: 'flex', flexShrink: 0, alignItems: 'center', height: 28 * scale, paddingLeft: 10, paddingRight: 10, borderRadius: radius.control, cursor: 'pointer', backgroundColor: fill, hover: { backgroundColor: over }, active: { backgroundColor: pressed }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
    >
      <text style={{ fontSize: 13.5 * scale, fontWeight: 400, color: ink }}>{children}</text>
    </Button>
  )
}

/** One line of a list; Up and Down move to the tab stop before and after. `end` sits beside the part that is pressed, never inside it: a press reaches every clickable
 * element under it. */
export function Row({ label, onPress, selected, marked, children, start, end, testId, onMenu, onFocus, onBlur }: {
  /** Before the part that is pressed, as `end` is after it: a tick box has to sit outside it. */
  start?: ReactNode
  label: string
  onPress: () => void
  /** Asks for the row's own menu: a right click, or Shift+F10. */
  onMenu?: () => void
  /** The keyboard arriving on the row and leaving it. */
  onFocus?: () => void
  onBlur?: () => void
  selected?: boolean
  /** The picked fill is drawn by the list behind the row, so the row paints none of its own. */
  marked?: boolean
  children: ReactNode
  end?: ReactNode
  testId?: string
}) {
  const { colors } = useLook()
  const renderer = useGpuixRequired()
  return (
    <div
      onAuxClick={onMenu && (event => event.isRightClick && onMenu())}
      style={{
        display: 'flex',
        flexDirection: 'row',
        alignItems: 'center',
        flexShrink: 0,
        paddingRight: end ? 2 : 0,
        borderRadius: radius.row,
        backgroundColor: selected && !marked ? colors.surface3 : 'transparent',
        // Half as strong under the pointer as when picked, so the picked row still stands out.
        hover: { backgroundColor: !selected ? colors.surface2 : marked ? 'transparent' : colors.surface3 },
      }}
    >
      {start}
      <Button
        testId={testId}
        aria-label={label}
        aria-selected={selected}
        onClick={onPress}
        onFocus={onFocus}
        onBlur={onBlur}
        onKeyDown={event => {
          if (event.key === 'up') renderer.focusPrevious?.()
          if (event.key === 'down') renderer.focusNext?.()
          if (event.key === 'f10' && event.modifiers?.shift) onMenu?.()
        }}
        style={{
          display: 'flex',
          flexDirection: 'row',
          alignItems: 'center',
          gap: 8,
          flexGrow: 1,
          minWidth: 0,
          minHeight: 28,
          paddingLeft: 8,
          paddingRight: 8,
          borderRadius: radius.row,
          cursor: 'pointer',
          active: { backgroundColor: colors.surface3 },
          focusVisible: { outlineWidth: 2, outlineColor: colors.accentText },
        }}
      >
        {children}
      </Button>
      {end}
    </div>
  )
}
