// At the end of the transcript while a run works: what it is doing, from what it has shown so far, and for how long.
import type { Item } from '../../bridge'
import { Breathing, elapsed, MetalDrop, useSince } from '../../ui/loader'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { ThreadState } from './store'

/** How much of a tool's name is said. */
const NAME = 60

function doing(items: Item[], retry: ThreadState['retry']): string {
  if (items.some(item => item.kind === 'approval' && item.value.answer === null)) return 'Waiting for your approval'
  if (retry) return `The model didn't answer, trying again (${retry[0]} of ${retry[1]})`
  // A call still without a result, since the last thing the person said.
  for (let at = items.length - 1; at >= 0 && items[at]!.kind !== 'user'; at--) {
    const item = items[at]!
    if (item.kind === 'tool' && item.value.output === null) return `Running ${item.value.name.replaceAll('_', ' ').slice(0, NAME)}`
  }
  const last = items.at(-1)?.kind
  return last === 'thought' ? 'Thinking' : last === 'assistant' ? 'Writing' : 'Waiting for the model'
}

export function Working({ state, since }: { state: ThreadState; since: number }) {
  const { scale } = useLook()
  const ms = useSince(since)
  return (
    <div testId="working" role="status" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 10, paddingLeft: 4, paddingRight: 4 }}>
      <MetalDrop testId="working-grid" size={16 * scale} />
      <Breathing>
        <Text testId="working-doing" weight={500} oneLine>{doing(state.items, state.retry)}</Text>
      </Breathing>
      <Text testId="working-took" size="xs" tone="subtle" mono>{elapsed(ms)}</Text>
    </div>
  )
}
