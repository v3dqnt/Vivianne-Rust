// Over the message box while a run works: what it is doing, from what it has shown so far, and for how long.
import { useEffect, useState } from 'react'
import type { Item } from '../../bridge'
import { Spinner } from '../../ui/spinner'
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

const took = (seconds: number) => (seconds < 60 ? `${seconds}s` : `${Math.floor(seconds / 60)}m ${String(seconds % 60).padStart(2, '0')}s`)

export function Working({ state, since }: { state: ThreadState; since: number }) {
  const { colors } = useLook()
  const [now, setNow] = useState(Date.now)
  useEffect(() => {
    const timer = setInterval(() => setNow(Date.now()), 250)
    return () => clearInterval(timer)
  }, [])
  return (
    <div testId="working" style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 8, paddingLeft: 4, paddingRight: 4 }}>
      <Spinner color={colors.inkMuted} />
      <div style={{ display: 'flex', minWidth: 0 }}>
        <Text testId="working-doing" tone="muted" oneLine>{doing(state.items, state.retry)}</Text>
      </div>
      <Text testId="working-took" tone="subtle">{took(Math.max(0, Math.floor((now - since) / 1000)))}</Text>
    </div>
  )
}
