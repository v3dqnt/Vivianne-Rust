// A run of tool calls and reasoning as one card: a line saying what was done, opening to a row for each. It is open while
// it is the newest thing in the thread, and shut once the thread has moved on.
import { Button } from '@gpuix/react'
import type { Item } from '../../bridge'
import { Icon } from '../../ui/icon'
import { paper, raised } from '../../ui/raised'
import { Spinner } from '../../ui/spinner'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { summary } from './clusters'
import { Thought } from './Thought'
import { Tool } from './Tool'
import type { ThreadStore } from './store'

export function Cluster({ indices, items, newest, live, flipped, store }: {
  indices: number[]
  items: Item[]
  /** Nothing follows it in the thread. */
  newest: boolean
  /** The run is still going and this is where it is. */
  live: boolean
  flipped: string[]
  store: ThreadStore
}) {
  const look = useLook()
  const { colors, dark } = look
  const key = `cluster-${indices[0]}`
  const open = flipped.includes(key) !== newest
  const { text, failed } = summary(items)
  return (
    <div testId={key} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, borderRadius: radius.surface + 2, backgroundColor: paper(look), boxShadow: raised(dark) }}>
      <Button
        testId={`${key}-header`}
        aria-label={text}
        aria-expanded={open}
        onClick={() => store.unfold(key)}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, paddingLeft: 12, paddingRight: 12, paddingTop: 9, paddingBottom: 9, borderRadius: radius.surface + 2, cursor: 'pointer', hover: { backgroundColor: colors.surface2 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        {live ? <Spinner color={colors.accentText} size={13} /> : <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkMuted} size={13} />}
        <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
          <Text tone="muted" oneLine>{text}</Text>
        </div>
        {failed > 0 && <Text tone="danger" size="xs">{`${failed} failed`}</Text>}
      </Button>
      {open && (
        <div style={{ display: 'flex', flexDirection: 'column', gap: 2, paddingLeft: 6, paddingRight: 6, paddingBottom: 6, minWidth: 0 }}>
          {items.map((item, at) => {
            const index = indices[at]!
            if (item.kind === 'thought') return <Thought key={index} text={item.value} index={index} live={live && at === items.length - 1} open={flipped.includes(`thought-${index}`)} store={store} />
            if (item.kind === 'tool') return <Tool key={index} bare tool={item.value} flipped={flipped.includes(`tool-${item.value.id}`)} store={store} />
            return null
          })}
        </div>
      )}
    </div>
  )
}
