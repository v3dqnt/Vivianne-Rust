// The line under a thread's title: how it stands and who started it. Standing comes first, since that is what a
// glance down the list is for; the colour only repeats what the words say.
import { useSyncExternalStore } from 'react'
import type { ThreadRow } from '../../bridge'
import { SuperbotMark } from '../../ui/superbotMark'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { LEADING, TYPE } from '../../ui/typeset'
import { doing } from '../chat/doing'
import type { ThreadStore } from '../chat/store'

export type Standing = NonNullable<ThreadRow['standing']>

const BY = {
  you: { alone: 'Created by you', after: 'by you' },
  superbot: { alone: 'Delegated by Superbot', after: 'by Superbot' },
  automation: { alone: 'Started by an automation', after: 'by an automation' },
} as const

/** The words, in two parts: how it stands (nothing for a quiet thread), then who started it. */
export function threadWords({ by = 'you', pull }: Pick<ThreadRow, 'by' | 'pull'>, standing: Standing): [string, string] {
  if (standing === 'idle') return ['', BY[by].alone]
  const stands = standing === 'needsYou' ? 'Needs you' : standing === 'working' ? 'Working' : pull ? `Settled, #${pull.number} merged` : 'Settled'
  return [stands, BY[by].after]
}

const none = () => () => {}

/** A running thread that is stopped on a question needs the person; only its own store knows that at once. */
function useStanding(thread: ThreadRow, store: ThreadStore | null): Standing {
  const asking = useSyncExternalStore(store?.subscribe ?? none, () => {
    if (!store || !thread.running) return false
    const now = store.snapshot()
    return doing(now.items, now.retry).asking
  })
  if (asking) return 'needsYou'
  return thread.running && thread.standing !== 'needsYou' ? 'working' : (thread.standing ?? 'idle')
}

export function ThreadLine({ thread, store }: { thread: ThreadRow; store: ThreadStore | null }) {
  const { colors, scale } = useLook()
  const standing = useStanding(thread, store)
  const [stands, by] = threadWords(thread, standing)
  const tone = { needsYou: colors.warning, working: colors.ink, settled: colors.success, idle: colors.inkSubtle }[standing]
  return (
    <div testId={`thread-line-${thread.id}`} role="status" aria-label={[stands, by].filter(Boolean).join(' ')} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 5, minWidth: 0 }}>
      {thread.by === 'superbot' && <SuperbotMark size={12} color={colors.inkMuted} />}
      {stands && <text style={{ color: tone, fontSize: TYPE.label * scale, lineHeight: Math.round(TYPE.label * LEADING.label * scale), flexShrink: 0 }}>{stands}</text>}
      <div style={{ display: 'flex', flexGrow: 1, flexBasis: 0, minWidth: 0 }}><Text size="xs" tone="subtle" oneLine>{by}</Text></div>
    </div>
  )
}
