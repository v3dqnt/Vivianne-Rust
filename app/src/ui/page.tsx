// The shapes pages are made of: a scrolling page, a section, a setting's line, and how an action went.
import { Children, Fragment, isValidElement, type ReactElement, type ReactNode } from 'react'
import type { Resource } from './resource'
import { Text } from './text'
import { radius, useLook } from './theme'
import { fill } from './layout'
import { span as spanOf, useGrid } from './grid'

/**
 * A column that scrolls, on the layout grid: `span` desktop columns wide at most (all of them when unset), the grid's
 * margin around it and its gutter between blocks. A side panel, which is narrower than any grid, passes its own
 * `padding` and `gap`. `id` starts it at the top again when it changes.
 */
/** The blocks a page holds, fragments opened up, so each is drawn only while in view. */
function blocksOf(children: ReactNode): ReactNode[] {
  return Children.toArray(children).flatMap(child =>
    isValidElement(child) && child.type === Fragment ? blocksOf((child as ReactElement<{ children?: ReactNode }>).props.children) : child === '' || child === false ? [] : [child],
  )
}

export function Scroll({ children, id, span, padding, gap }: { children: ReactNode; id?: string; span?: number; padding?: number; gap?: number }) {
  const { colors } = useLook()
  const grid = useGrid()
  const width = span === undefined ? undefined : spanOf(span)
  padding ??= grid.margin
  gap ??= grid.gutter
  // A virtual list draws only the blocks in view, so a long page costs what a screenful does. It has no gap of its own:
  // each block carries the space under it, and the column's width, centring and padding sit on the list itself.
  const blocks = blocksOf(children)
  return (
    <div key={id} style={{ display: 'flex', flexDirection: 'column', ...fill, alignItems: 'center' }}>
      <virtual-list estimatedItemHeight={120} style={{ width: '100%', maxWidth: width, ...fill, padding, scrollbarColor: colors.hairlineStrong }}>
        {blocks.map((block, at) => (
          <div key={at} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', paddingBottom: at < blocks.length - 1 ? gap : 0 }}>
            <Fragment>{block}</Fragment>
          </div>
        ))}
      </virtual-list>
    </div>
  )
}

/** A card headed by its title. */
export function Section({ title, hint, children }: { title?: string; hint?: string; children: ReactNode }) {
  const look = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 16, padding: 24, borderRadius: radius.surface, backgroundColor: look.colors.surface1 }}>
      {(title || hint) && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          {title && <Text size="base" weight={600}>{title}</Text>}
          {hint && <Text size="xs" tone="subtle">{hint}</Text>}
        </div>
      )}
      {children}
    </div>
  )
}

/** A name and what it means on the left, its controls on the right. */
export function Line({ label, hint, children }: { label: string; hint?: string; children?: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexShrink: 0 }}>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 2 }}>
        <Text>{label}</Text>
        {hint && <Text size="xs" tone="subtle">{hint}</Text>}
      </div>
      {children && <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'end', flexWrap: 'wrap', flexShrink: 0, maxWidth: '60%', gap: 4 }}>{children}</div>}
    </div>
  )
}

/** What is running, what the last action answered, and what went wrong. */
export function Standing({ of }: { of: Resource<unknown> }) {
  if (!of.busy && !of.said && !of.problem) return null
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 4 }}>
      {of.busy && <Text size="xs" tone="subtle">{`${of.busy}…`}</Text>}
      {of.said && <Text testId="said" tone="muted">{of.said}</Text>}
      {of.problem && <Text testId="problem" tone="danger">{of.problem}</Text>}
    </div>
  )
}

/** The page's content once read; until then the wait, or why there is nothing. */
export function Read<T>({ of, inset, children }: { of: Resource<T>; /** In a list: its words start level with the words in the rows. */ inset?: boolean; children: (data: T) => ReactNode }) {
  const level = (words: ReactNode) => (inset ? <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: 8, paddingRight: 8 }}>{words}</div> : words)
  return (
    <>
      {level(<Standing of={of} />)}
      {of.data !== undefined ? children(of.data) : !of.problem && level(<Text tone="subtle">Reading…</Text>)}
    </>
  )
}
