// What a check before listing found: on the new-project form when it starts from a folder, on the project page for
// those who may publish it, and in the reviewers' queue. Each finding says in words how serious it is, never by
// colour alone.
import { useState } from 'react'
import type { ExplorePage, Finding, ScannedFolder } from '../../bridge/types/explore'
import { PressButton } from '../../ui/button'
import { Keep } from '../../ui/controls'
import { Text } from '../../ui/text'
import { useLook } from '../../ui/theme'
import type { Shared } from './Explore'
import { Fact, Panel } from './Layout'

function Mark({ tone, label }: { tone: 'good' | 'wait' | 'stop'; label: string }) {
  const { colors } = useLook()
  const colour = tone === 'good' ? colors.success : tone === 'wait' ? colors.warning : colors.danger
  return (
    <div style={{ display: 'flex', flexDirection: 'row', alignItems: 'center', gap: 6, flexShrink: 0 }}>
      <div style={{ width: 7, height: 7, borderRadius: 4, backgroundColor: colour }} />
      <Text size="label" weight={500}>{label}</Text>
    </div>
  )
}

export function Findings({ findings, testId }: { findings: Finding[]; testId?: string }) {
  if (findings.length === 0) return null
  return (
    <div testId={testId} style={{ display: 'flex', flexDirection: 'column', gap: 8 }}>
      {findings.map((finding, at) => (
        <div key={at} style={{ display: 'flex', flexDirection: 'column', gap: 2 }}>
          <Mark tone={finding.severity === 'block' ? 'stop' : 'wait'} label={finding.severity === 'block' ? 'Must fix' : 'For a reviewer'} />
          <Text size="sm">{finding.what}</Text>
          <Text size="xs" tone="subtle" mono>{finding.path}</Text>
        </div>
      ))}
    </div>
  )
}

/** The folder a new project is made from, and whether it can be published as it is. */
export function FolderChecks({ local }: { local: ScannedFolder }) {
  const blocked = local.problems.length > 0 || local.findings.some(f => f.severity === 'block')
  const held = local.findings.length > 0
  return (
    <Panel testId="form-checks" label="Checks before listing">
      <Mark tone={blocked ? 'stop' : held ? 'wait' : 'good'} label={blocked ? 'Fix before publishing' : held ? 'A reviewer will look first' : 'Nothing found'} />
      <Fact label="Repository" value={local.repository ?? 'none on GitHub'} />
      <Fact label="Commit" value={local.sha ? `${local.sha.slice(0, 7)}${local.pushed ? ', pushed' : ', not pushed'}` : 'none'} />
      {local.problems.map((problem, at) => <Text key={at} size="sm" tone="danger">{problem}</Text>)}
      <Findings findings={local.findings} testId="form-findings" />
      <Text size="xs" tone="subtle">Only committed files are read. Creating the project adds a .vivianne file naming it; commit and push that, then publish.</Text>
    </Panel>
  )
}

/** The latest check of an open project. */
export function ReviewPanel({ review }: { review: NonNullable<NonNullable<ExplorePage['open']>['review']> }) {
  const tone = review.state === 'checked' || review.state === 'approved' ? 'good' : review.state === 'held' ? 'wait' : 'stop'
  const label = { checked: 'Checked', approved: 'Approved', held: 'Waiting for review', refused: 'Not listed' }[review.state]
  return (
    <Panel testId="review" label="Marketplace check">
      <Mark tone={tone} label={label} />
      <Text size="sm" tone="muted">{review.said}</Text>
      {review.note && <Text size="sm">{`Reviewer: ${review.note}`}</Text>}
      <Findings findings={review.findings} />
    </Panel>
  )
}

/** The reviewers' queue. */
export function Queue({ shared }: { shared: Shared }) {
  const { page, run } = shared
  const [notes, setNotes] = useState<Record<string, string>>({})
  const queue = page.queue ?? []
  if (queue.length === 0) return <Panel><Text tone="subtle">Nothing is waiting for a reviewer.</Text></Panel>
  return (
    <>
      {queue.map(held => (
        <Panel key={held.id} testId={`held-${held.id}`} label={held.name}>
          {held.summary && <Text size="sm" tone="muted">{held.summary}</Text>}
          <Fact label="Repository" value={held.repository ?? 'none'} />
          {held.sha && <Fact label="Commit" value={held.sha.slice(0, 7)} />}
          <Findings findings={held.findings} />
          <Keep testId={`note-${held.id}`} label="A note for the owner" placeholder="A note for the owner (optional)" initial={notes[held.id] ?? ''} action="Keep" onKeep={note => setNotes(now => ({ ...now, [held.id]: note }))} />
          <div style={{ display: 'flex', flexDirection: 'row', gap: 8 }}>
            <PressButton testId={`approve-${held.id}`} kind="primary" onPress={() => run({ call: 'decide', id: held.id, approve: true, note: notes[held.id] ?? '' })}>Approve</PressButton>
            <PressButton testId={`refuse-${held.id}`} onPress={() => run({ call: 'decide', id: held.id, approve: false, note: notes[held.id] ?? '' })}>Refuse</PressButton>
          </div>
        </Panel>
      ))}
    </>
  )
}
