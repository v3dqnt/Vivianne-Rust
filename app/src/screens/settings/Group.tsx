// The pieces every Settings page is built from: a card headed by its title, a field with its name
// over it, and the buttons that finish a card.
import { Children, createContext, Fragment, isValidElement, useContext, type ReactElement, type ReactNode } from 'react'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

/** Whether the page lays its cards out as a grid of tiles (a wide window) and not as one column. */
export const Bento = createContext(false)

/** Two equal columns: each tile takes just under half the row, and the gap between them is the rest. */
export const TILE = '49.3%'

/** Every row a card holds, with fragments opened up, so each gets its own room. */
function rows(children: ReactNode): ReactNode[] {
  return Children.toArray(children).flatMap(child =>
    isValidElement(child) && child.type === Fragment ? rows((child as ReactElement<{ children?: ReactNode }>).props.children) : child === '' ? [] : [child],
  )
}

/** A flat card: its name and what it is for at its head, its rows under them, one even gap apart. */
export function Group({ title, hint, wide, children }: { title?: string; hint?: string; wide?: boolean; children: ReactNode }) {
  const look = useLook()
  const { scale, colors } = look
  const lines = rows(children)
  const tile = useContext(Bento) ? { width: wide ? '100%' : TILE, minWidth: 0 } : {}
  const head = (title || hint) && (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
      {title && <Text size="xs" tone="subtle" weight={500}>{title}</Text>}
      {hint && <Text size="xs" tone="subtle">{hint}</Text>}
    </div>
  )
  // `{a && <X />}` with an empty `a` leaves nothing to draw, and a card with nothing in it is not drawn.
  if (lines.length === 0) return head ? <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, paddingLeft: 20 * scale }}>{head}</div> : null
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, ...tile, gap: 8 * scale }}>
      {head}
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 12 * scale, padding: 14 * scale, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
      {lines.map((line, at) => (
        <div
          // A fragment's rows are keyed `.0`, `.1` by React just like the card's own, so the place is added to keep each apart.
          key={`${at}:${isValidElement(line) && line.key != null ? line.key : ''}`}
          style={{ display: 'flex', flexDirection: 'column', gap: 8 * scale }}
        >
          {line}
        </div>
      ))}
      </div>
    </div>
  )
}

/** A field, or any control, with its name over it and an optional word on what to put there. */
export function Labeled({ label, hint, children }: { label: string; hint?: string; children: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', gap: 6, flexShrink: 0 }}>
      <Text size="xs" tone="muted" weight={500}>{label}</Text>
      {children}
      {hint && <Text size="xs" tone="subtle">{hint}</Text>}
    </div>
  )
}

/** Several fields kept in one row of a card, so a form reads as one thing and not as a list of lines. */
export function Stack({ children }: { children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'column', gap: 14, flexShrink: 0 }}>{children}</div>
}

/** The buttons that finish a card, at its right edge. `start` puts them on the left, for a row of tools. */
export function Actions({ children, start }: { children: ReactNode; start?: boolean }) {
  return <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', justifyContent: start ? 'start' : 'end', gap: 8 }}>{children}</div>
}

/** What a card says when it has nothing in it yet. */
export function Empty({ children }: { children: string }) {
  return <Text tone="subtle">{children}</Text>
}
