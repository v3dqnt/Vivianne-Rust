// The pieces every Settings page is built from: a card headed by its title, a field with its name
// over it, and the buttons that finish a card.
import { Children, createContext, Fragment, isValidElement, useContext, type ReactElement, type ReactNode } from 'react'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

/** Whether the page has room to set each card's name and purpose beside it, and not over it. */
export const Split = createContext(false)

/** Room to leave under each top-level block, where the page is a virtual list (which has no gap of its own). */
export const ListGap = createContext(0)

/** How wide that column of names is, before scaling. */
const HEAD = 200

/** Every row a card holds, with fragments opened up, so each gets its own room. */
function rows(children: ReactNode): ReactNode[] {
  return Children.toArray(children).flatMap(child =>
    isValidElement(child) && child.type === Fragment ? rows((child as ReactElement<{ children?: ReactNode }>).props.children) : child === '' ? [] : [child],
  )
}

/** A card's name and what it is for, beside it where there is room and over it where there is not. */
export function Headed({ title, hint, children }: { title?: string; hint?: string; children: ReactNode }) {
  const { scale } = useLook()
  const split = useContext(Split)
  const under = useContext(ListGap)
  const head = (title || hint) && (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 4 }}>
      {title && <Text size="base" weight={500}>{title}</Text>}
      {hint && <Text size="xs" tone="subtle">{hint}</Text>}
    </div>
  )
  return (
    <div style={{ display: 'flex', flexDirection: split ? 'row' : 'column', alignItems: split ? 'start' : undefined, flexShrink: 0, width: '100%', paddingBottom: under, gap: (split ? 24 : 10) * scale }}>
      {/* With no name the column is still kept, so every card starts on the same edge. */}
      {split ? <div style={{ display: 'flex', flexDirection: 'column', width: HEAD * scale, flexShrink: 0, paddingTop: 12 * scale }}>{head}</div> : head}
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, ...(split ? { flexGrow: 1, flexBasis: 0, minWidth: 0 } : {}) }}>{children}</div>
    </div>
  )
}

/** A flat card under one column, its rows one even gap apart. */
export function Group({ title, hint, children }: { title?: string; hint?: string; children: ReactNode }) {
  const { scale, colors } = useLook()
  const lines = rows(children)
  const under = useContext(ListGap)
  // `{a && <X />}` with an empty `a` leaves nothing to draw, and a card with nothing in it is not drawn.
  if (lines.length === 0) {
    if (!title && !hint) return null
    return (
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 4, paddingBottom: under }}>
        {title && <Text size="base" weight={500}>{title}</Text>}
        {hint && <Text size="xs" tone="subtle">{hint}</Text>}
      </div>
    )
  }
  return (
    <Headed title={title} hint={hint}>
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
    </Headed>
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
