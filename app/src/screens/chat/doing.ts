// What a run is doing, read from what it has shown so far: the words for it, and the motion the shards make for it.
// The chat's working line and the sidebar's thread rows both read it, so one run is said one way everywhere.
import type { Item } from '../../bridge'
import type { ShardState } from '../../ui/shards'
import type { ThreadState } from './store'

/** How much of a tool's name is said. */
const NAME = 60

export interface Doing {
  words: string
  state: ShardState
  /** The run is stopped on the person: an approval nobody has answered. */
  asking: boolean
}

export function doing(items: Item[], retry: ThreadState['retry']): Doing {
  if (items.some(item => item.kind === 'approval' && item.value.answer === null)) return { words: 'Waiting for your approval', state: 'waiting', asking: true }
  if (retry) return { words: `The model didn't answer, trying again (${retry[0]} of ${retry[1]})`, state: 'waiting', asking: false }
  // A call still without a result, since the last thing the person said.
  for (let at = items.length - 1; at >= 0 && items[at]!.kind !== 'user'; at--) {
    const item = items[at]!
    if (item.kind === 'tool' && item.value.output === null) return { words: `Running ${item.value.name.replaceAll('_', ' ').slice(0, NAME)}`, state: 'running', asking: false }
  }
  const last = items.at(-1)?.kind
  if (last === 'thought') return { words: 'Thinking', state: 'thinking', asking: false }
  if (last === 'assistant') return { words: 'Writing', state: 'writing', asking: false }
  return { words: 'Waiting for the model', state: 'waiting', asking: false }
}
