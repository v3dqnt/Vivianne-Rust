// A running thread's mark in the sidebar: the same shards the chat shows, in the pose of what that run is doing now,
// and a dot beside them when the run is stopped on you. It reads only the state and the asking, so a run streaming
// words does not draw the row again for each one.
import { useSyncExternalStore } from 'react'
import { doing } from '../chat/doing'
import type { ThreadStore } from '../chat/store'
import { Shards, type ShardState } from '../../ui/shards'
import { useLook } from '../../ui/theme'

const SAID: Record<ShardState, string> = {
  thinking: 'Thinking',
  running: 'Running a tool',
  writing: 'Writing',
  waiting: 'Waiting for the model',
}

/** `state` and whether it asks, as the one string the row listens to. */
const read = (store: ThreadStore) => () => {
  const now = store.snapshot()
  const { state, asking } = doing(now.items, now.retry)
  return asking ? `${state} asking` : state
}

export function ThreadMark({ store }: { store: ThreadStore }) {
  const { colors } = useLook()
  const [state, asking] = useSyncExternalStore(store.subscribe, read(store)).split(' ') as [ShardState, string | undefined]
  const label = asking ? 'Waiting for your approval' : SAID[state]
  return (
    <div testId="thread-mark" role="status" aria-label={label} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, marginRight: 8, flexShrink: 0 }}>
      {asking && <div testId="thread-asking" style={{ width: 6, height: 6, borderRadius: 3, backgroundColor: colors.warning }} />}
      <Shards state={state} size={16} />
    </div>
  )
}
