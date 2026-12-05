// The Issues page: the repository's issues with the picked one beside them, a new one, and Linear's when it is
// connected. What GitHub and its people wrote is a stranger's text, shown as written.
import { useState } from 'react'
import type { linearIssues, repository } from '../../bridge'
import { PressButton, Row } from '../../ui/button'
import { Keep } from '../../ui/controls'
import { Read, Scroll, Section, Standing } from '../../ui/page'
import { useResource } from '../../ui/resource'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import { Comment } from '../reviews/parts'
import { fill } from '../../ui/layout'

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

function Picked({ repo, number, changed }: { repo: IssuesRepository; number: number; changed: () => void }) {
  const of = useResource(() => repo.issue(number), String(number))
  return (
    <Scroll id={String(number)}>
      <Read of={of}>
        {issue => (
          <>
            <Text size="lg" weight={600}>{`${issue.row.title} #${issue.row.number}`}</Text>
            <Text size="xs" tone="subtle">{`${issue.row.open ? 'open' : 'closed'} · ${issue.row.author} · ${issue.opened} · ${issue.row.labels.map(label => label.name).join(', ')}`}</Text>
            <div style={{ display: 'flex', flexDirection: 'row' }}>
              <PressButton testId="issue-toggle" onPress={() => void of.run(issue.row.open ? 'Closing' : 'Reopening', () => repo.setIssueOpen(number, !issue.row.open)).then(changed)}>
                {issue.row.open ? 'Close issue' : 'Reopen issue'}
              </PressButton>
            </div>
            <Comment who={issue.row.author} when={issue.opened} text={issue.body} />
            {issue.problem && <Text tone="danger">{issue.problem}</Text>}
            {issue.comments.map(said => <Comment key={said.id} who={said.who} when={said.when} text={said.text} />)}
            <Keep testId="issue-comment" label="Comment" placeholder="Leave a comment" action="Comment" width={420} onKeep={text => (text.trim() ? of.run('Commenting', () => repo.comment(number, text.trim())) : false)} />
          </>
        )}
      </Read>
    </Scroll>
  )
}

export function Issues({ repository: repo, linear }: { repository: IssuesRepository; linear: Linear }) {
  const { colors } = useLook()
  const [closed, setClosed] = useState(false)
  const [picked, setPicked] = useState<number | null>(null)
  const list = useResource(() => repo.issues(closed), String(closed))
  return (
    <div style={{ display: 'flex', flexDirection: 'row', ...fill }}>
      <div style={{ display: 'flex', flexDirection: 'column', width: 360, flexShrink: 0, minHeight: 0, borderRightWidth: 1, borderColor: colors.hairline }}>
        <Scroll padding={8}>
          <div style={{ display: 'flex', flexDirection: 'row', gap: 4 }}>
            <PressButton testId="issues-open" kind="quiet" selected={!closed} onPress={() => setClosed(false)}>Open</PressButton>
            <PressButton testId="issues-closed" kind="quiet" selected={closed} onPress={() => setClosed(true)}>Closed</PressButton>
            <div style={{ display: 'flex', flexGrow: 1 }} />
            <PressButton testId="issues-refresh" kind="quiet" onPress={() => void list.reload()}>Refresh</PressButton>
          </div>
          <Keep testId="issue-new" label="New issue's title" placeholder="New issue" action="Create" width={240} onKeep={title =>
            title.trim() ? list.run('Creating', async () => setPicked(await repo.createIssue(title.trim()))) : false} />
          <Read of={list}>
            {found => (
              <div style={{ display: 'flex', flexDirection: 'column', gap: 1 }}>
                {found.rows.length === 0 && <Text tone="subtle">{`No ${closed ? 'closed' : 'open'} issues.`}</Text>}
                {found.rows.map(issue => (
                  <Row key={issue.number} testId={`issue-${issue.number}`} label={`#${issue.number} ${issue.title}`} selected={picked === issue.number} onPress={() => setPicked(issue.number)}>
                    <div style={{ display: 'flex', flexDirection: 'column', flexGrow: 1, minWidth: 0, paddingTop: 5, paddingBottom: 5 }}>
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
      </div>
      {picked === null ? (
        <div style={{ display: 'flex', flexGrow: 1, alignItems: 'center', justifyContent: 'center' }}>
          <Text tone="subtle">Pick an issue.</Text>
        </div>
      ) : (
        <Picked key={picked} repo={repo} number={picked} changed={() => void list.reload()} />
      )}
    </div>
  )
}
