// The marketplace's pieces: a project's tile, a card for each project, a wide card for the one shown first, and the
// grid they sit in. Names and summaries are what their owners wrote, drawn as plain text. Flat surfaces only: no
// gradients, no edges (DESIGN.md).
import type { ReactNode } from 'react'
import { Button } from '@gpuix/react'
import type { ProjectChip } from '../../bridge'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

/** A hue that stays the same for the same name, so a project keeps its colour between visits. */
export function hueOf(text: string): number {
  // FNV-1a, then spread by the golden ratio: names that differ in one letter still land far apart on the wheel.
  let hash = 0x811c9dc5
  for (const letter of text) hash = Math.imul(hash ^ letter.charCodeAt(0), 0x01000193)
  return Math.floor(((((hash >>> 0) * 0.618033988749895) % 1) + 1) % 1 * 360)
}

/** A square with the name's first letter on one muted colour made from it. Light letters on a dark ground, in either mode. */
export function Tile({ name, seed = name, size = 32 }: { name: string; seed?: string; size?: number }) {
  const { scale } = useLook()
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
        borderRadius: size >= 48 ? radius.surface : radius.control,
        backgroundColor: `hsl(${hueOf(seed)}, 28%, 30%)`,
      }}
    >
      <text style={{ color: '#ffffffe6', fontSize: Math.round(side * 0.42), fontWeight: 500 }}>{(name.trim()[0] ?? '?').toUpperCase()}</text>
    </div>
  )
}

/** The short facts about a project, each a badge. */
export function Chips({ chips }: { chips: ProjectChip[] }) {
  const { colors } = useLook()
  if (chips.length === 0) return null
  return (
    <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', gap: 4, flexShrink: 0 }}>
      {chips.map((chip, at) => (
        <div key={at} style={{ display: 'flex', alignItems: 'center', height: 20, paddingLeft: 8, paddingRight: 8, borderRadius: 999, backgroundColor: colors.surface2 }}>
          <Text size="label" tone={chip.warning ? 'danger' : 'muted'}>{chip.text}</Text>
        </div>
      ))}
    </div>
  )
}

/** A card that opens something when pressed, a step lighter under the pointer. */
export function Pressable({ testId, label, onPress, children, grow = true, padding = 12 }: { testId: string; label: string; onPress: () => void; children: ReactNode; grow?: boolean; padding?: number }) {
  const { colors } = useLook()
  return (
    <Button
      testId={testId}
      aria-label={label}
      onClick={onPress}
      style={{
        display: 'flex',
        flexDirection: 'column',
        gap: 10,
        padding,
        minWidth: 0,
        ...(grow ? { flexGrow: 1, flexBasis: 0 } : { flexShrink: 0 }),
        borderRadius: radius.surface,
        backgroundColor: colors.surface1,
        cursor: 'pointer',
        hover: { backgroundColor: colors.surface2 },
        active: { backgroundColor: colors.surface3 },
        focusVisible: { outlineWidth: 2, outlineColor: colors.accentText },
      }}
    >
      {children}
    </Button>
  )
}

/** A band of the project's own colour across the top of its card, with its tile sitting on it. Flat, never a gradient. */
function Cover({ id, name, height, tile }: { id: string; name: string; height: number; tile: number }) {
  const { scale } = useLook()
  const hue = hueOf(id)
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'end', flexShrink: 0, height: height * scale, paddingLeft: 14, paddingBottom: 12, borderTopLeftRadius: radius.surface, borderTopRightRadius: radius.surface, backgroundColor: `hsl(${hue}, 26%, 19%)` }}>
      <Tile name={name} seed={id} size={tile} />
    </div>
  )
}

/** A card that opens a project: its cover, then the words. Padding sits below the cover so the band runs edge to edge. */
function ProjectCardButton({ testId, label, onPress, grow = true, children }: { testId: string; label: string; onPress: () => void; grow?: boolean; children: ReactNode }) {
  const { colors } = useLook()
  return (
    <Button
      testId={testId}
      aria-label={label}
      onClick={onPress}
      style={{
        display: 'flex',
        flexDirection: 'column',
        minWidth: 0,
        ...(grow ? { flexGrow: 1, flexBasis: 0 } : { flexShrink: 0 }),
        borderRadius: radius.surface,
        backgroundColor: colors.surface1,
        cursor: 'pointer',
        hover: { backgroundColor: colors.surface2 },
        active: { backgroundColor: colors.surface3 },
        focusVisible: { outlineWidth: 2, outlineColor: colors.accentText },
      }}
    >
      {children}
    </Button>
  )
}

