// Shapes the sections of the page share: a raised card, a section's heading, the headline numbers as tiles, and a
// figure under its name.
import type { ReactNode } from 'react'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

export function Card({ children, testId, wide, gap = 14 }: {
  children: ReactNode
  testId?: string
  /** Sits beside others, at least this wide. */
  wide?: number
  gap?: number
}) {
  const { colors, scale } = useLook()
  return (
    <div
      testId={testId}
      style={{
        display: 'flex',
        flexDirection: 'column',
        flexShrink: 0,
        minWidth: 0,
        gap: gap * scale,
        padding: 20 * scale,
        borderRadius: radius.surface,
        backgroundColor: colors.surface1,
        ...(wide ? { flexGrow: 1, flexBasis: wide * scale, minWidth: Math.min(wide * scale, 300) } : {}),
      }}
    >
      {children}
    </div>
  )
}

/** Cards side by side, equal in height. They share the row and shrink, not wrap: a wrapped row is measured by its first line, which left the cards under it drawn over the taller one. */
export function Side({ children }: { children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'stretch', flexShrink: 0, gap: 14, width: '100%' }}>{children}</div>
}

export const Title = ({ children }: { children: string }) => <Text size="base" weight={600}>{children}</Text>

/** A section's heading over its cards, with a word on what it shows. */
export function Heading({ title, hint }: { title: string; hint?: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 2, flexShrink: 0, paddingTop: 6 }}>
      <Text size="lg" weight={600}>{title}</Text>
      {hint && <Text size="xs" tone="muted">{hint}</Text>}
    </div>
  )
}

export const Note = ({ children, testId }: { children: string; testId?: string }) => <Text testId={testId} size="xs" tone="muted">{children}</Text>

/** What the range answers first: the cost and the tokens, large, then the other figures in a quiet grid. Flat on the
 * page, not a card: it is the page's answer, not one panel among many. */
const LEADS = ['Estimated cost', 'Processed tokens']
export function Summary({ rows, note }: { rows: { label: string; value: string }[][]; note?: string }) {
  const { colors, scale } = useLook()
  const all = rows.flat()
  const leads = LEADS.map(label => all.find(figure => figure.label === label)).filter(figure => figure !== undefined)
  const rest = all.filter(figure => !LEADS.includes(figure.label))
  return (
    <div testId="summary" style={{ display: 'flex', flexDirection: 'column', gap: 18 * scale, flexShrink: 0, paddingTop: 4 }}>
      {leads.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 48 * scale }}>
          {leads.map(figure => (
            <div key={figure.label} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
              <Note>{figure.label}</Note>
              <Text size="title" weight={500} second oneLine>{figure.value}</Text>
            </div>
          ))}
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', columnGap: 24 * scale, rowGap: 12 * scale, paddingTop: 14 * scale, borderTopWidth: 1, borderColor: colors.hairline }}>
        {rest.map(figure => (
          <div key={figure.label} style={{ display: 'flex', flexDirection: 'column', gap: 1, flexBasis: 100 * scale, flexGrow: 1, minWidth: 0 }}>
            <Note>{figure.label}</Note>
            <Text weight={500} second oneLine>{figure.value}</Text>
          </div>
        ))}
      </div>
      {note && <Note>{note}</Note>}
    </div>
  )
}

/** Figures in a row, inside a card. */
export function Figures({ figures }: { figures: { label: string; value: string }[] }) {
  const { scale } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 24 * scale }}>
      {figures.map(figure => (
        <div key={figure.label} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
          <Note>{figure.label}</Note>
          <Text size="lg" weight={600} second>{figure.value}</Text>
        </div>
      ))}
    </div>
  )
}
