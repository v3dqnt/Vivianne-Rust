// At the end of the transcript while a run works: what it is doing, from what it has shown so far, and for how long.
import { Breathing, elapsed, useSince } from '../../ui/loader'
import { Shards } from '../../ui/shards'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { doing } from './doing'
import type { ThreadState } from './store'

export function Working({ state, since }: { state: ThreadState; since: number }) {
  const { scale } = useLook()
  const ms = useSince(since)
  const { words, state: mark } = doing(state.items, state.retry)
  return (
    <div testId="working" role="status" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 10, paddingLeft: 4, paddingRight: 4 }}>
      <Shards testId="working-grid" state={mark} size={20 * scale} />
      <Breathing>
        <Text testId="working-doing" weight={500} oneLine>{words}</Text>
      </Breathing>
      <Text testId="working-took" size="xs" tone="subtle" mono>{elapsed(ms)}</Text>
    </div>
  )
}
