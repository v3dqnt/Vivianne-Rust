// The card the conversation's own parts sit in (a plan, a question, an approval, another model's review), so they all
// read as one family: a flat card a step above the page, a small tinted mark and a line of words for what it is, what
// is to be decided under it with room around it. Padding follows the window; the gap is one line of the body text.
import type { ReactNode } from 'react'
import { useFit } from '../../ui/code'
import { Appear } from '../../ui/motion'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

/** A colour at a sixth of its strength, for the wash behind a mark. */
export const wash = (hex: string) => (/^#[0-9a-f]{6}$/i.test(hex) ? `${hex}2b` : hex)

export function Panel({ testId, icon, tone, label, aside, arriving, children }: {
  testId?: string
  icon: IconName
  /** The mark's colour: what the card is about. Plain when the card is only informing. */
  tone?: 'warn' | 'good' | 'plain' | 'accent'
  label: string
  /** What stands at the other end of the heading: a status, a count. */
  aside?: ReactNode
  /** It is something the person is being asked, and it comes in as one. */
  arriving?: boolean
  children: ReactNode
}) {
  const { colors } = useLook()
  const { narrow } = useFit()
  const mark = { warn: colors.warning, good: colors.success, accent: colors.accentText, plain: colors.inkMuted }[tone ?? 'plain']
  const card = (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', gap: 12, minWidth: 0, padding: narrow ? 14 : 18, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 10, minWidth: 0 }}>
        <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 24, height: 24, flexShrink: 0, borderRadius: radius.control, backgroundColor: wash(mark) }}>
          <Icon name={icon} color={mark} size={14} />
        </div>
        <Text weight={600}>{label}</Text>
        <div style={{ display: 'flex', flexGrow: 1 }} />
        {aside}
      </div>
      {children}
    </div>
  )
  return arriving ? <Appear as="box" from={6}>{card}</Appear> : card
}
