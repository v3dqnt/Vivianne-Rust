// At the end of the transcript while a run works: what it is doing, from what it has shown so far, and for how long.
import type { Item } from '../../bridge'
import { Breathing, elapsed, useSince } from '../../ui/loader'
import { Shards, type ShardState } from '../../ui/shards'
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

/** Which motion the mark makes: the same reading of the run as the words beside it. */
function shape(words: string): ShardState {
  if (words.startsWith('Running')) return 'running'
  if (words === 'Writing') return 'writing'
  if (words === 'Thinking') return 'thinking'
  return 'waiting'
}

export function Working({ state, since }: { state: ThreadState; since: number }) {
  const { scale } = useLook()
  const ms = useSince(since)
  const words = doing(state.items, state.retry)
  return (
    <div testId="working" role="status" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 10, paddingLeft: 4, paddingRight: 4 }}>
      <Shards testId="working-grid" state={shape(words)} size={20 * scale} />
      <Breathing>
        <Text testId="working-doing" weight={500} oneLine>{words}</Text>
      </Breathing>
      <Text testId="working-took" size="xs" tone="subtle" mono>{elapsed(ms)}</Text>
    </div>
  )
}
