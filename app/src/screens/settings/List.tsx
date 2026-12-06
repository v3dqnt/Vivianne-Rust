// The grouped list every redesigned Settings page is built from: a small caption over a rounded list of rows, each row
// a coloured mark, a title with a line under it, and its control at the end.
import { memo, type ReactNode } from 'react'
import { Icon, type IconName } from '../../ui/icon'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'

function SectionView({ title, note, children }: { title: string; note?: string; children: ReactNode }) {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 8 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'baseline', gap: 8, paddingLeft: 16, paddingRight: 16 }}>
        <Text size="xs" tone="subtle" weight={600}>{title.toUpperCase()}</Text>
        {note && <Text size="xs" tone="subtle">{note}</Text>}
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, padding: 4, borderRadius: radius.composer, backgroundColor: colors.surface1 }}>{children}</div>
    </div>
  )
}

/** A small caption over a rounded list: what the list is, then its rows. */
export const Section = memo(SectionView)

function MarkView({ color, icon }: { color: string; icon: IconName }) {
  return (
    <div style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', flexShrink: 0, width: 28, height: 28, borderRadius: 5, backgroundColor: color }}>
      <Icon name={icon} color="#ffffff" size={15} />
    </div>
  )
}

/** A coloured square holding an icon, the way a row starts. */
export const Mark = memo(MarkView)

function ItemView({ mark, icon, color, title, detail, end }: { mark?: ReactNode; icon?: IconName; color?: string; title: string; detail?: string; end?: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 12, flexShrink: 0, minHeight: 52, paddingLeft: 12, paddingRight: 12, paddingTop: 6, paddingBottom: 6 }}>
      {mark ?? (icon && <Mark color={color ?? TINT.grey} icon={icon} />)}
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, gap: 1 }}>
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
  return <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 10, padding: 12 }}>{children}</div>
}

/** What a row with nothing behind it yet says in place of a control. */
export function Soon() {
  const { colors } = useLook()
  return (
    <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 8, paddingRight: 8, height: 22, alignItems: 'center', borderRadius: 4, backgroundColor: colors.surface2 }}>
      <Text size="xs" tone="subtle">Coming soon</Text>
    </div>
  )
}

/** The page's column of lists, evenly apart. */
export function Lists({ children }: { children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 28 }}>{children}</div>
}

/** The few colours marks come in, so pages read as one set. */
export const TINT = { indigo: '#5e6ad2', green: '#3f8f5f', red: '#c2573a', orange: '#d9822b', blue: '#2f7fd1', teal: '#2a9d8f', grey: '#5b6270', pink: '#c2477d' } as const
