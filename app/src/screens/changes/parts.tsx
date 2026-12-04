// The pieces the Timeline's lists are made of.
import type { ReactNode } from 'react'
import { Row } from '../../ui/button'
import { Icon } from '../../ui/icon'
import { Clipped, Text } from '../../ui/text'
import { useLook } from '../../ui/theme'

export function Mark({ mark }: { mark: string }) {
  const { colors, scale } = useLook()
  const color = mark === 'A' ? colors.success : mark === 'D' || mark === 'U' ? colors.danger : colors.accentText
  return <text style={{ color, fontSize: 12 * scale, fontWeight: 600, width: 12, flexShrink: 0 }}>{mark}</text>
}

export function Counts({ added, removed }: { added: number | null; removed: number | null }) {
  const { colors, scale } = useLook()
  const size = 11 * scale
  return (
    <div style={{ display: 'flex', flexDirection: 'row', gap: 5, flexShrink: 0 }}>
      {added !== null && <text style={{ color: colors.success, fontSize: size }}>{`+${added}`}</text>}
      {removed !== null && <text style={{ color: colors.danger, fontSize: size }}>{`-${removed}`}</text>}
    </div>
  )
}

export function FileRow({ testId, mark, path, selected, onPress, note, added = null, removed = null, end, indent = 0 }: {
  testId: string
  mark: string
  path: string
  selected: boolean
  onPress: () => void
  note?: string
  added?: number | null
  removed?: number | null
  end?: ReactNode
  indent?: number
}) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', paddingLeft: indent }}>
      <Row testId={testId} label={`${mark} ${path}`} selected={selected} onPress={onPress} end={end}>
        <Mark mark={mark} />
        <div style={{ display: 'flex', flexGrow: 1, minWidth: 0 }}>
          <Clipped>{path}</Clipped>
        </div>
        {note && <Text size="xs" tone="subtle">{note}</Text>}
        <Counts added={added} removed={removed} />
      </Row>
    </div>
  )
}

/** A row that opens and closes, with a title and a line under it. */
export function Head({ testId, open, title, under, quiet, onPress, children }: {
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
  )
}
