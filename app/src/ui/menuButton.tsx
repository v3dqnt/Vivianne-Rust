// The button that opens a list of choices: its words, a mark that it opens, and what it is for under the pointer.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import { Icon } from './icon'
import { Tip } from './text'
import { radius, useLook } from './theme'

export function MenuButton({ testId, label, tip, open, press, caret = true }: {
  testId: string
  label: string
  tip?: string
  open: boolean
  press: () => void
  caret?: boolean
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
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 4, height: 28, minWidth: 0, paddingLeft: 8, paddingRight: 8, borderRadius: radius.control, cursor: 'pointer', backgroundColor: open ? colors.surface2 : 'transparent', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 1, outlineColor: colors.accentText } }}
      >
        <text style={{ color: colors.inkMuted, fontSize: 12 * scale, whiteSpace: 'nowrap', textOverflow: 'ellipsis', overflow: 'hidden', minWidth: 0 }}>{label}</text>
        {caret && <Icon name="chevronDown" color={colors.inkMuted} size={11} />}
      </Button>
    </div>
  )
}
