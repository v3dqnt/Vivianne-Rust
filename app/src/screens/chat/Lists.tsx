// A list, drawn by hand so its marks can be designed: a small filled dot for a bullet (a ring one level in, a square
// two in), the number in the second typeface for an ordered list, a box for a task. The marks hang in a column of their
// own, so a line that wraps comes back under the words and never under the mark.
import { Icon } from '../../ui/icon'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Inline, useMarkdownLook } from './Inline'
import { listOf, type Item } from './listing'

/** How far each level goes in, and how wide the column of marks is, before scaling. */
const STEP = 22
const MARK = 22

function Mark({ item, line }: { item: Item; line: number }) {
  const { colors } = useLook()
  const box = { display: 'flex', alignItems: 'center', justifyContent: 'center', width: MARK, height: line, flexShrink: 0 } as const
  if (item.done !== null) {
    return (
      <div style={box}>
        <div testId={item.done ? 'task-done' : 'task-open'} style={{ display: 'flex', alignItems: 'center', justifyContent: 'center', width: 16, height: 16, borderRadius: 5, backgroundColor: item.done ? colors.accentText : 'transparent', borderWidth: item.done ? 0 : 1.5, borderColor: colors.inkSubtle }}>
          {item.done && <Icon name="check" color={colors.canvas} size={11} />}
        </div>
      </div>
    )
  }
  if (item.number !== null) {
    return (
      <div style={{ ...box, justifyContent: 'start' }}>
        <Text weight={600} tone="muted">{`${item.number}.`}</Text>
      </div>
    )
  }
  const level = item.depth % 3
  return (
    <div style={box}>
      {level === 0 && <div style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: colors.accentText }} />}
      {level === 1 && <div style={{ width: 6, height: 6, borderRadius: 3, borderWidth: 1.5, borderColor: colors.accentText }} />}
      {level === 2 && <div style={{ width: 5, height: 5, borderRadius: 1.5, backgroundColor: colors.inkSubtle }} />}
    </div>
  )
}

export function List({ source }: { source: string }) {
  const { metrics } = useMarkdownLook()
  const items = listOf(source)
  const line = metrics.mdLineHeight ?? 24
  const gap = Math.max(4, Math.round(line * 0.28))
  return (
    <div role="list" style={{ display: 'flex', flexDirection: 'column', gap, minWidth: 0 }}>
      {items.map((item, at) => (
        <div key={at} role="listitem" style={{ display: 'flex', flexDirection: 'row', alignItems: 'start', gap: 4, minWidth: 0, paddingLeft: item.depth * STEP }}>
          <Mark item={item} line={line} />
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0 }}>
            <Inline text={item.text} />
          </div>
        </div>
      ))}
    </div>
  )
}
