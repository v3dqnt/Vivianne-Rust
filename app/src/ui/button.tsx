// Controls that are pressed. Built on the library's button, so Tab reaches them and Enter and Space press them.
import type { ReactNode } from 'react'
import { Button } from '@gpuix/react'
import { Icon, type IconName } from './icon'
import { radius, useLook } from './theme'

export function IconButton({ icon, label, onPress, selected, testId }: {
  icon: IconName
  /** What a screen reader says. */
  label: string
  onPress: () => void
  selected?: boolean
  testId?: string
}) {
  const { colors } = useLook()
  return (
    <Button
      testId={testId}
      aria-label={label}
      onClick={onPress}
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        width: 28,
        height: 28,
        flexShrink: 0,
        borderRadius: radius.control,
        cursor: 'pointer',
        backgroundColor: selected ? colors.surface2 : 'transparent',
        hover: { backgroundColor: colors.surface2 },
        active: { backgroundColor: colors.surface3 },
        focusVisible: { outlineWidth: 1, outlineColor: colors.accentText },
      }}
    >
      <Icon name={icon} color={colors.inkMuted} />
    </Button>
  )
}

/** One line of a list. `end` sits beside the part that is pressed, never inside it: a press reaches every clickable
 * element under it. */
export function Row({ label, onPress, selected, children, end, testId }: {
  label: string
  onPress: () => void
  selected?: boolean
  children: ReactNode
  end?: ReactNode
  testId?: string
}) {
  const { colors } = useLook()
  return (
    <div
      style={{
        display: 'flex',
        flexDirection: 'row',
        alignItems: 'center',
        flexShrink: 0,
        paddingRight: end ? 2 : 0,
        borderRadius: radius.control,
        backgroundColor: selected ? colors.surface2 : 'transparent',
        hover: { backgroundColor: colors.surface2 },
      }}
    >
      <Button
        testId={testId}
        aria-label={label}
        aria-selected={selected}
        onClick={onPress}
        style={{
          display: 'flex',
          flexDirection: 'row',
          alignItems: 'center',
          gap: 8,
          flexGrow: 1,
          minWidth: 0,
          minHeight: 30,
          paddingLeft: 8,
          paddingRight: 8,
          borderRadius: radius.control,
          cursor: 'pointer',
          active: { backgroundColor: colors.surface3 },
          focusVisible: { outlineWidth: 1, outlineColor: colors.accentText },
        }}
      >
        {children}
      </Button>
      {end}
    </div>
  )
}
