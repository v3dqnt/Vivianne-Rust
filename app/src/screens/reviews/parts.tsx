// The pieces this page's list and tabs are made of.
import type { ReactNode } from 'react'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'
import type { PullState } from '../../bridge'
import type { Read } from './store'

/** What was read, or the words for the wait and the failure. */
export function Loaded<T>({ read, children }: { read: Read<T>; children: (value: T) => ReactNode }) {
  if (!read) return <Text tone="subtle">Reading…</Text>
  if ('problem' in read) return <Text testId="read-problem" tone="danger">{read.problem}</Text>
  return <>{children(read.value)}</>
}

/** A pull request's state as a small badge: the word and a tone, so colour is never alone. */
export function StateBadge({ state }: { state: PullState }) {
  const { colors } = useLook()
  const tone = state === 'open' ? colors.success : state === 'merged' ? colors.accentText : state === 'closed' ? colors.danger : colors.inkSubtle
  return (
    <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 8, paddingRight: 8, paddingTop: 2, paddingBottom: 2, borderRadius: 10, backgroundColor: colors.surface3 }}>
      <text style={{ color: tone, fontSize: TYPE.label, fontWeight: 500 }}>{state}</text>
    </div>
  )
}

/** Something a person wrote. It is a stranger's text, so it is shown as written and never as markdown. */
export function Comment({ who, when, text }: { who: string; when: string; text: string }) {
  const look = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6, padding: 14, borderRadius: radius.surface, backgroundColor: look.colors.surface2 }}>
      <Text size="xs" tone="subtle">{`${who} · ${when}`}</Text>
      <Text tone={text ? 'ink' : 'subtle'}>{text || 'Nothing was written.'}</Text>
    </div>
  )
}
