// Linear's issues assigned to the person: found by the same search, started the same way, and read-only (they are
// changed in Linear, which is opened in the browser). Drawn as the repository's own list is: a small label, then a
// title with its facts under it and its moves beside the words, not boxed.
import type { ReactNode } from 'react'
import { openAddress, type LinearAssigned, type Message } from '../../bridge'
import { IconButton, PressButton } from '../../ui/button'
import { safeLink } from '../../ui/links'
import { Text } from '../../ui/text'
import type { IssuesState, IssuesStore } from './store'

export function LinearList({ state, store, onSend }: { state: IssuesState; store: IssuesStore; onSend: (message: Message) => void }) {
  const read = state.linear
  if (!read) return null
  const slot = (children: ReactNode) => <div style={{ display: 'flex', flexDirection: 'column', width: '100%', paddingLeft: 16, paddingRight: 8, paddingTop: 12 }}>{children}</div>
  if ('problem' in read) return slot(<Text tone="danger">{`Linear: ${read.problem}`}</Text>)
  if (!read.value) return null
  const words = state.filters.search.toLowerCase().split(/\s+/).filter(Boolean)
  const issues = read.value.issues.filter((issue: LinearAssigned['issues'][number]) => words.every(word => `${issue.identifier} ${issue.title} ${issue.state} ${issue.priority}`.toLowerCase().includes(word)))
  const send = (issue: LinearAssigned['issues'][number], plan: boolean) => void store.linearMessage(issue, plan).then(message => message && onSend(message))
  return slot(
    <div testId="linear" style={{ display: 'flex', flexDirection: 'column', gap: 10 }}>
      <Text size="xs" weight={600} tone="muted">Linear: assigned to you (read-only)</Text>
      {issues.length === 0 && <Text tone="subtle">{words.length ? 'Nothing in Linear matches.' : 'Nothing is assigned to you.'}</Text>}
      {issues.map(issue => {
        const link = safeLink(issue.url)
        return (
          <div key={issue.identifier} testId={`linear-${issue.identifier}`} style={{ display: 'flex', flexDirection: 'column', gap: 4 }}>
            <Text weight={500}>{`${issue.identifier} ${issue.title}`}</Text>
            <Text size="xs" tone="subtle">{`${issue.state} · priority ${issue.priority}`}</Text>
            <div style={{ display: 'flex', flexDirection: 'row', flexWrap: 'wrap', alignItems: 'center', gap: 6 }}>
              <PressButton testId={`linear-start-${issue.identifier}`} label={`Start ${issue.identifier} with Vivianne`} onPress={() => send(issue, false)}>Start with Vivianne…</PressButton>
              <PressButton testId={`linear-plan-${issue.identifier}`} label={`Plan ${issue.identifier} with Vivianne`} onPress={() => send(issue, true)}>Plan…</PressButton>
              {link && <IconButton testId={`linear-open-${issue.identifier}`} icon="link" label={`Open ${issue.identifier} in Linear`} box={28} glyph={15} onPress={() => openAddress(link)} />}
            </div>
          </div>
        )
      })}
      {read.value.more && <Text size="xs" tone="subtle">There are more in Linear.</Text>}
    </div>,
  )
}
