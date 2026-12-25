// The pieces this page's list and tabs are made of.
import type { ReactNode } from 'react'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { TYPE } from '../../ui/typeset'
import type { PullState } from '../../bridge'
import type { Read } from './store'

/** Words on their own in a list, level with the words in its rows. */
export function Inset({ children }: { children: ReactNode }) {
  return <div style={{ display: 'flex', flexDirection: 'column', width: '100%', padding: 8 }}>{children}</div>
}

/** What was read, or the words for the wait and the failure. */
export function Loaded<T>({ read, inset, children }: { read: Read<T>; inset?: boolean; children: (value: T) => ReactNode }) {
  const said = !read ? <Text tone="subtle">Reading…</Text> : 'problem' in read ? <Text testId="read-problem" tone="danger">{read.problem}</Text> : null
  if (!read || 'problem' in read) return inset ? <Inset>{said}</Inset> : said
  return <>{children(read.value)}</>
}

/** A pull request's state as a small badge: the word and a tone, so colour is never alone. */
export function StateBadge({ state }: { state: PullState }) {
  const { colors } = useLook()
  const tone = state === 'open' ? colors.success : state === 'merged' ? colors.accentText : state === 'closed' ? colors.danger : colors.inkSubtle
  return (
    <div style={{ display: 'flex', flexShrink: 0, paddingLeft: 8, paddingRight: 8, paddingTop: 2, paddingBottom: 2, borderRadius: 10, backgroundColor: colors.surface2 }}>
      <text style={{ color: tone, fontSize: TYPE.label, fontWeight: 500 }}>{state}</text>
    </div>
  )
}

/** Something a person wrote. It is a stranger's text, so it is shown as written and never as markdown. It is not boxed:
 * who and when are one line in the medium weight, and the words follow, as in the chat. */
export function Comment({ who, when, text }: { who: string; when: string; text: string }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 3 }}>
      <Text size="xs" weight={500} tone="muted">{`${who} · ${when}`}</Text>
      <Text tone={text ? 'ink' : 'subtle'}>{text || 'Nothing was written.'}</Text>
    </div>
  )
}
