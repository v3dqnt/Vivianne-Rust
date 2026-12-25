// The pieces the Timeline's lists are made of.
import { useState, type ReactNode } from 'react'
import { Row } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Clipped, Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'

export function Mark({ mark }: { mark: string }) {
  const { colors, scale } = useLook()
  const color = mark === 'A' ? colors.success : mark === 'D' || mark === 'U' ? colors.danger : colors.accentText
  return <text style={{ color, fontSize: TYPE.label * scale, fontWeight: 500, width: 12, flexShrink: 0 }}>{mark}</text>
}

export function Counts({ added, removed }: { added: number | null; removed: number | null }) {
  const { colors, scale } = useLook()
  const size = TYPE.label * scale
  return (
    <div style={{ display: 'flex', flexDirection: 'row', gap: 5, flexShrink: 0 }}>
      {added !== null && <text style={{ color: colors.success, fontSize: size }}>{`+${added}`}</text>}
      {removed !== null && <text style={{ color: colors.danger, fontSize: size }}>{`-${removed}`}</text>}
    </div>
  )
}

/** One line of the Timeline's list. The list lays its children out one by one, so each says its own width and edges. */
export function Item({ indent = 0, children }: { indent?: number; children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingLeft: 8 + indent, paddingRight: 8, paddingBottom: 1 }}>{children}</div>
}

export function FileRow({ testId, mark, path, selected, onPress, note, added = null, removed = null, lead, end, indent = 0 }: {
  testId: string
  mark: string
  path: string
  selected: boolean
  onPress: () => void
  note?: string
  added?: number | null
  removed?: number | null
  /** A tick box before the row, outside the part that is pressed. */
  lead?: ReactNode
  end?: ReactNode
  indent?: number
}) {
  // A row's moves show under the pointer, on the picked row, and while the keyboard is on the row or on one of them.
  // Faded rather than hidden, so Tab still reaches them.
  const [over, setOver] = useState(false)
  const [focused, setFocused] = useState(false)
  const shown = over || focused || selected
  return (
    <Item indent={indent}>
      <div onMouseEnter={() => setOver(true)} onMouseLeave={() => setOver(false)} style={{ display: 'flex', flexDirection: 'column' }}>
      <Row testId={testId} label={`${mark} ${path}`} selected={selected} onPress={onPress} start={lead} onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} end={end && <div onFocus={() => setFocused(true)} onBlur={() => setFocused(false)} style={{ display: 'flex', opacity: shown ? 1 : 0 }}>{end}</div>}>
        <Mark mark={mark} />
        <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
          <Clipped>{path}</Clipped>
        </div>
        {note && <Text size="xs" tone="subtle">{note}</Text>}
        <Counts added={added} removed={removed} />
      </Row>
      </div>
    </Item>
  )
}

/** A row that opens and closes, with a title and a line under it. */
export function Head({ testId, open, title, under, quiet, onPress, children, indent }: {
  indent?: number
  testId: string
  open: boolean
  title: string
  under: string
  quiet?: boolean
  onPress: () => void
  children?: ReactNode
}) {
  const { colors } = useLook()
  return (
    <Item indent={indent}>
    <Row testId={testId} label={`${title}, ${under}`} onPress={onPress}>
      <div style={{ display: 'flex', flexShrink: 0, opacity: open ? 1 : 0.5 }}>
        <Icon name="chevronDown" color={colors.inkSubtle} size={13} />
      </div>
      <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 4, paddingBottom: 4 }}>
        <Clipped weight={500} tone={quiet ? 'muted' : 'ink'}>{title}</Clipped>
        <Text size="xs" tone="subtle" oneLine>{under}</Text>
      </div>
      {children}
    </Row>
    </Item>
  )
}
