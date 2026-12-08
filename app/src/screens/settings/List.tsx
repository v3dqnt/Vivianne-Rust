// The grouped list every redesigned Settings page is built from: a small caption over a rounded list of rows, each row
// a coloured mark, a title with a line under it, and its control at the end.
import { Children, Fragment, isValidElement, memo, type ReactElement, type ReactNode } from 'react'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

/** Every row a list holds, fragments opened up, so a rule can go between each. */
function joined(children: ReactNode): ReactNode[] {
  return Children.toArray(children).flatMap(child =>
    isValidElement(child) && child.type === Fragment ? joined((child as ReactElement<{ children?: ReactNode }>).props.children) : child === '' ? [] : [child],
  )
}

function SectionView({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 8 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline', gap: 8, paddingLeft: 10, paddingRight: 10 }}>
        <Text size="xs" tone="subtle" weight={500}>{title}</Text>
        {note && <Text size="xs" tone="subtle">{note}</Text>}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, borderRadius: radius.surface, backgroundColor: colors.surface1 }}>
        {joined(children).map((row, at) => (
          <Fragment key={at}>
            {at > 0 && <div style={{ height: 1, flexShrink: 0, marginLeft: 14, marginRight: 14, backgroundColor: colors.hairline }} />}
            {row}
          </Fragment>
        ))}
      </div>
    </div>
  )
}

/** A small caption over a rounded list: what the list is, then its rows. */
export const Section = memo(SectionView)

function MarkView({ icon }: { color?: string; icon: IconName }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: 22, height: 22 }}>
      <Icon name={icon} color={colors.inkSubtle} size={16} />
    </div>
  )
}

/** A coloured square holding an icon, the way a row starts. */
export const Mark = memo(MarkView)

function ItemView({ mark, icon, color, title, detail, end }: { mark?: ReactNode; icon?: IconName; color?: string; title: string; detail?: string; end?: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexShrink: 0, minHeight: 42, paddingLeft: 14, paddingRight: 14, paddingTop: 8, paddingBottom: 8 }}>
      {mark ?? (icon && <Mark color={color ?? TINT.grey} icon={icon} />)}
      {/* A basis of 0: the row gives the words what its mark and control leave, without measuring them first. */}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0, gap: 1 }}>
        <Text>{title}</Text>
        {detail && <Text size="xs" tone="subtle">{detail}</Text>}
      </div>
      {end && <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', justifyContent: 'end', flexWrap: 'wrap', flexShrink: 0, maxWidth: '60%', gap: 6 }}>{end}</div>}
    </div>
  )
}

/** One row: its mark, its title and the line under it, and its control at the end. */
export const Item = memo(ItemView)

/** Room inside a list for what is not a row: a form, a search, a note. */
export function Pad({ children }: { children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 10, padding: 14 }}>{children}</div>
}

/** What a row with nothing behind it yet says in place of a control. */
export function Soon() {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 8, paddingRight: 8, height: 22, alignItems: 'center', borderRadius: 5, backgroundColor: colors.surface2 }}>
      <Text size="xs" tone="subtle">Coming soon</Text>
    </div>
  )
}

/** The page's column of lists, evenly apart. */
export function Lists({ children }: { children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 32 }}>{children}</div>
}

/** The few colours marks come in, so pages read as one set. */
export const TINT = { indigo: '#5e6ad2', green: '#3f8f5f', red: '#c2573a', orange: '#d9822b', blue: '#2f7fd1', teal: '#2a9d8f', grey: '#5b6270', pink: '#c2477d' } as const
