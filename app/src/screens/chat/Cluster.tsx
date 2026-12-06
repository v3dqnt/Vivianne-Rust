// A run of tool calls and reasoning as one line saying what was done, opening to a row for each along a thin rail. It is open while
// it is the newest thing in the thread, and shut once the thread has moved on.
import { Button } from '@gpuix/react'
import type { Item } from '../../bridge'
import { Icon } from '../../ui/icon'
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
  const { colors } = useLook()
  const key = `cluster-${indices[0]}`
  const open = flipped.includes(key) !== newest
  const { text, failed } = summary(items)
  return (
    <div testId={key} style={{ display: 'flex', flexDirection: 'column', minWidth: 0, gap: 2 }}>
      <Button
        testId={`${key}-header`}
        aria-label={text}
        aria-expanded={open}
        onClick={() => store.unfold(key)}
        style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8, paddingLeft: 6, paddingRight: 10, paddingTop: 6, paddingBottom: 6, borderRadius: radius.control, cursor: 'pointer', hover: { backgroundColor: colors.surface1 }, focusVisible: { outlineWidth: 2, outlineColor: colors.accentText } }}
      >
        {live ? <Spinner color={colors.accentText} size={13} /> : <Icon name={open ? 'chevronDown' : 'chevronRight'} color={colors.inkMuted} size={13} />}
        <div style={{ display: 'flex', minWidth: 0, flexShrink: 1 }}>
          <Text tone="muted" oneLine>{text}</Text>
        </div>
        {failed > 0 && <Text tone="danger" size="xs">{`${failed} failed`}</Text>}
      </Button>
      {open && (
        <div style={{ display: 'flex', flexDirection: 'row', minWidth: 0, paddingLeft: 12 }}>
          {/* The rail: a step of the page's own tone, not a border. */}
          <div style={{ display: 'flex', width: 1, flexShrink: 0, backgroundColor: colors.surface3 }} />
          <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, gap: 1, paddingLeft: 8, minWidth: 0 }}>
          {items.map((item, at) => {
            const index = indices[at]!
            if (item.kind === 'thought') return <Thought key={index} text={item.value} index={index} live={live && at === items.length - 1} open={flipped.includes(`thought-${index}`)} store={store} />
            if (item.kind === 'tool') return <Tool key={index} bare tool={item.value} flipped={flipped.includes(`tool-${item.value.id}`)} store={store} />
            return null
          })}
          </div>
        </div>
      )}
    </div>
  )
}
