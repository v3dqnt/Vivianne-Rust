// Once a project is paired: how the connection stands, what needs a look, the talk between the two people, and what
// each side's agent has been doing.
import { useState, type ReactNode } from 'react'
import type { Pairing } from '../../bridge'
import { PressButton } from '../../ui/button'
import { Field } from '../../ui/field'
import { Text } from '../../ui/text'
import { Icon } from '../../ui/icon'
import { radius, useLook } from '../../ui/theme'
import { fill } from '../../ui/layout'
import { Members } from './Members'

/** How many lines of the talk, and of what the agents did, are drawn. */
const SAID = 100
const DONE = 40

export function Paired({ page, connect, disconnect, dismiss, allowMerge, say }: {
  page: Pairing
  connect: () => void
  disconnect: () => void
  dismiss: () => void
  allowMerge: () => void
  say: (text: string) => void
}) {
  const { colors, scale } = useLook()
  const [line, setLine] = useState('')
  const send = () => {
    if (!line.trim()) return
    say(line.trim())
    setLine('')
  }
  const dot = { good: colors.success, busy: colors.warning, bad: colors.danger, idle: colors.inkSubtle }[page.tone]
  return (
    <div style={{ display: 'flex', flexDirection: 'column', ...fill, gap: 12 }}>
      <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', flexShrink: 0, gap: 10 }}>
        <div style={{ width: 8, height: 8, flexShrink: 0, borderRadius: 4, backgroundColor: dot }} />
        <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0 }}>
          <Text oneLine>{page.status}</Text>
        </div>
        {page.connected ? (
          <PressButton testId="pair-disconnect" onPress={disconnect}>Disconnect</PressButton>
        ) : (
          <PressButton testId="pair-connect" kind="primary" onPress={connect}>Connect</PressButton>
        )}
      </div>
      <Members members={page.members} />
      {page.problem && <Text tone="danger">{page.problem}</Text>}
      {page.notes.length > 0 && (
        <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, gap: 4, padding: 10, borderRadius: radius.control, backgroundColor: colors.surface2 }}>
          {page.notes.map((note, at) => (
            <div key={at} style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6 }}>
              <Icon name="warning" color={colors.warning} size={14} />
              <text style={{ color: colors.warning, fontSize: 13 * scale }}>{note}</text>
            </div>
          ))}
          <div style={{ display: 'flex', flexDirection: 'row', gap: 6 }}>
            {page.heldMerge && <PressButton testId="allow-merge" onPress={allowMerge}>Allow and merge</PressButton>}
            <PressButton testId="dismiss-notes" kind="quiet" onPress={dismiss}>Dismiss</PressButton>
          </div>
        </div>
      )}
      <div style={{ display: 'flex', flexDirection: 'row', ...fill, gap: 24 }}>
        <Column title="Talk" after={<Field testId="pair-say" label="Message" value={line} placeholder="Say something" onChange={setLine} onSubmit={send} />}>
          {page.chat.slice(-SAID).map((said, at) => (
            <div key={at} style={{ display: 'flex', flexDirection: 'column', flexShrink: 0 }}>
              <Text size="xs" tone="subtle">{said.who}</Text>
              <Text>{said.text}</Text>
            </div>
          ))}
        </Column>
        <Column
          title="What the agents did"
          after={
            <>
              {page.lastSync && <Text tone="muted">{page.lastSync}</Text>}
              <Text tone="muted">{page.usage}</Text>
            </>
          }
        >
          {page.activity.length === 0 && <Text tone="muted">Nothing yet. Each finished run shows up here, for both of you.</Text>}
          {page.activity.slice(0, DONE).map((done, at) => <Text key={at}>{done}</Text>)}
        </Column>
      </div>
    </div>
  )
}

/** Half the page: its name, a list that scrolls, and what stays under it. */
function Column({ title, children, after }: { title: string; children: ReactNode; after: ReactNode }) {
  return (
    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, flexBasis: 0, minWidth: 0, minHeight: 0, gap: 8 }}>
      <Text size="label" tone="subtle" weight={600}>{title}</Text>
      <div style={{ display: 'flex', flexDirection: 'column', ...fill, overflowY: 'scroll', gap: 6 }}>{children}</div>
      {after}
    </div>
  )
}
