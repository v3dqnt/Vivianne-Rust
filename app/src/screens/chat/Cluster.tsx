// A run of tool calls and reasoning as one line saying what was done, opening to a row for each along a thin rail. It is open while
// it is the newest thing in the thread, and shut once the thread has moved on.
import { useState } from 'react'
import { Button } from '@gpuix/react'
import type { Item } from '../../bridge'
import { Icon } from '../../ui/icon'
import { PressButton } from '../../ui/button'
import { Spinner } from '../../ui/spinner'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { summary } from './clusters'
import { Thought } from './Thought'
import { Tool } from './Tool'
import type { ThreadStore } from './store'

/** Rows an open run draws at once: a run of a hundred calls is not a hundred rows drawn every frame. The rest are one press away. */
const SHOWN = 10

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
  const [all, setAll] = useState(false)
  const key = `cluster-${indices[0]}`
  const open = flipped.includes(key) !== newest
  const { text, failed } = summary(items)
  const hidden = all ? 0 : Math.max(0, items.length - SHOWN)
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
        <div style={{ display: 'flex', flexDirection: 'column', minWidth: 0, gap: 4, paddingTop: 4, paddingBottom: 4, paddingLeft: 2 }}>
          {hidden > 0 && <PressButton testId={`${key}-earlier`} kind="quiet" onPress={() => setAll(true)}>{`Show ${hidden} earlier steps`}</PressButton>}
          {items.map((item, at) => {
            if (at < hidden) return null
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
