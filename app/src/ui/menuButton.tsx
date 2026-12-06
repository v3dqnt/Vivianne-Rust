// The button that opens a list of choices: its words, a mark that it opens, and what it is for under the pointer.
// Its words are quieter than what is typed over it, and it grows with the interface size.
import { Button } from '@gpuix/react'
import { Icon, type IconName } from './icon'
import { Tip, useTip } from './text'
import { radius, SECONDARY, useLook } from './theme'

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
  const hover = useTip()
  return (
    <div {...hover.on} style={{ display: 'flex', flexDirection: 'column', flexShrink: 1, minWidth: 0 }}>
      {hover.side && !open && tip && <Tip side={hover.side}>{tip}</Tip>}
      <Button
        testId={testId}
        aria-label={tip ? `${label}. ${tip}` : label}
        aria-expanded={open}
        onClick={press}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 * scale, height: 28 * scale, minWidth: 0, paddingLeft: 8 * scale, paddingRight: 8 * scale, borderRadius: radius.control, cursor: 'pointer', backgroundColor: open ? colors.surface3 : 'transparent', hover: { backgroundColor: colors.surface3 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        {icon && <Icon name={icon} color={colors.inkMuted} size={14 * scale} />}
        <text style={{ color: colors.inkMuted, fontFamily: SECONDARY, fontSize: 13 * scale, fontWeight: 500, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{label}</text>
        {caret && <Icon name="chevronDown" color={colors.inkSubtle} size={12 * scale} />}
      </Button>
    </div>
  )
}