/** One project in the grid: its cover and tile, its name, two lines of what it is, and its facts. */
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
    <ProjectCardButton testId={testId} label={name} onPress={onOpen}>
      <Cover id={id} name={name} height={76} tile={36} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, gap: 8, padding: 14, paddingTop: 12 }}>
        <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
            <Text size="base" weight={600} oneLine>{name}</Text>
          </div>
          {side}
        </div>
        {summary !== undefined && (
          // Two lines high whatever is written, so the cards in a row line up.
          <div style={{ display: 'flex', flexDirection: 'column', height: 38 * scale, overflow: 'hidden' }}>
            <Text tone={summary ? 'muted' : 'subtle'}>{summary || 'No description yet.'}</Text>
          </div>
        )}
        <div style={{ display: 'flex', flexGrow: 1 }} />
        <Chips chips={chips} />
      </div>
    </ProjectCardButton>
  )
}

/** The project shown first: a band of its own colour across the page, the whole of it pressed to open. */
export function Featured({ id, name, summary, chips, onOpen }: { id: string; name: string; summary: string; chips: ProjectChip[]; onOpen: () => void }) {
  const { colors, scale, dark } = useLook()
  const hue = hueOf(id)
  return (
    <Button
      testId={`featured-${id}`}
      aria-label={name}
      onClick={onOpen}
      style={{
        display: 'flex',
        flexDirection: 'row',
        alignItems: 'end',
        flexShrink: 0,
        gap: 20,
        height: 208 * scale,
        padding: 24,
        borderRadius: radius.composer,
        backgroundColor: dark ? `hsl(${hue}, 30%, 18%)` : `hsl(${hue}, 45%, 91%)`,
        cursor: 'pointer',
        hover: { backgroundColor: dark ? `hsl(${hue}, 30%, 21%)` : `hsl(${hue}, 45%, 88%)` },
        focusVisible: { outlineWidth: 2, outlineColor: colors.accentText },
      }}
    >
      <Tile name={name} seed={id} size={72} />
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 6 }}>
        <Text size="title" weight={600} oneLine>{name}</Text>
        <Text size="base" tone={summary ? 'muted' : 'subtle'} oneLine>{summary || 'No description yet.'}</Text>
        <Chips chips={chips} />
      </div>
      {/* Drawn, not a button of its own: the band is what is pressed. */}
      <div style={{ display: 'flex', alignItems: 'center', flexShrink: 0, height: 28 * scale, paddingLeft: 12, paddingRight: 12, borderRadius: radius.control, backgroundColor: colors.primary }}>
        <text style={{ color: colors.onPrimary, fontSize: 13.5 * scale }}>Open</text>
      </div>
    </Button>
  )
}

/** Cards in rows of `columns`. A short last row keeps the same card width, with room left at its end. */
export function Grid({ children, columns = 3 }: { children: ReactNode[]; columns?: number }) {
  return <div style={{ display: 'flex', flexDirection: 'column', gap: 12, flexShrink: 0 }}>{rowsOf(children, columns)}</div>
}

/** The rows of a grid, each its own element in a fragment, for a page that draws only the rows in view: a plain function, so the page can open the fragment. */
export function rowsOf(children: ReactNode[], columns = 3) {
  const rows: ReactNode[][] = []
  for (let at = 0; at < children.length; at += columns) rows.push(children.slice(at, at + columns))
  return (
    <>
      {rows.map((row, at) => (
        <div key={at} style={{ display: 'flex', flexDirection: 'row', alignItems: 'stretch', gap: 12 }}>
          {row}
          {Array.from({ length: columns - row.length }, (_, gap) => <div key={`room-${gap}`} style={{ display: 'flex', flexGrow: 1, flexBasis: 0 }} />)}
        </div>
      ))}
    </>
  )
}
