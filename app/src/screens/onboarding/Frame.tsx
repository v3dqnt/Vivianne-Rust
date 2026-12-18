// The card each step sits in: how far along, what this step is, its body, and the buttons that move on.
import type { ReactNode } from 'react'
import { PressButton } from '../../ui/button'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

export function Frame({ at, of, title, lead, children, back, skip, next, nextLabel, nextDisabled }: {
  /** This step, from 0, of `of`. */
  at: number
  of: number
  title: string
  lead: string
  children: ReactNode
  back?: () => void
  /** Leaves this step as it is. */
  skip?: { label: string; go: () => void }
  next: () => void
  nextLabel: string
  nextDisabled?: boolean
}) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', alignItems: 'center', justifyContent: 'center', flexGrow: 1, minHeight: 0, padding: 24 }}>
      <div testId={`step-${at}`} style={{ display: 'flex', flexDirection: 'column', gap: 18, width: '100%', maxWidth: 680, padding: 28, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
        <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
          {Array.from({ length: of }, (_, index) => (
            <div key={index} style={{ display: 'flex', flexGrow: 1, height: 3, borderRadius: 2, backgroundColor: index <= at ? colors.accentText : colors.hairline }} />
          ))}
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 6 }}>
          <Text size="title" weight={600}>{title}</Text>
          <Text tone="muted">{lead}</Text>
        </div>
        <div style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>{children}</div>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          {back && <PressButton testId="back" kind="quiet" onPress={back}>Back</PressButton>}
          <div style={{ display: 'flex', flexGrow: 1 }} />
          {skip && <PressButton testId="skip" kind="quiet" onPress={skip.go}>{skip.label}</PressButton>}
          <PressButton testId="next" kind="primary" onPress={nextDisabled ? () => {} : next}>{nextLabel}</PressButton>
        </div>
      </div>
    </div>
  )
}
