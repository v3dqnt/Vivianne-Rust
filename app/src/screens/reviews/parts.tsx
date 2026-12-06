// The pieces this page's list and tabs are made of.
import type { ReactNode } from 'react'
import { paper, raised } from '../../ui/raised'
import { Text } from '../../ui/text'
import { radius, useLook } from '../../ui/theme'
import type { Read } from './store'

/** What was read, or the words for the wait and the failure. */
export function Loaded<T>({ read, children }: { read: Read<T>; children: (value: T) => ReactNode }) {
  if (!read) return <Text tone="subtle">Reading…</Text>
  if ('problem' in read) return <Text testId="read-problem" tone="danger">{read.problem}</Text>
  return <>{children(read.value)}</>
}

/** Something a person wrote. It is a stranger's text, so it is shown as written and never as markdown. */
export function Comment({ who, when, text }: { who: string; when: string; text: string }) {
  const look = useLook()
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 6, padding: 14, borderRadius: radius.composer, backgroundColor: look.dark ? look.colors.surface2 : paper(look), boxShadow: raised(look.dark) }}>
      <Text size="xs" tone="subtle">{`${who} · ${when}`}</Text>
      <Text tone={text ? 'ink' : 'subtle'}>{text || 'Nothing was written.'}</Text>
    </div>
  )
}
