// Shapes the sections of the page share: a raised card, a section's heading, the headline numbers as tiles, and a
// figure under its name.
import type { ReactNode } from 'react'
import { raised } from '../../ui/raised'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

export function Card({ children, testId, wide, gap = 14 }: {
  children: ReactNode
  testId?: string
  /** Sits beside others, at least this wide. */
  wide?: number
  gap?: number
}) {
  const { colors, scale, dark } = useLook()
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
        borderWidth: 1,
        borderColor: colors.hairline,
        backgroundColor: colors.surface1,
        boxShadow: raised(dark),
        ...(wide ? { flexGrow: 1, flexBasis: wide * scale, minWidth: Math.min(wide * scale, 300) } : {}),
      }}
    >
      {children}
    </div>
  )
}

/** Cards side by side, wrapping onto a new line when the window is narrow. */
export function Side({ children }: { children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'stretch', flexShrink: 0, gap: 14 }}>{children}</div>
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

/** The range's headline numbers, each in a tile of its own: the name small above, the number large. */
export function Stats({ figures }: { figures: { label: string; value: string }[] }) {
  return (
    <Side>
      {figures.map(figure => (
        <Card key={figure.label} wide={150} gap={6}>
          <Note>{figure.label}</Note>
          <Text size="title" weight={600} mono oneLine>{figure.value}</Text>
        </Card>
      ))}
    </Side>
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
          <Text size="lg" weight={600} mono>{figure.value}</Text>
        </div>
      ))}
    </div>
  )
}
