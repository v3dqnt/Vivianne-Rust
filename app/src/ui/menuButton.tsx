// The button that opens a list of choices: its words, a mark that it opens, and what it is for under the pointer.
// It is as small as the message box's row asks, and grows with the interface size.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import { Icon, type IconName } from './icon'
import { Tip } from './text'
import { radius, useLook } from './theme'

export function MenuButton({ testId, label, tip, open, press, caret = true, icon }: {
  testId: string
  label: string
  tip?: string
  open: boolean
  press: () => void
  caret?: boolean
  /** Drawn before the words. */
  icon?: IconName
}) {
  const { colors, scale } = useLook()
  const [over, setOver] = useState(false)
  return (
    <div onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', flexDirection: 'column', flexShrink: 1, minWidth: 0 }}>
      {over && !open && tip && <Tip>{tip}</Tip>}
      <Button
        testId={testId}
        aria-label={tip ? `${label}. ${tip}` : label}
        aria-expanded={open}
        onClick={press}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4 * scale, height: 20 * scale, minWidth: 0, paddingLeft: 4 * scale, paddingRight: 4 * scale, borderRadius: radius.control, cursor: 'pointer', backgroundColor: open ? colors.surface3 : 'transparent', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
      >
        {icon && <Icon name={icon} color={colors.ink} size={12 * scale} />}
        <text style={{ color: colors.ink, fontSize: 12 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{label}</text>
        {caret && <Icon name="chevronDown" color={colors.inkMuted} size={12 * scale} />}
      </Button>
    </div>
  )
}
