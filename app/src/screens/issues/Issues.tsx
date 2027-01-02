// The Issues page: the repository's issues with the picked one beside them, a new one, and Linear's when it is
// connected. What GitHub and its people wrote is a stranger's text, shown as written.
import { useState } from 'react'
import type { linearIssues, repository } from '../../bridge'
import { IconButton, PressButton, Row } from '../../ui/button'
import { Choice, Keep } from '../../ui/controls'
import { measure, TYPE } from '../../ui/typeset'
import { Read, Scroll, Section, Standing } from '../../ui/page'
import { KeepBox, Nothing, Pane, PaneHead, Panes } from '../../ui/panes'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { Comment, StateBadge } from '../reviews/parts'
import { Mark, TINT } from '../settings/List'

export type IssuesRepository = Pick<ReturnType<typeof repository>, 'issues' | 'issue' | 'createIssue' | 'setIssueOpen' | 'comment'>
export type Linear = typeof linearIssues

function Assigned({ linear }: { linear: Linear }) {
  const of = useResource(async () => ((await linear.connected()) ? linear.assigned() : null))
  if (!of.data && !of.problem) return null
  return (
    <Section title="Linear: assigned to you">
      <Standing of={of} />
      {of.data?.issues.length === 0 && <Text tone="subtle">Nothing is assigned to you.</Text>}
      {of.data?.issues.map(issue => <Text key={issue.identifier}>{`${issue.identifier} ${issue.title} · ${issue.state} · ${issue.priority}`}</Text>)}
      {of.data?.more && <Text size="xs" tone="subtle">There are more in Linear.</Text>}
    </Section>
  )
}

function Picked({ repo, number, changed, keep }: { repo: IssuesRepository; number: number; changed: () => void; keep?: string }) {
  const of = useResource(() => repo.issue(number), String(number), undefined, keep && `issue ${keep}`)
  return (
    <Scroll id={String(number)}>
      <Read of={of}>
        {issue => (
          <div style={{ display: 'flex', flexDirection: 'column', flexShrink: 0, width: '100%', maxWidth: measure(TYPE.body) + 120, gap: 16 }}>
            <Text size="lg" weight={600}>{`${issue.row.title} #${issue.row.number}`}</Text>
            <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 8 }}>
              <StateBadge state={issue.row.open ? 'open' : 'closed'} />
              <Text size="xs" tone="subtle">{[issue.row.author, issue.opened, issue.row.labels.map(label => label.name).join(', ')].filter(Boolean).join(' · ')}</Text>
            </div>
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId="issue-toggle" onPress={() => void of.run(issue.row.open ? 'Closing' : 'Reopening', () => repo.setIssueOpen(number, !issue.row.open)).then(changed)}>
                {issue.row.open ? 'Close issue' : 'Reopen issue'}
              </PressButton>
            </div>
            <Comment who={issue.row.author} when={issue.opened} text={issue.body} />
            {issue.problem && <Text tone="danger">{issue.problem}</Text>}
            {issue.comments.map(said => <Comment key={said.id} who={said.who} when={said.when} text={said.text} />)}
            <KeepBox testId="issue-comment" label="Comment" placeholder="Leave a comment" action="Comment" rows={2} onKeep={text => (text.trim() ? of.run('Commenting', () => repo.comment(number, text.trim())) : false)} />
          </div>
        )}
      </Read>
    </Scroll>
  )
}

/** `keep` (the folder) keeps what was read while the app runs, so coming back shows it at once. */
export function Issues({ repository: repo, linear, keep }: { repository: IssuesRepository; linear: Linear; keep?: string }) {
  const [closed, setClosed] = useState(false)
  const [picked, setPicked] = useState<number | null>(null)
  const list = useResource(() => repo.issues(closed), String(closed), undefined, keep && `issues ${keep}`)
  return (
    <Panes>
      <Pane testId="pane-list" list>
        <PaneHead title="Issues" about="The repository's issues, and what Linear assigned you." end={<IconButton testId="issues-refresh" icon="refresh" label="Refresh" onPress={() => void list.reload()} />} />
        <Scroll padding={12} gap={12}>
          <Choice testId="issues" value={closed ? 'closed' : 'open'} onPick={id => setClosed(id === 'closed')} options={[{ id: 'open', label: 'Open' }, { id: 'closed', label: 'Closed' }]} />
          <Keep testId="issue-new" label="New issue's title" placeholder="New issue" action="Create" width={270} onKeep={title =>
            title.trim() ? list.run('Creating', async () => setPicked(await repo.createIssue(title.trim()))) : false} />
          <Read of={list}>
            {found => (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 1 }}>
                {found.rows.length === 0 && <Text tone="subtle">{`No ${closed ? 'closed' : 'open'} issues.`}</Text>}
                {found.rows.map(issue => (
                  <Row key={issue.number} testId={`issue-${issue.number}`} label={`#${issue.number} ${issue.title}`} selected={picked === issue.number} onPress={() => setPicked(issue.number)}>
                    <Mark icon="issues" color={issue.open ? TINT.green : TINT.grey} />
                    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 6, paddingBottom: 6, gap: 2 }}>
                      <Text weight={500} oneLine>{issue.title}</Text>
                      <Text size="xs" tone="subtle" oneLine>{`#${issue.number} · ${issue.author} · ${issue.updated} · ${issue.comments} comments`}</Text>
                    </div>
                  </Row>
                ))}
                {found.capped && <Text size="xs" tone="subtle">There are more than are listed here.</Text>}
              </div>
            )}
          </Read>
          <Assigned linear={linear} />
        </Scroll>
      </Pane>
      <Pane testId="pane-detail">
        {picked === null ? <Nothing title="Pick an issue." hint="Its words and comments show here." /> : <Picked key={picked} repo={repo} number={picked} keep={keep} changed={() => void list.reload()} />}
      </Pane>
    </Panes>
  )
}
