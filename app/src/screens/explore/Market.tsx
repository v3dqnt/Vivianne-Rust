// The marketplace's pieces: a project's tile, a card for each project, a wide card for the one shown first, and the
// grid they sit in. Names and summaries are what their owners wrote, drawn as plain text.
import type { ReactNode } from 'react'
import { Button } from '@gpuix/react'
import type { ProjectChip } from '../../bridge'
import { raised } from '../../ui/raised'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

/** A hue that stays the same for the same name, so a project keeps its colours between visits. */
export function hueOf(text: string): number {
  // FNV-1a, then spread by the golden ratio: names that differ in one letter still land far apart on the wheel.
  let hash = 0x811c9dc5
  for (const letter of text) hash = Math.imul(hash ^ letter.charCodeAt(0), 0x01000193)
  return Math.floor(((((hash >>> 0) * 0.618033988749895) % 1) + 1) % 1 * 360)
}

/** A square with the name's first letter on two colours made from it. Light letters on a dark ground, in either mode. */
export function Tile({ name, seed = name, size = 44 }: { name: string; seed?: string; size?: number }) {
  const { scale } = useLook()
  const hue = hueOf(seed)
  const side = size * scale
  return (
    <div
      aria-hidden
      style={{
        display: 'flex',
        alignItems: 'center',
        justifyContent: 'center',
        flexShrink: 0,
        width: side,
        height: side,
        borderRadius: Math.round(side * 0.26),
        background: { type: 'linear-gradient', angle: 135, stops: [{ color: `hsl(${hue}, 48%, 42%)`, position: 0 }, { color: `hsl(${(hue + 40) % 360}, 48%, 22%)`, position: 1 }] },
      }}
    >
      <text style={{ color: '#fffffff0', fontSize: Math.round(side * 0.42), fontWeight: 600 }}>{(name.trim()[0] ?? '?').toUpperCase()}</text>
    </div>
  )
}

/** The short facts about a project, each in its own pill. */
export function Chips({ chips }: { chips: ProjectChip[] }) {
  const { colors } = useLook()
  if (chips.length === 0) return null
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4, flexShrink: 0 }}>
      {chips.map((chip, at) => (
        <div key={at} style={{ display: 'flex', alignItems: 'center', height: 20, paddingLeft: 8, paddingRight: 8, borderRadius: 10, backgroundColor: colors.surface2 }}>
          <Text size="label" tone={chip.warning ? 'danger' : 'muted'}>{chip.text}</Text>
        </div>
      ))}
    </div>
  )
}

/** A raised card that opens something when pressed, and rises a little more under the pointer. */
export function Pressable({ testId, label, onPress, children, grow = true }: { testId: string; label: string; onPress: () => void; children: ReactNode; grow?: boolean }) {
  const { colors, dark } = useLook()
  return (
    <Button
      testId={testId}
      aria-label={label}
      onClick={onPress}
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: 12,
        padding: 16,
        minWidth: 0,
        ...(grow ? { flexGrow: 1, flexBasis: 0 } : {}),
        borderRadius: radius.surface,
        borderWidth: 1,
        borderColor: colors.hairline,
        backgroundColor: colors.surface1,
        boxShadow: raised(dark),
        cursor: 'pointer',
        hover: { backgroundColor: colors.surface2, borderColor: colors.hairlineStrong },
        focusVisible: { outlineWidth: 1, outlineColor: colors.accentText },
      }}
    >
      {children}
    </Button>
  )
}

/** One project in the grid: its tile and name, two lines of what it is, and its facts. */
export function AppCard({ testId, id, name, summary, chips, onOpen, side }: {
  testId: string
  id: string
  name: string
  summary?: string
  chips: ProjectChip[]
  onOpen: () => void
  /** Drawn at the right of the name: a button of its own, or a word. */
  side?: ReactNode
}) {
  const { scale } = useLook()
  return (
    <Pressable testId={testId} label={name} onPress={onOpen}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12 }}>
        <Tile name={name} seed={id} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
          <Text size="base" weight={600} oneLine>{name}</Text>
        </div>
        {side}
      </div>
      {summary !== undefined && (
        // Two lines high whatever is written, so the cards in a row line up.
        <div style={{ display: 'flex', flexDirection: 'column', height: 36 * scale, overflow: 'hidden' }}>
          <Text tone="muted">{summary || 'No description yet.'}</Text>
        </div>
      )}
      <Chips chips={chips} />
    </Pressable>
  )
}

/** The project shown first, wide, on its own colours. */
export function Featured({ id, name, summary, chips, onOpen }: { id: string; name: string; summary: string; chips: ProjectChip[]; onOpen: () => void }) {
  const { colors, dark, scale } = useLook()
  const hue = hueOf(id)
  return (
    <Button
      testId={`featured-${id}`}
      aria-label={name}
      onClick={onOpen}
      style={{
        display: 'flex',
        flexDirection: 'row',
        alignItems: 'center',
        gap: 20,
        flexShrink: 0,
        minHeight: 148 * scale,
        padding: 24,
        borderRadius: radius.surface,
        borderWidth: 1,
        borderColor: colors.hairline,
        boxShadow: raised(dark),
        cursor: 'pointer',
        // Always dark under its light words, in either mode.
        background: { type: 'linear-gradient', angle: 120, stops: [{ color: `hsl(${hue}, 42%, 26%)`, position: 0 }, { color: `hsl(${(hue + 30) % 360}, 30%, 12%)`, position: 1 }] },
        hover: { borderColor: colors.hairlineStrong },
        focusVisible: { outlineWidth: 1, outlineColor: colors.accentText },
      }}
    >
      <Tile name={name} seed={id} size={84} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 6 }}>
        <text style={{ color: '#fffffff2', fontSize: 22 * scale, fontWeight: 600 }}>{name}</text>
        <div style={{ display: 'flex', flexDirection: 'column', maxWidth: 560 }}>
          <text style={{ color: '#ffffffb8', fontSize: 14 * scale }}>{summary || 'No description yet.'}</text>
        </div>
        {chips.length > 0 && <text style={{ color: '#ffffff99', fontSize: 12 * scale }}>{chips.map(chip => chip.text).join(', ')}</text>}
      </div>
      <div style={{ display: 'flex', alignItems: 'center', height: 32, paddingLeft: 16, paddingRight: 16, borderRadius: 16, backgroundColor: '#fffffff0', flexShrink: 0 }}>
        <text style={{ color: '#141415', fontSize: 13 * scale, fontWeight: 600 }}>View</text>
      </div>
    </Button>
  )
}

/** Cards in rows of `columns`. A short last row keeps the same card width, with room left at its end. */
export function Grid({ children, columns = 3 }: { children: ReactNode[]; columns?: number }) {
  const rows: ReactNode[][] = []
  for (let at = 0; at < children.length; at += columns) rows.push(children.slice(at, at + columns))
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 12, flexShrink: 0 }}>
      {rows.map((row, at) => (
        <div key={at} style={{ display: 'flex', flexDirection: 'row', alignItems: 'stretch', gap: 12 }}>
          {row}
          {Array.from({ length: columns - row.length }, (_, gap) => <div key={`room-${gap}`} style={{ display: 'flex', flexGrow: 1, flexBasis: 0 }} />)}
        </div>
      ))}
    </div>
  )
}
