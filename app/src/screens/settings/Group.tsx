// The pieces every Settings page is built from: a titled card whose rows are split by lines, a field with its name
// over it, and the buttons that finish a card.
import { Children, Fragment, isValidElement, type ReactElement, type ReactNode } from 'react'
import { Text } from '../../ui/text'
import { raised } from '../../ui/raised'
import { radius, useLook } from '../../ui/theme'

/** Every row a card holds, with fragments opened up, so each gets its own line between it and the next. */
function rows(children: ReactNode): ReactNode[] {
  return Children.toArray(children).flatMap(child =>
    isValidElement(child) && child.type === Fragment ? rows((child as ReactElement<{ children?: ReactNode }>).props.children) : child === '' ? [] : [child],
  )
}

/** A raised card: its name and what it is for above it, its rows inside, a line between each. */
export function Group({ title, hint, children }: { title?: string; hint?: string; children: ReactNode }) {
  const { colors, scale, dark } = useLook()
  const lines = rows(children)
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 10 * scale }}>
      {(title || hint) && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, paddingLeft: 2 }}>
          {title && <Text weight={600}>{title}</Text>}
          {hint && <Text size="xs" tone="muted">{hint}</Text>}
        </div>
      )}
      {/* `{a && <X />}` with an empty `a` leaves nothing to draw, and a card with nothing in it is not drawn. */}
      {lines.length > 0 && <div
        style={{
          display: 'flex',
          flexDirection: 'column',
          borderRadius: radius.surface,
          borderWidth: 1,
          borderColor: colors.hairline,
          backgroundColor: colors.surface1,
          boxShadow: raised(dark),
        }}
      >
        {lines.map((line, at) => (
          <div
            // A fragment's rows are keyed `.0`, `.1` by React just like the card's own, so the place is added to keep each apart.
            key={`${at}:${isValidElement(line) && line.key != null ? line.key : ''}`}
            style={{ display: 'flex', flexDirection: 'column', gap: 8 * scale, paddingLeft: 18, paddingRight: 18, paddingTop: 14 * scale, paddingBottom: 14 * scale, borderTopWidth: at === 0 ? 0 : 1, borderColor: colors.hairline }}
          >
            {line}
          </div>
        ))}
      </div>}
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
